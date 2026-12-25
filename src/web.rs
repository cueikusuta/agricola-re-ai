//! Loopback-only, single-user web UI. No external services or accounts.
use crate::breeding::BreedingPlan;
use crate::cards::{CardDefinition, CardSet};
use crate::decision_budget::{DecisionBudget, DecisionBudgetSpec};
use crate::draft::{
    CardKind, Direction, DraftCardInfo, DraftMode, DraftPhase, DraftPool, DraftRuleset, DraftSetup,
    DraftState,
};
use crate::draft_ai::{decision_rng, DraftAiKind};
use crate::draft_game::{
    card_catalog, hands_from_completed_draft, pool_from_card_set, start_game_from_draft,
};
use crate::engine::{Action, Detail, FreeAction, Plant};
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::harvest_window_and_adjacency::{
    HarvestDecisionChoice, HarvestFollowUpAction, HarvestSubStage,
};

use crate::evaluation::{DetailAwareEvaluationPolicy, WeightedEvaluationPolicy};
use crate::mcts::MctsPolicy;
use crate::model::{Animal, Config, Game, Good, Improvement, Observation, PublicState, Space};
use crate::pending::OwnerPlowSource;
use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use crate::policy::{
    fallback_detail, resolve_decision_with_clock, CardChoiceDetails, DetailPolicy, SimpleDetails,
    SpacePolicy,
};
use crate::score::standings_for_game;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

mod draft_save;
mod mushroom;
mod paid_plow;
use draft_save::DraftCheckpointStore;
use mushroom::{MushroomSequence, MushroomWork};
use paid_plow::{plow_sites, PaidPlowOffer};

const INDEX: &str = include_str!("../web/index.html");
const MAX_BODY: usize = 65_536;
/// Browser game logs grow throughout fourteen rounds. Loading uses a larger,
/// still bounded limit; ordinary POST endpoints retain the smaller limit.
const MAX_LOAD_BODY: usize = 8 * 1024 * 1024;

fn request_body_limit(path: &str) -> usize {
    if path == "/api/load" {
        MAX_LOAD_BODY
    } else {
        MAX_BODY
    }
}
/// Marker for a browser save file. A file without it is rejected instead of
/// being interpreted as some other JSON.
const SAVE_FORMAT: &str = "agricola-web-save";
/// On-disk version of the save envelope. Bumped when the envelope changes; the
/// inner `Game` save has its own version checks in `Game::load_json`.
// Additive change in #2388: timed matches add a top-level `clock` key. Older
// readers ignore unknown keys, but an old build would silently drop the clock,
// so this stays schema_version 1 only because the addition is backward
// compatible for this app's own reader (older saves without `clock` still load).
const SAVE_SCHEMA_VERSION: u32 = 1;
/// Cooperative CPU decision budget, not a hard limit on an HTTP request.
const WEB_CPU_DECISION_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

struct WebCpuPolicies<'a> {
    space: &'a dyn SpacePolicy,
    detail: &'a dyn DetailPolicy,
}

fn deadline_reached(deadline: Option<std::time::Instant>) -> bool {
    deadline.is_some_and(|at| std::time::Instant::now() >= at)
}

impl SpacePolicy for WebCpuPolicies<'_> {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        self.space.select(obs, legal, rng)
    }

    fn select_with_deadline(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        deadline: Option<std::time::Instant>,
    ) -> Option<Space> {
        if deadline_reached(deadline) {
            return None;
        }
        self.space.select_with_deadline(obs, legal, rng, deadline)
    }
}

impl DetailPolicy for WebCpuPolicies<'_> {
    fn produce(&self, obs: &Observation, space: Space) -> Option<Action> {
        self.detail.produce(obs, space)
    }

    fn produce_with_deadline(
        &self,
        obs: &Observation,
        space: Space,
        deadline: Option<std::time::Instant>,
    ) -> Option<Action> {
        if deadline_reached(deadline) {
            return None;
        }
        let candidate = self.detail.produce_with_deadline(obs, space, deadline);
        // A synchronous detail call may overrun. Never start a second detailed
        // search after that; use the same cheap engine-checked fallback.
        if deadline_reached(deadline) {
            return None;
        }
        candidate
    }
}

#[derive(Clone)]
pub struct Session {
    game: Game,
    mcts: bool,
    budget: usize,
    pending: Option<PendingHarvest>,
    draft: Option<DraftWeb>,
    clock: crate::game_clock::GameClock,
    // A fresh epoch invalidates work forms from before new game or restore.
    clock_match_id: u64,
}

const STALE_TIMED_WORK: &str = "手番が変わりました。現在の盤面から手を選び直してください。";
const TIMED_OUT_WORK: &str =
    "時間切れです。持ち時間を使い切ったため、現在の盤面から手を選び直してください。";

fn next_clock_match_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Server time for the match clock. Wall-clock time can step backwards (for
/// example after an NTP adjustment), so the value never decreases within this
/// process; the clock's own monotonic check then never sees a regression.
fn now_millis() -> u64 {
    static LATEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let wall = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or(std::time::Duration::ZERO)
        .as_millis() as u64;
    LATEST.fetch_max(wall, std::sync::atomic::Ordering::Relaxed);
    LATEST.load(std::sync::atomic::Ordering::Relaxed)
}

fn fresh_match_clock(
    input: &Value,
    players: usize,
) -> Result<crate::game_clock::GameClock, String> {
    let clock_preset: crate::game_clock::ClockPreset =
        match input.get("clock_preset").and_then(Value::as_str) {
            Some("unlimited") => crate::game_clock::ClockPreset::Unlimited,
            Some("fast") => crate::game_clock::ClockPreset::Fast,
            Some("standard") => crate::game_clock::ClockPreset::Standard,
            Some("relaxed") => crate::game_clock::ClockPreset::Relaxed,
            None => crate::game_clock::ClockPreset::Unlimited,
            // An empty string from an external script means "not set",
            // matching the key being absent (default: unlimited).
            Some("") => crate::game_clock::ClockPreset::Unlimited,
            Some(other) => return Err(format!("unknown clock preset: {other}")),
        };
    crate::game_clock::GameClock::from_preset(
        players,
        clock_preset,
        crate::game_clock::TimeoutPolicy::default(),
        now_millis(),
    )
}

/// A server-owned draft session. The authoritative state stays on the server;
/// the browser only ever receives `DraftObservation` for the human seat.
#[derive(Clone)]
struct DraftWeb {
    setup: DraftSetup,
    state: DraftState,
    /// Card set the draft's vocabulary belongs to. Test fixtures and the
    /// implemented ("verified basic") pool are never mixed here.
    card_set: CardSet,
    /// Machine-readable pool provenance shown to players and saved with the
    /// session: `test_fixture` or `verified_basic`.
    pool_kind: String,
    /// Public card vocabulary attached to every viewer's observation.
    catalog: Vec<DraftCardInfo>,
    /// Set once the completed draft has seeded a real game.
    game_started: bool,
    /// Observation-only AI used for the non-human seats.
    draft_ai: DraftAiKind,
}

#[derive(Clone)]
enum PendingHarvest {
    PaidPlow(PaidPlowOffer),
    /// An explicit D003 decision precedes feeding and breeding. Keep the
    /// actual game unchanged, like the usual Web final-worker harvest.
    Furrows {
        action: Action,
        decision_id: u64,
        options: Vec<Plant>,
    },
    /// Keep D002 and an explicit A149 payment staged even outside harvest. A later card can require
    /// a choice Web does not implement; the player may cancel the work.
    Construction {
        action: Action,
        decision_id: u64,
        offer_id: Option<u64>,
        offer: Box<ConstructionOffer>,
    },
    PostWorkSequence {
        game: Box<Game>,
        action: Action,
        answers: Vec<PendingResolution>,
        offer_id: Option<u64>,
    },
    WaresSalesmanHarvest {
        action: Action,
        prior_answers: Vec<PendingResolution>,
        offer: crate::pending::PendingDecision,
        id: u64,
    },
    MushroomSequence(MushroomSequence),
    A073Sow {
        action: Action,
        id: Option<u64>,
    },
    CubeCutter(CubeCutterHarvest),
    Feeding(HarvestWork),
    Breeding(HarvestWork, Vec<FeedingPlan>),
    /// Extra plow from cards like A091/B090/B091 (AfterWorkerSpaces/IfUsed).
    /// Stores the engine's pending decision so we can resolve it via the
    /// headless default (first valid site) or present it to the human.
    PlowFields {
        decision_id: u64,
        valid_sites: Vec<usize>,
        amount: u32,
        source_card: String,
        cost: Option<(Good, u32)>,
    },
}

#[derive(Clone)]
enum HarvestWork {
    PaidPlow {
        prior: Box<HarvestWork>,
        source: OwnerPlowSource,
        position: Option<usize>,
        id: u64,
    },
    Ordinary(Action),
    NightSchool(Action),
    WaresSalesman {
        action: Action,
        prior_answers: Vec<PendingResolution>,
        answer: PendingResolution,
    },
    Mushroom(MushroomWork),
    A073Sow {
        action: Action,
        answer: PendingResolution,
    },
    PostWorkSequence {
        action: Action,
        answers: Vec<PendingResolution>,
    },
    Furrows {
        action: Action,
        planting: Option<Plant>,
    },
    Construction {
        action: Action,
        decision_id: u64,
        offer_id: u64,
        choice: Box<PendingResolution>,
    },
}

/// Staged real engine state: only the final breeding confirmation adopts it.
#[derive(Clone)]
struct CubeCutterHarvest {
    staged: Box<Game>,
    work: HarvestWork,
    id: Option<u64>,
}

impl CubeCutterHarvest {
    fn is_offer(game: &Game) -> bool {
        game.pending().is_some_and(|pending| {
            if pending.context["night_school_field_choices"] == true {
                return pending.player == 0
                    && crate::returning_home::night_school_field_bonus(pending).is_some();
            }
            pending.player == 0
                && matches!(&pending.kind, PendingKind::HarvestDecisionWindow(window)
                if window.offer.card_id == "C098"
                    && window.offer.stage == HarvestSubStage::FieldPhaseAfterFields
                    && window.offer.optional
                    && window.offer.follow_up == Some(HarvestFollowUpAction::BonusPointExchange))
        })
    }

    fn phase(&self) -> Option<&'static str> {
        match self.staged.pending().map(|pending| &pending.kind) {
            Some(PendingKind::HarvestFeedingPlans) => Some("feeding"),
            Some(PendingKind::HarvestBreedingPlans) => Some("breeding"),
            _ => None,
        }
    }

    fn check_id(&self, input: &Value) -> Result<(), String> {
        if self.id.is_none() || input.get("decision_id").and_then(Value::as_u64) != self.id {
            return Err(
                "現在のサイコロ彫りの選択ではありません。画面を再表示してください。".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone)]
enum ConstructionOffer {
    CattlePurchase {
        cost: u32,
        options: Vec<crate::engine::AnimalPlan>,
    },
    Fireplace(Vec<crate::pending::ImprovementOption>),
    StoneCompany {
        majors: Vec<crate::pending::ImprovementOption>,
        minors: Vec<crate::pending::MinorImprovementOption>,
    },
    SiteManager(Vec<crate::pending::SiteManagerOption>),
    Renovation(Option<crate::engine::ConstructionQuote>),
    Rooms {
        valid_sites: Vec<usize>,
        default_sites: Vec<usize>,
        discount: u32,
        price: Option<crate::engine::ConstructionQuote>,
        supply: crate::model::Supply,
    },
}
impl ConstructionOffer {
    fn decision(&self, id: u64) -> Value {
        match self {
            Self::CattlePurchase { cost, options } => json!({
                "type":"b166_cattle_purchase", "player":0, "source_card":"B166",
                "decision_id":id, "cost":cost, "options":options,
            }),
            Self::Fireplace(options) => json!({
                "type":"hollow_warden_fireplace", "player":0,"source_card":"A139",
                "decision_id":id,
                "options": options.iter().map(|o| json!({
                    "improvement_id":o.improvement_id, "cost":o.cost,
                })).collect::<Vec<_>>(),
            }),
            Self::StoneCompany { majors, minors } => json!({
                "type":"a023_improvement_action", "player":0,"source_card":"A023",
                "decision_id":id,
                "must_spend_stone":true,
                "options": majors.iter().map(|o| json!({
                    "kind":"major", "id":o.improvement_id, "cost":o.cost,
                })).chain(minors.iter().map(|o| json!({
                    "kind":"minor", "id":o.card_id, "cost":o.cost,
                }))).collect::<Vec<_>>(),
            }),
            Self::SiteManager(options) => json!({
                "type":"site_manager_purchase", "player":0,"source_card":"D095",
                "decision_id":id,
                "options":options.iter().map(|o| json!({
                    "improvement":o.improvement, "cost":o.cost,
                    "exchange":match o.mode {
                        crate::engine::PurchaseMode::Exchange(item) => Some(item),
                        _ => None,
                    },
                })).collect::<Vec<_>>(),
            }),
            Self::Renovation(quote) => {
                let mut value = web_dwelling_plan_decision(id);
                if let Some(quote) = quote {
                    value["payment"] = json!(quote);
                }
                value
            }
            Self::Rooms {
                valid_sites,
                default_sites,
                discount,
                price,
                supply,
            } => json!({
                "type":"build_rooms","player":0,"source_card":"A149","trigger_space":Space::TravelingPlayers,
                "valid_sites":valid_sites,"default_sites":default_sites,"reed_discount_per_room":discount,
                "decision_id":id,"payment":price,"supply":supply,
            }),
        }
    }
    fn resolve(&self, input: &Value, id: u64) -> Result<PendingResolution, String> {
        check_construction_id(input, id)?;
        if input.get("improvement_id").is_some()
            && !matches!(self, Self::Fireplace(_) | Self::StoneCompany { .. })
        {
            return Err("現在の建築・改築選択ではありません。".into());
        }
        if input.get("card_id").is_some() && !matches!(self, Self::StoneCompany { .. }) {
            return Err("現在の建築・改築選択ではありません。".into());
        }
        match self {
            Self::CattlePurchase { options, .. } => {
                let choice = input
                    .get("option")
                    .ok_or("牛の置き先か辞退を指定してください。")?;
                if !choice.is_null()
                    && !choice
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .is_some_and(|i| i < options.len())
                {
                    return Err("提示された置き先を選んでください。".into());
                }
                Ok(PendingResolution::Custom {
                    payload: json!({"option":choice}),
                })
            }
            Self::Fireplace(options) => {
                if [
                    "confirmed",
                    "with_wood",
                    "sites",
                    "wood_sites",
                    "planting",
                    "cancel",
                ]
                .iter()
                .any(|key| input.get(*key).is_some())
                {
                    return Err("かまどを一つだけ指定してください。".into());
                }
                let id = input
                    .get("improvement_id")
                    .and_then(Value::as_str)
                    .ok_or("提示されたかまどを選んでください。")?;
                let improvement_index = options
                    .iter()
                    .position(|o| o.improvement_id == id)
                    .ok_or("このかまどは選べません。")?;
                Ok(PendingResolution::ImprovementAction { improvement_index })
            }
            Self::StoneCompany { majors, minors } => {
                if input.as_object().is_none_or(|object| object.len() != 3) {
                    return Err("石切り場後の進歩を一つ選んでください。".into());
                }
                let kind = input
                    .get("kind")
                    .and_then(Value::as_str)
                    .ok_or("進歩の種類を指定してください。")?;
                let candidate_id = input
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or("提示された進歩を選んでください。")?;
                let improvement_index = match kind {
                    "major" => majors
                        .iter()
                        .position(|option| option.improvement_id == candidate_id)
                        .ok_or("この大進歩は選べません。")?,
                    "minor" => {
                        majors.len()
                            + minors
                                .iter()
                                .position(|option| option.card_id == candidate_id)
                                .ok_or("この小進歩は選べません。")?
                    }

                    _ => return Err("提示された進歩を選んでください。".into()),
                };
                Ok(PendingResolution::ImprovementAction { improvement_index })
            }
            Self::SiteManager(options) => {
                if input.as_object().is_none_or(|object| object.len() != 3) {
                    return Err("大きい進歩と支払いを一つ選んでください。".into());
                }
                let index = input
                    .get("option")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|&n| n < options.len())
                    .ok_or("提示された支払いを選んでください。")?;
                let baking = serde_json::from_value(
                    input
                        .get("baking")
                        .cloned()
                        .ok_or("パン焼きの枚数を指定してください。")?,
                )
                .map_err(|_| "パン焼きの枚数を指定してください。")?;
                Ok(PendingResolution::SiteManagerPurchase {
                    option_index: index,
                    baking,
                })
            }
            Self::Rooms { .. } => {
                if input.get("confirmed").is_some() || input.get("with_wood").is_some() {
                    return Err("増築の支払いを選び直してください。".into());
                }
                let sites: Vec<usize> = serde_json::from_value(
                    input.get("sites").cloned().ok_or("sites are required")?,
                )
                .map_err(|e| e.to_string())?;
                match input.get("wood_sites") {
                    None => Ok(PendingResolution::BuildRooms { sites }),
                    Some(value) => Ok(PendingResolution::BuildRoomsWithWood {
                        sites,
                        wood_sites: serde_json::from_value(value.clone())
                            .map_err(|e| e.to_string())?,
                    }),
                }
            }
            Self::Renovation(quote) => {
                if input.get("sites").is_some() || input.get("wood_sites").is_some() {
                    return Err("改築の支払いを選び直してください。".into());
                }
                match (
                    input.get("confirmed").and_then(Value::as_bool),
                    input.get("with_wood"),
                ) {
                    (Some(confirmed), None) => Ok(PendingResolution::Renovate { confirmed }),
                    (Some(true), Some(Value::Bool(true))) if quote.is_some() => {
                        Ok(PendingResolution::RenovateWithWood)
                    }
                    _ => Err("改築するか、辞退するかを指定してください。".into()),
                }
            }
        }
    }
}

impl PendingHarvest {
    fn construction_id(&self) -> Option<u64> {
        match self {
            Self::Construction { offer_id, .. } => *offer_id,
            Self::Feeding(HarvestWork::Construction { offer_id, .. })
            | Self::Breeding(HarvestWork::Construction { offer_id, .. }, _) => Some(*offer_id),
            _ => None,
        }
    }
    fn fireplace(&self) -> bool {
        match self {
            Self::Construction { offer, .. } => {
                matches!(offer.as_ref(), ConstructionOffer::Fireplace(_))
            }
            Self::Feeding(HarvestWork::Construction { choice, .. })
            | Self::Breeding(HarvestWork::Construction { choice, .. }, _) => {
                matches!(choice.as_ref(), PendingResolution::ImprovementAction { .. })
            }
            _ => false,
        }
    }
    fn site_manager(&self) -> bool {
        match self {
            Self::Construction { offer, .. } => {
                matches!(offer.as_ref(), ConstructionOffer::SiteManager(_))
            }
            Self::Feeding(HarvestWork::Construction { choice, .. })
            | Self::Breeding(HarvestWork::Construction { choice, .. }, _) => {
                matches!(
                    choice.as_ref(),
                    PendingResolution::SiteManagerPurchase { .. }
                )
            }
            _ => false,
        }
    }
    fn rooms(&self) -> bool {
        match self {
            Self::Construction { offer, .. } => {
                matches!(offer.as_ref(), ConstructionOffer::Rooms { .. })
            }
            Self::Feeding(HarvestWork::Construction { choice, .. })
            | Self::Breeding(HarvestWork::Construction { choice, .. }, _) => matches!(
                choice.as_ref(),
                PendingResolution::BuildRooms { .. } | PendingResolution::BuildRoomsWithWood { .. }
            ),
            _ => false,
        }
    }
}

impl HarvestWork {
    fn action(&self) -> &Action {
        match self {
            Self::PaidPlow { prior, .. } => prior.action(),
            Self::Mushroom(work) => &work.action,
            Self::Ordinary(action)
            | Self::NightSchool(action)
            | Self::A073Sow { action, .. }
            | Self::WaresSalesman { action, .. }
            | Self::Furrows { action, .. }
            | Self::PostWorkSequence { action, .. }
            | Self::Construction { action, .. } => action,
        }
    }

    fn preview(&self, game: &Game, feeding: Option<&[FeedingPlan]>) -> Result<PublicState, String> {
        self.final_work_projection(game)?
            .project_harvest_after_final_work(feeding)
    }

    fn final_work_projection(&self, game: &Game) -> Result<Game, String> {
        match self {
            Self::Ordinary(action) => game.preview_final_work_for_harvest(action, None, None, None),
            Self::NightSchool(_) => {
                let mut projected = game.search_clone();
                projected.pending = None;
                Ok(projected)
            }
            Self::Mushroom(work) => work.final_work_projection(game),
            Self::A073Sow { action, answer } => {
                let mut projected = game.search_clone();
                let first = projected.apply_with_decisions(action.clone())?;
                if !matches!(first, Transition::Paused(ref p) if a073_sow(p, 0)) {
                    return Err("農業用肥料の選択を再現できません。".into());
                }
                if !matches!(
                    projected.preview_resume_a073_sow(answer.clone(), action.space)?,
                    Transition::Completed
                ) {
                    return Err("収穫前に別の効果の選択が必要です。".into());
                }
                Ok(projected)
            }
            Self::WaresSalesman {
                action,
                prior_answers,
                answer,
            } => {
                let mut projected = game.search_clone();
                let step = projected.apply_with_decisions(action.clone())?;
                let Transition::Paused(offer) =
                    replay_wares_salesman_prefix(&mut projected, step, prior_answers)?
                else {
                    return Err("Wares Salesman harvest choice did not recur".into());
                };
                if offer.wares_salesman_options().is_none() {
                    return Err("expected a Wares Salesman harvest choice".into());
                }
                let Transition::Completed =
                    projected.preview_resume_wares_salesman(answer.clone(), action.space)?
                else {
                    return Err("another decision remains before harvest".into());
                };
                Ok(projected)
            }
            Self::PaidPlow {
                prior,
                source,
                position,
                ..
            } => {
                let (planting, construction) = match prior.as_ref() {
                    Self::Ordinary(_) => (None, None),
                    Self::Furrows { planting, .. } => (planting.as_ref(), None),
                    Self::Construction { choice, .. } => (None, Some(choice.as_ref())),
                    Self::PaidPlow { .. }
                    | Self::PostWorkSequence { .. }
                    | Self::NightSchool(_)
                    | Self::A073Sow { .. }
                    | Self::WaresSalesman { .. }
                    | Self::Mushroom(_) => {
                        return Err("この選択の後に種子図鑑は使用できません。".into())
                    }
                };
                game.preview_final_work_for_harvest(
                    prior.action(),
                    planting,
                    construction,
                    Some((*source, position.as_slice())),
                )
            }

            Self::Furrows { action, planting } => {
                game.preview_final_work_for_harvest(action, planting.as_ref(), None, None)
            }
            Self::PostWorkSequence { action, answers } => {
                if !game.will_harvest_after_work() {
                    return Err("収穫前の追加効果を再現できません。".into());
                }
                let mut projected = game.search_clone();
                let mut step = projected.apply_with_decisions(action.clone())?;
                if !(animal_purchase_work_space(action.space)
                    || action.space == Space::Farmland
                    || crate::on_play_real_actions::shelter_work_play(&game.card_set, action)
                    || crate::paper_knife::worker_play_space(Some(action.space))
                    || projected.pending().is_some_and(|p| {
                        c016_fences(p, 0)
                            || crate::paper_knife::web_sequence_offer(&projected, p).is_some()
                    }))
                {
                    return Err("収穫前の追加効果を再現できません。".into());
                }
                for answer in answers {
                    if !matches!(step, Transition::Paused(_))
                        || !post_work_sequence_accepts_answer(&projected, answer)
                    {
                        return Err("収穫前のカード選択を再現できません。".into());
                    }
                    step = preview_resume_post_work_sequence(
                        &mut projected,
                        action.space,
                        answer.clone(),
                    )?;
                }
                if !matches!(step, Transition::Completed) {
                    return Err("先にカードの選択を確定してください。".into());
                }
                Ok(projected)
            }
            Self::Construction { action, choice, .. } => {
                game.preview_final_work_for_harvest(action, None, Some(choice), None)
            }
        }
    }
}

type StockProtectorOrder<'a> = (&'a [(String, usize, String)], u64);

fn e152_entry(pending: &PendingDecision) -> Option<usize> {
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        return None;
    };
    if pending.player != 0 {
        return None;
    }
    entries.iter().position(|entry| entry.card_id == "E152")
}

// Dry-run the actual reservation, including its deposit, before displaying
// hand choices. The request carries only an index into this owner's offer.
fn e152_options(game: &Game, entry: usize) -> Vec<(String, Detail)> {
    use crate::cards::{CardEffect, CardKind};
    let mut options = Vec::new();
    for id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(id) else {
            continue;
        };
        if card.kind != CardKind::MinorImprovement {
            continue;
        }
        let order = card.effects.iter().find_map(|effect| match effect {
            CardEffect::OnPlayPlaceAlternatingPayloads { first, second, .. } => {
                Some([*first, *second])
            }
            _ => None,
        });
        let count = card.effects.iter().find_map(|effect| match effect {
            CardEffect::OnPlayPlaceAlternatingPayloads { .. } => Some(2),
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                Some(if *max_exchanges >= 2 { 13 } else { 4 })
            }
            CardEffect::OnPlayChoiceGain { options } => Some(options.len()),
            CardEffect::OnPlayPayAlternativeCost { options } => Some(options.len()),
            CardEffect::OnPlayBuyAnimalWithFood { options } => Some(options.len() + 1),
            CardEffect::OnPlayExchangeUpTo { max_amount, .. } => Some(*max_amount as usize + 1),
            CardEffect::OnPlayReturnStablesForGood { max_stables, .. } => {
                Some(*max_stables as usize + 1)
            }
            _ => None,
        });
        for option in 0..count.unwrap_or(1) {
            let (label, detail) = if let Some(payloads) = order {
                (
                    format!(
                        "{id}（先に{}）",
                        match payloads[option] {
                            crate::model::RoundSpacePayload::Good { .. } => "資材",
                            crate::model::RoundSpacePayload::Animal { .. } => "家畜",
                            _ => "その他",
                        }
                    ),
                    Detail::PlayMinorRoundSpaceOrder {
                        card_id: id.clone(),
                        first_payload: payloads[option],
                    },
                )
            } else if count.is_some() {
                (
                    format!("{id}（選択肢{}）", option + 1),
                    Detail::PlayMinorChoice {
                        card_id: id.clone(),
                        option,
                    },
                )
            } else {
                (
                    id.clone(),
                    Detail::PlayMinor {
                        card_id: id.clone(),
                    },
                )
            };
            let answer = PendingResolution::RoundSpace {
                entry,
                detail: Some(detail.clone()),
            };
            if game.clone().resolve_pending_and_resume(answer).is_ok() {
                options.push((label, detail));
            }
        }
    }
    options
}

// Canonical committed order decisions can be saved and restored without
// a separate frontend staging record.
fn d091_entry(pending: &crate::pending::PendingDecision, current: u8) -> Option<(usize, u32)> {
    use crate::model::{RoundSpaceAction, RoundSpacePayload};
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        return None;
    };
    if *round != current {
        return None;
    }
    entries
        .iter()
        .enumerate()
        .find_map(|(index, entry)| match entry.action {
            Some(RoundSpaceAction::Plow { food_cost: 1 })
                if entry.card_id == "D091"
                    && matches!(entry.payload, RoundSpacePayload::FieldTile) =>
            {
                Some((index, 1))
            }
            _ => None,
        })
}

fn d091_offer(game: &Game) -> Option<(u64, usize, u32, Vec<usize>)> {
    let pending = game.pending().filter(|pending| pending.player == 0)?;
    let (index, food_cost) = d091_entry(pending, game.public.round)?;
    let player = &game.public.players[0];
    let cells = if player.supply.food < food_cost {
        Vec::new()
    } else {
        (0..crate::model::FARM_CELLS)
            .filter(|&cell| crate::engine::plow_at(&mut player.clone(), cell, true).is_ok())
            .collect()
    };
    Some((pending.id, index, food_cost, cells))
}

/// Position and card id of the first free round-start plow reservation
/// (A019 手押し鋤 / B020 鎖状農具) inside the queued decision.
fn free_plow_entry(
    pending: &crate::pending::PendingDecision,
    current: u8,
) -> Option<(usize, &str)> {
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        return None;
    };
    if *round != current {
        return None;
    }
    entries
        .iter()
        .enumerate()
        .find(|(_, entry)| crate::round_boundary::is_free_plow_reservation(entry))
        .map(|(index, entry)| (index, entry.card_id.as_str()))
}

/// The human owner's free plow offer.
struct FreePlowOffer {
    decision_id: u64,
    entry: usize,
    card_id: String,
    /// Every currently legal farm cell. The placement costs nothing, so
    /// unlike D091 鋤手 no food check gates the cells.
    cells: Vec<usize>,
}

impl FreePlowOffer {
    /// Printed card name for the player-facing messages.
    fn card_name(&self) -> &'static str {
        if self.card_id == "B020" {
            "鎖状農具"
        } else {
            "手押し鋤"
        }
    }
}

fn free_plow_offer(game: &Game) -> Option<FreePlowOffer> {
    let pending = game.pending().filter(|pending| pending.player == 0)?;
    let (entry, card_id) = free_plow_entry(pending, game.public.round)?;
    let player = &game.public.players[0];
    let cells = (0..crate::model::FARM_CELLS)
        .filter(|&cell| crate::engine::plow_at(&mut player.clone(), cell, true).is_ok())
        .collect();
    Some(FreePlowOffer {
        decision_id: pending.id,
        entry,
        card_id: card_id.to_owned(),
        cells,
    })
}

/// A CPU owner accepts the free placement on the engine's deterministic
/// first legal cell; with no legal cell the reservation is declined (the
/// printed offer is a "may").
fn cpu_free_plow_cell(game: &Game, owner: usize) -> Option<Detail> {
    let player = game.public.players.get(owner)?;
    (0..crate::model::FARM_CELLS)
        .find(|&cell| crate::engine::plow_at(&mut player.clone(), cell, true).is_ok())
        .map(|cell| Detail::Plow { cell })
}

#[derive(serde::Serialize)]
struct D091StableOffer {
    entry: usize,
    card_id: String,
    cells: Vec<usize>,
}

fn d091_stable_offers(game: &Game) -> Vec<D091StableOffer> {
    use crate::model::{RoundSpaceAction, RoundSpacePayload};
    let Some(pending) = game.pending().filter(|pending| pending.player == 0) else {
        return Vec::new();
    };
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        return Vec::new();
    };
    if *round != game.public.round {
        return Vec::new();
    }
    let played = &game.public.players[0].played_cards;
    let has_d091 = played.iter().any(|id| id == "D091");
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            matches!(entry.action, Some(RoundSpaceAction::BuildStable))
                && matches!(entry.payload, RoundSpacePayload::Stable)
                && if entry.card_id == "A089" {
                    played.iter().any(|id| id == "A089")
                } else {
                    has_d091
                }
        })
        .map(|(entry, delivery)| D091StableOffer {
            entry,
            card_id: delivery.card_id.clone(),
            cells: (0..crate::model::FARM_CELLS)
                .filter(|&cell| {
                    game.clone()
                        .resolve_pending_and_resume(PendingResolution::RoundSpace {
                            entry,
                            detail: Some(Detail::Build {
                                rooms: vec![],
                                stables: vec![cell],
                            }),
                        })
                        .is_ok()
                })
                .collect(),
        })
        .collect()
}

fn stock_protector_order<'a>(
    game: &Game,
    decision: &'a crate::pending::PendingDecision,
) -> Option<StockProtectorOrder<'a>> {
    let PendingKind::ChooseTriggerOrder { triggers, .. } = &decision.kind else {
        return None;
    };
    let crate::pending::Continuation::PostWork {
        completion, resume, ..
    } = &decision.continuation
    else {
        return None;
    };
    (decision.player == 0
        && game
            .stock_protector_offer(0, completion.action.space, resume.space_applied)
            .is_some())
    .then_some((triggers.as_slice(), decision.id))
}

fn animal_purchase_work_space(space: Space) -> bool {
    space == Space::GrainSeeds || crate::space_use_extra_action_ops::is_lessons_space(space)
}

fn preview_resume_animal_purchase(
    game: &mut Game,
    space: Space,
    resolution: PendingResolution,
) -> Result<Transition, String> {
    if space == Space::GrainSeeds {
        game.preview_resume_grain_sequence(resolution)
    } else {
        game.preview_resume_lesson_animal_purchase(resolution, space)
    }
}

fn animal_teacher_offer(game: &Game, id: u64) -> Option<Value> {
    let pending = game.pending().filter(|decision| decision.player == 0)?;
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A168"
        || payload["type"] != "optional_buy_animal"
        || payload["mode"] != "table"
    {
        return None;
    }
    let player = &game.public.players[pending.player];
    let choices = [
        ("sheep", Animal::Sheep, "sheep_food"),
        ("boar", Animal::Boar, "boar_food"),
        ("cattle", Animal::Cattle, "cattle_food"),
    ];
    let mut options = Vec::new();
    for (name, animal, key) in choices {
        let cost = u32::try_from(payload[key].as_u64()?).ok()?;
        for plan in
            crate::card_events::fixed_animal_purchase_options(player, animal, cost, &game.card_set)
        {
            options.push(json!({"animal":name,"cost":cost,"plan":plan}));
        }
    }
    Some(json!({
        "type":"a168_animal_purchase", "player":0, "source_card":"A168", "decision_id":id,
        "options":options,
    }))
}

/// Show the engine's complete order whenever B166 shares the Grain Seeds
/// window. Mandatory effects need no separate response; unsupported later
/// prompts are never silently answered.
fn farmland_plow_order(pending: &crate::pending::PendingDecision) -> Option<Vec<&str>> {
    let PendingKind::ChooseTriggerOrder { triggers, .. } = &pending.kind else {
        return None;
    };
    if pending.player != 0
        || !matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
            if completion.action.space == Space::Farmland)
        || triggers.len() < 2
    {
        return None;
    }
    Some(
        triggers
            .iter()
            .map(|(source, _, _)| source.as_str())
            .collect(),
    )
}

fn preview_resume_post_work_sequence(
    game: &mut Game,
    space: Space,
    choice: PendingResolution,
) -> Result<Transition, String> {
    if game.pending().is_some_and(|p| c016_fences(p, 0)) {
        return game.preview_resume_c016_fences(choice, space);
    }
    if game
        .pending()
        .and_then(|p| shelter_offer(game, p, 0))
        .is_some()
    {
        return game.preview_resume_shelter(choice);
    }
    if game.pending().is_some_and(|pending| {
        crate::paper_knife::web_sequence_offer(game, pending).is_some()
            || crate::paper_knife::fishing_sibling_default(pending).is_some()
    }) {
        return game.preview_resume_paper_knife(choice, space);
    }
    if space == Space::Farmland {
        return game.preview_resume_farmland_plows(choice);
    }
    preview_resume_animal_purchase(game, space, choice)
}

fn cpu_paper_knife_work_default(
    game: &Game,
    pending: &PendingDecision,
) -> Option<PendingResolution> {
    if pending.player == 0 {
        return None;
    }
    if crate::paper_knife::web_sequence_offer(game, pending).is_some() {
        pending.headless_default_resolution()
    } else {
        crate::paper_knife::fishing_sibling_default(pending)
    }
}

fn post_work_sequence_accepts_answer(game: &Game, answer: &PendingResolution) -> bool {
    post_work_sequence_offer(game, 0).is_some()
        || game.pending().is_some_and(|pending| {
            crate::paper_knife::fishing_sibling_default(pending).as_ref() == Some(answer)
                || cpu_paper_knife_work_default(game, pending).as_ref() == Some(answer)
        })
}

fn web_shelter_decision(decision_id: u64, sites: &[usize], cancellable: bool) -> Value {
    json!({"type":"shelter_stable","player":0,"source_card":"A001",
        "decision_id":decision_id,"valid_sites":sites,"cancellable":cancellable})
}

fn web_shelter_resolution(
    input: &Value,
    id: u64,
    sites: &[usize],
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|input| input.len() == 2) {
        return Err("現在の雨除けの選択ではありません。".into());
    }
    let site_index: Option<usize> = serde_json::from_value(
        input
            .get("site_index")
            .cloned()
            .ok_or("厩の建設場所か辞退を指定してください。")?,
    )
    .map_err(|_| "提示された建設場所を選んでください。")?;
    if site_index.is_some_and(|i| i >= sites.len()) {
        return Err("提示された建設場所を選んでください。".into());
    }
    Ok(PendingResolution::BuildStable { site_index })
}

fn shelter_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    if let Some(sites) = crate::on_play_real_actions::shelter_pending_sites(game, pending) {
        return Some(web_shelter_decision(id, sites, true));
    }
    if crate::on_play_real_actions::shelter_preceding_cottar(game, pending) {
        if let PendingKind::ChooseGain { options, .. } = &pending.kind {
            return Some(json!({
                "type":"shelter_cottar","player":0,"source_card":"E122",
                "decision_id":id,"options":options,"cancellable":true,
            }));
        }
    }
    None
}

fn post_work_sequence_offer(game: &Game, id: u64) -> Option<Value> {
    let decision = game.pending().filter(|decision| decision.player == 0)?;
    if c016_fences(decision, 0) {
        return Some(c016_view(game, id, true));
    }
    if let Some(offer) = shelter_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(mut choice) = crate::paper_knife::web_sequence_offer(game, decision) {
        choice["decision_id"] = json!(id);
        return Some(choice);
    }
    if let Some(cards) = farmland_plow_order(decision) {
        return Some(json!({"type":"farmland_trigger_order","decision_id":id,"cards":cards}));
    }
    if matches!(&decision.continuation, crate::pending::Continuation::PostWork { completion, .. }
        if completion.action.space == Space::Farmland)
    {
        match &decision.kind {
            PendingKind::PlowFields {
                source_card,
                valid_sites,
                amount,
                cost,
                trigger_space: Space::Farmland,
                ..
            } => {
                return Some(json!({
                    "type":"farmland_plow", "decision_id":id, "source_card":source_card,
                    "valid_sites":valid_sites, "amount":amount, "cost":cost,
                }))
            }
            PendingKind::BakeBread {
                source_card,
                trigger_space: Space::Farmland,
            } => {
                return Some(json!({
                    "type":"farmland_bake", "decision_id":id, "source_card":source_card,
                }))
            }
            _ => {}
        }
    }
    if let Some(offer) = animal_teacher_offer(game, id) {
        return Some(offer);
    }
    if let Some((cost, options)) = decision.b166_purchase() {
        let mut offer = ConstructionOffer::CattlePurchase { cost, options }.decision(id);
        offer["cancellable"] = json!(true);
        return Some(offer);
    }
    let a168_lessons = matches!(
        &decision.continuation,
        crate::pending::Continuation::PostWork { completion, .. }
            if crate::space_use_extra_action_ops::is_lessons_space(completion.action.space)
    ) && game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "A168");
    match &decision.kind {
        PendingKind::BeforeWorkerExchange {
            source_card,
            pay_good: Good::Grain,
            pay_amount,
            gain_good: Good::Food,
            gain_amount,
            ..
        } if source_card == "B063" => Some(json!({
            "type":"a168_b063_exchange", "player":0, "source_card":"B063",
            "decision_id":id, "grain":pay_amount, "food":gain_amount,
        })),
        PendingKind::Custom {
            source_card,
            payload,
        } if a168_lessons
            && source_card == "D092"
            && payload["type"] == "optional_family_growth_penalty" =>
        {
            Some(json!({
                "type":"a168_d092_growth", "player":0, "source_card":"D092",
                "decision_id":id, "bonus_point_delta":payload["bonus_point_delta"],
            }))
        }
        PendingKind::Custom {
            source_card,
            payload,
        } if source_card == "B063"
            && payload["type"] == "after_worker_optional"
            && payload["action"] == "optional_exchange"
            && payload["space"] == json!(Space::Lessons)
            && game.public.players[0]
                .played_cards
                .iter()
                .any(|card| card == "A168") =>
        {
            Some(json!({
                "type":"a168_b063_exchange", "player":0, "source_card":"B063",
                "decision_id":id, "grain":payload["cost_amount"], "food":payload["receive_amount"],
            }))
        }
        PendingKind::ChooseTriggerOrder { triggers, .. }
            if triggers
                .iter()
                .any(|(source, _, _)| source == "B166" || source == "A168") =>
        {
            Some(json!({ "type":"b166_trigger_order", "decision_id":id,
                "cards":triggers.iter().map(|(source, _, _)| source).collect::<Vec<_>>() }))
        }
        PendingKind::Custom { source_card, .. }
            if source_card == "C142"
                && decision.context["type"] == "after_worker_optional_bundle_gain" =>
        {
            Some(json!({ "type":"b166_c142_choice", "decision_id":id }))
        }
        _ => None,
    }
}

impl Session {
    fn resolve_post_work_sequence(&mut self, input: &Value) -> Result<(), String> {
        let Some(PendingHarvest::PostWorkSequence {
            game,
            action,
            answers,
            offer_id: Some(id),
        }) = self.pending.as_ref()
        else {
            return Err("現在の牛飼いの女の選択ではありません。".into());
        };
        check_construction_id(input, *id)?;
        if input.get("cancel").and_then(Value::as_bool) == Some(true) {
            if game
                .pending()
                .and_then(crate::paper_knife::web_offer)
                .is_some()
            {
                return Err("抽選をやり直すことはできません。".into());
            }
            self.pending = None;
            return Ok(());
        }
        let offer = post_work_sequence_offer(game, *id).ok_or("カードの選択を確認できません。")?;
        let choice = match offer["type"].as_str() {
            Some("c016_fences") => c016_answer(input, *id)?,
            Some("a003_granted_purchase" | "a003_grant_order") => {
                paper_knife_grant_answer(input, &offer)?
            }
            Some("a003_select" | "a003_drawn") => PendingResolution::Custom {
                payload: input
                    .get("paper_knife")
                    .cloned()
                    .ok_or("ペーパーナイフの選択がありません。")?,
            },
            Some("shelter_stable") => {
                let sites = game
                    .pending()
                    .and_then(|p| crate::on_play_real_actions::shelter_pending_sites(game, p))
                    .ok_or("雨除けの建設場所がありません。")?;
                web_shelter_resolution(input, *id, sites)?
            }
            Some("shelter_cottar") => {
                let PendingKind::ChooseGain { options, .. } =
                    &game.pending().ok_or("追加選択がありません。")?.kind
                else {
                    return Err("小作農の選択がありません。".into());
                };
                let chosen = input["gain_index"]
                    .as_u64()
                    .and_then(|i| usize::try_from(i).ok())
                    .and_then(|i| options.get(i))
                    .ok_or("提示された小作農の資材を選んでください。")?
                    .clone();
                PendingResolution::ChooseGain { chosen }
            }
            Some("a003_gain") => {
                let PendingKind::ChooseGain { options, .. } =
                    &game.pending().ok_or("追加選択がありません。")?.kind
                else {
                    return Err("追加選択が不正です。".into());
                };
                let index = input["gain_index"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("追加の品物を選んでください。")?;
                let chosen = options.get(index).cloned().ok_or("選べない品物です。")?;
                PendingResolution::ChooseGain { chosen }
            }
            Some("b166_trigger_order" | "farmland_trigger_order") => {
                let chosen_order = if let Some(order) = input.get("order") {
                    serde_json::from_value::<Vec<usize>>(order.clone())
                        .map_err(|_| "すべてのカードの順番を選んでください。")?
                } else {
                    match (
                        offer["cards"].as_array().map(Vec::len),
                        input["first"].as_u64(),
                    ) {
                        (Some(2), Some(0)) => vec![0, 1],
                        (Some(2), Some(1)) => vec![1, 0],
                        _ => return Err("すべてのカードの順番を選んでください。".into()),
                    }
                };
                PendingResolution::ChooseTriggerOrder { chosen_order }
            }
            Some("farmland_plow") => {
                let chosen = match (input.get("cell"), input.get("cells")) {
                    (Some(Value::Null), None) => Vec::new(),
                    (Some(cell), None) => vec![cell.as_u64().ok_or("畑を指定してください。")?],
                    (None, Some(cells)) => serde_json::from_value::<Vec<u64>>(cells.clone())
                        .map_err(|_| "畑の一覧が正しくありません。")?,
                    _ => return Err("畑を選ぶか、辞退してください。".into()),
                };
                let sites = offer["valid_sites"]
                    .as_array()
                    .ok_or("畑の候補がありません。")?;
                let site_indices = chosen
                    .into_iter()
                    .map(|cell| {
                        sites
                            .iter()
                            .position(|site| site.as_u64() == Some(cell))
                            .ok_or("この場所には畑を作れません。")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                PendingResolution::PlowFields { site_indices }
            }
            Some("farmland_bake") => {
                let confirmed = input["confirmed"]
                    .as_bool()
                    .ok_or("製パンまたは辞退を指定してください。")?;
                PendingResolution::BakeBread { confirmed }
            }
            Some("b166_c142_choice") => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("てき屋の受諾か辞退を選んでください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed":confirmed}),
                }
            }
            Some("a168_b063_exchange") => {
                let confirmed = input["confirmed"]
                    .as_bool()
                    .ok_or("追加効果を受諾するか辞退してください。")?;
                if matches!(
                    game.pending().map(|pending| &pending.kind),
                    Some(PendingKind::BeforeWorkerExchange { source_card, .. }) if source_card == "B063"
                ) {
                    PendingResolution::BeforeWorkerExchange { take: confirmed }
                } else {
                    PendingResolution::Custom {
                        payload: json!({"confirmed":confirmed}),
                    }
                }
            }
            Some("a168_d092_growth") => {
                let confirmed = input["confirmed"]
                    .as_bool()
                    .ok_or("追加効果を受諾するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed":confirmed}),
                }
            }
            Some("a168_animal_purchase") => {
                let payload = match input.get("option") {
                    Some(Value::Null) => json!({"confirmed":false}),
                    Some(option) => {
                        let index = option
                            .as_u64()
                            .and_then(|number| usize::try_from(number).ok())
                            .ok_or("買う家畜と置き先を選んでください。")?;
                        offer["options"]
                            .as_array()
                            .and_then(|options| options.get(index))
                            .cloned()
                            .ok_or("現在選べる家畜の購入ではありません。")?
                    }
                    None => return Err("家畜を買うか辞退してください。".into()),
                };
                PendingResolution::Custom { payload }
            }
            Some("b166_cattle_purchase") => {
                let (cost, options) = game
                    .pending()
                    .and_then(|decision| decision.b166_purchase())
                    .ok_or("牛の購入を確認できません。")?;
                ConstructionOffer::CattlePurchase { cost, options }.resolve(input, *id)?
            }
            _ => return Err("未対応の追加選択です。".into()),
        };
        let mut trial = (**game).clone();
        let harvesting = self.game.will_harvest_after_work();
        let mut step = if harvesting {
            preview_resume_post_work_sequence(&mut trial, action.space, choice.clone())?
        } else {
            trial.resolve_pending_and_resume(choice.clone())?
        };
        let mut answers = answers.clone();
        answers.push(choice);
        if offer["type"]
            .as_str()
            .is_some_and(|kind| kind.starts_with("a003_"))
        {
            while let Some(answer) = trial
                .pending()
                .and_then(crate::paper_knife::fishing_sibling_default)
            {
                step = if harvesting {
                    preview_resume_post_work_sequence(&mut trial, action.space, answer.clone())?
                } else {
                    trial.resolve_pending_and_resume(answer.clone())?
                };
                answers.push(answer);
            }
        }
        let mut next = self.clone();
        match step {
            Transition::Completed => {
                if harvesting {
                    next.queue_harvest(HarvestWork::PostWorkSequence {
                        action: action.clone(),
                        answers,
                    })?;
                    next.bind_stage_id();
                } else {
                    next.game = trial;
                    next.pending = None;
                    next.advance_cpu()?;
                }
            }
            Transition::Paused(_) => {
                if post_work_sequence_offer(&trial, 0).is_none() {
                    return Err("未対応の追加選択です。この手を取り消せます。".into());
                }
                next.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(trial),
                    action: action.clone(),
                    answers,
                    offer_id: Some(Self::next_stage_id()),
                });
            }
        }
        *self = next;
        Ok(())
    }
}

fn paper_knife_grant_answer(input: &Value, offer: &Value) -> Result<PendingResolution, String> {
    if offer["type"] == "a003_grant_order" {
        return Ok(PendingResolution::ChooseTriggerOrder {
            chosen_order: serde_json::from_value(input["order"].clone())
                .map_err(|_| "効果の順番を指定してください。")?,
        });
    }
    Ok(PendingResolution::MajorOrMinorImprovementAction {
        option: serde_json::from_value(
            input
                .get("option")
                .cloned()
                .ok_or("進歩を選んでください。")?,
        )
        .map_err(|_| "進歩の選択が不正です。")?,
    })
}

fn web_dwelling_plan_decision(decision_id: u64) -> Value {
    json!({
        "type": "dwelling_plan_renovation",
        "decision_id": decision_id,
        "player": 0,
        "source_card": "D002",
    })
}

fn check_construction_id(input: &Value, decision_id: u64) -> Result<(), String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(decision_id) {
        return Err("現在の建築・改築選択ではありません。画面を再表示してください。".into());
    }
    Ok(())
}

/// Recreate the original construction offer, then use the engine to validate
/// the human choice before committing anything. A later unsupported choice
/// leaves the caller's staged turn available for cancellation.
fn resolve_web_construction(
    game: &mut Game,
    decision_id: u64,
    choice: PendingResolution,
) -> Result<Transition, String> {
    if !game.pending().is_some_and(|p| {
        p.id == decision_id && p.player==0 && match &choice {
            PendingResolution::BuildRooms{..}|PendingResolution::BuildRoomsWithWood{..} =>
                matches!(&p.kind,PendingKind::BuildRooms{source_card,trigger_space:Space::TravelingPlayers,..} if source_card=="A149"),
            PendingResolution::ImprovementAction { .. } =>
                crate::on_play_real_actions::hollow_warden_work_options(game, 0).is_some(),
            PendingResolution::SiteManagerPurchase { .. } =>
                matches!(&p.kind, PendingKind::SiteManagerPurchase { .. }),
            PendingResolution::Custom { .. } if p.b166_purchase().is_some() => true,
            _=>crate::on_play_real_actions::is_dwelling_plan_pending(game, p, 0),
        }
    }) {
        return Err("建築・改築の選択を再現できません。".into());
    }
    game.resolve_pending_and_resume(choice)
}

/// CPU-only final bonus offers are resolved without touching the human's
/// offer, regardless of which seat placed the final worker.
fn finish_cpu_final_bonus(game: &mut Game) -> Result<(), String> {
    for _ in 0..game.public.players.len() * 2 {
        let Some(pending) = game.pending() else { break };
        if pending.player == 0 {
            break;
        }
        let answer = if pending.asset_value_options().is_some() {
            PendingResolution::Custom {
                payload: json!({"purchase":null}),
            }
        } else if pending.is_d132_exemption_offer() {
            pending
                .headless_default_resolution()
                .ok_or("missing D132 decline")?
        } else if let PendingKind::FinalHarvestBonus {
            ref card_id,
            maximum,
        } = pending.kind
        {
            let count = if card_id == "E132" {
                let before = &game.public.players[pending.player];
                let rule = crate::harvest::final_bonus_exchange_rule(&game.card_set, card_id)
                    .ok_or("missing E132 scoring rule")?;
                (0..=maximum)
                    .filter_map(|count| {
                        let mut scored = before.clone();
                        crate::bonus_scoring_ops::apply_harvest_bonus_exchange(
                            &mut scored,
                            rule,
                            count,
                        )
                        .ok()?;
                        Some((
                            crate::score::score_with_cards(
                                crate::score::ScoringInput::new(
                                    &scored,
                                    game.cards.hands[pending.player].len(),
                                ),
                                &game.card_set,
                            )
                            .total,
                            std::cmp::Reverse(count),
                        ))
                    })
                    .max()
                    .map_or(0, |(_, count)| count.0)
            } else {
                maximum
            };
            PendingResolution::FinalHarvestBonus { count }
        } else {
            break;
        };
        game.resolve_pending_and_resume(answer)?;
    }
    Ok(())
}

/// Ordinary Web harvest already resolves older automatic card decisions.
/// Preserve that contract when keeping the new final-harvest offer.
fn finish_ordinary_harvest_before_final_bonus(
    game: &mut Game,
    mut transition: Transition,
) -> Result<Transition, String> {
    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
        let Transition::Paused(ref pending) = transition else {
            return Ok(transition);
        };
        if matches!(pending.kind, PendingKind::FinalHarvestBonus { .. })
            || pending.asset_value_options().is_some()
            || crate::returning_home::is_ale_benches_offer(pending)
            || pending.is_d132_exemption_offer()
        {
            return Ok(transition);
        }
        let default = crate::paper_knife::cpu_child_default(pending)
            .or_else(|| pending.kind.default_resolution())
            .ok_or("the card decision before this harvest requires a choice")?;
        transition = game.resolve_pending_and_resume(default)?;
    }
    Err("card decisions before final harvest did not converge".into())
}

pub(crate) fn finish_web_followups(
    game: &mut Game,
    mut transition: Transition,
) -> Result<(), String> {
    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
        let Transition::Paused(pending) = transition else {
            return Ok(());
        };
        if matches!(pending.kind, PendingKind::FinalHarvestBonus { .. })
            || pending.asset_value_options().is_some()
            || pending.is_d132_exemption_offer()
        {
            return finish_cpu_final_bonus(game);
        }
        if crate::round_boundary::keep_live_web_round_boundary(&pending)
            || crate::returning_home::keep_live_web_home_offer(&pending)
        {
            return Ok(());
        }
        if pending.player == 0 && plow_sites(&pending).is_some() {
            return Err("先に種子図鑑の支払いか辞退を確定してください。".into());
        }
        // #2715 gave ChooseTriggerOrder a one-shot headless default (offer
        // order) so seeded simulations never abort on a simultaneous-trigger
        // interrupt. The interactive web contract is unchanged: an unresolved
        // trigger order must keep refusing to finalize the move (Issue #109
        // regression coverage in tests/e2e/d002-dwelling-plan.test.cjs), so
        // the player can cancel instead of silently accepting the engine's
        // offer order.
        if matches!(pending.kind, PendingKind::ChooseTriggerOrder { .. }) {
            return Err("効果順の選択にはまだ対応していません。この手を取り消せます。".into());
        }
        let Some(default) = crate::paper_knife::cpu_child_default(&pending)
            .or_else(|| pending.kind.default_resolution())
        else {
            return Err("改築後の追加選択にはまだ対応していません。この手を取り消せます。".into());
        };
        transition = game.resolve_pending_and_resume(default)?;
    }
    Err("改築後の処理が上限を超えました。".into())
}

fn c016_fences(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(&pending.kind, PendingKind::GrantedAction {
            source_card,
            action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
            optional: true,
            ..
        } if source_card == "C016")
}

fn c016_view(game: &Game, id: u64, cancellable: bool) -> Value {
    json!({"type":"c016_fences", "player":0, "source_card":"C016", "decision_id":id,
        "cancellable":cancellable,"hints":game.fence_hints_for(Space::Fencing)})
}

fn c016_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id) {
        return Err("現在の畑の柵の選択ではありません。".into());
    }
    let value = input
        .get("detail")
        .ok_or("牧場を選ぶか、辞退してください。")?;
    let detail = if value.is_null() {
        None
    } else {
        let detail = serde_json::from_value::<Detail>(value.clone())
            .map_err(|_| "柵を建てる牧場の指定が不正です。")?;
        if !crate::cards::per_card_generated::c016::is_fencing_detail(&detail) {
            return Err("柵を建てる牧場を指定してください。".into());
        }
        Some(detail)
    };
    Ok(PendingResolution::GrantedAction { detail })
}

fn a073_sow(pending: &crate::pending::PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(&pending.kind, PendingKind::GrantedAction {
        source_card,
        action: crate::turn_flow_ops::GrantedActionKind::Sow,
        optional: true,
        ..
    } if source_card == "A073")
}

fn a073_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input["decision_id"].as_u64() != Some(id) {
        return Err("現在の農業用肥料の選択ではありません。".into());
    }
    let value = input
        .get("plantings")
        .ok_or("種まきまたは辞退を指定してください。")?;
    let detail = if value.is_null() {
        None
    } else {
        let plantings: Vec<Plant> =
            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        if plantings.is_empty() {
            return Err("種まきする畑を指定するか、辞退してください。".into());
        }
        Some(Detail::Sow { plantings, bake: 0 })
    };
    Ok(PendingResolution::GrantedAction { detail })
}

fn a073_view(id: u64) -> Value {
    json!({"type":"a073_sow", "player":0, "source_card":"A073", "decision_id":id})
}

fn web_furrows_decision(decision_id: u64, options: &[Plant]) -> Value {
    json!({
        "type": "furrows_sow",
        "decision_id": decision_id,
        "player": 0,
        "source_card": "D003",
        "options": options,
    })
}

fn web_furrows_resolution(input: &Value, decision_id: u64) -> Result<Option<Plant>, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(decision_id) {
        return Err("現在の種まき選択ではありません。画面を再表示してください。".into());
    }
    serde_json::from_value(
        input
            .get("planting")
            .cloned()
            .ok_or("種まきする畑と作物、または辞退を指定してください。")?,
    )
    .map_err(|_| "種まきの指定が不正です。".into())
}

fn replay_wares_salesman_prefix(
    game: &mut Game,
    mut step: Transition,
    answers: &[PendingResolution],
) -> Result<Transition, String> {
    for answer in answers {
        if !matches!(&step, Transition::Paused(pending)
            if game.wares_salesman_cpu_prefix_default(pending).as_ref() == Some(answer))
        {
            return Err("the earlier Wares Salesman choice path changed".into());
        }
        step = game.resolve_pending_and_resume(answer.clone())?;
    }
    Ok(step)
}

struct ManualHarvest {
    feeding: Vec<FeedingPlan>,
    breeding: Vec<BreedingPlan>,
}
impl HarvestDetailPolicy for ManualHarvest {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        self.feeding[obs.player_id].clone()
    }
    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        self.breeding[obs.player_id].clone()
    }
}
impl Session {
    pub fn new(config: Config) -> Result<Self, String> {
        let clock = crate::game_clock::GameClock::from_preset(
            config.players,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )?;
        let mut session = Self {
            game: Game::new(config),
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock,
            clock_match_id: next_clock_match_id(),
        };
        session.advance_cpu()?;
        Ok(session)
    }
    fn queue_or_apply(&mut self, action: Action) -> Result<(), String> {
        if self.game.will_harvest_after_work() {
            if self
                .game
                .public
                .players
                .iter()
                .any(|player| player.played_cards.iter().any(|card| card == "E144"))
            {
                let (mut step, mut probe) = self.game.probe_action(&action)?;
                let mut prior_answers = Vec::new();
                for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                    let Transition::Paused(offer) = step else {
                        break;
                    };
                    if offer.wares_salesman_options().is_some() {
                        if offer.player == 0 {
                            self.pending = Some(PendingHarvest::WaresSalesmanHarvest {
                                action,
                                prior_answers,
                                offer: *offer,
                                id: Self::next_stage_id(),
                            });
                            return Ok(());
                        }
                        let answer = offer
                            .headless_default_resolution()
                            .ok_or("missing E144 CPU harvest choice")?;
                        self.queue_harvest(HarvestWork::WaresSalesman {
                            action,
                            prior_answers,
                            answer,
                        })?;
                        self.bind_stage_id();
                        return Ok(());
                    }
                    let Some(answer) = probe.wares_salesman_cpu_prefix_default(&offer) else {
                        break;
                    };
                    // This probe does not commit work; preserve the existing
                    // fallback to normal harvest if it never reaches E144.
                    let Ok(next) = probe.resolve_pending_and_resume(answer.clone()) else {
                        break;
                    };
                    prior_answers.push(answer);
                    step = next;
                }
            }
            let worker = self.game.public.active_player;
            if worker != 0 && self.game.cards.hands[worker].iter().any(|id| id == "A003") {
                // The ordinary final-work preview dispatches older optional
                // effects without a pause. A real Paper Knife purchase needs
                // its continuation, even when all of its answers are CPU
                // defaults. Record those answers at the same staged boundary
                // used for the human and replay them with the submitted plans.
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if crate::paper_knife::web_sequence_offer(&projected, offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_paper_knife_work_default(&projected, offer)
                            .ok_or("the CPU Paper Knife continuation needs a choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU Paper Knife choices before harvest did not converge".into());
                }
            }
            self.queue_harvest(HarvestWork::Ordinary(action))
        } else {
            self.game
                .apply_web_round_boundary(action, &SimpleHarvestDetails)
                .map(|_| ())
        }
    }

    fn has_cube_cutter_rule(&self) -> bool {
        crate::harvest::field_bonus_exchange_rule(&self.game.card_set, "C098")
            == Some(&crate::bonus_scoring_ops::HarvestBonusExchangeRule::c098_cube_cutter())
    }

    /// Bring genuine recorded work and its explicit pre-harvest answer to an
    /// owned C098 offer. Never adopt this clone if the ordinary route applies.
    fn replay_final_work_to_card_offer(
        &self,
        work: &HarvestWork,
    ) -> Result<Option<Box<Game>>, String> {
        self.replay_final_work_to_card_offer_with_feeding(work, None)
    }

    fn replay_final_work_to_card_offer_with_feeding(
        &self,
        work: &HarvestWork,
        early_feeding: Option<Vec<FeedingPlan>>,
    ) -> Result<Option<Box<Game>>, String> {
        let mut staged = Box::new(self.game.clone());
        let action = work.action().clone();
        if early_feeding.is_none()
            && matches!(work, HarvestWork::Ordinary(_))
            && crate::returning_home::may_open_pre_harvest_offer(&staged)
        {
            // Probe Web's deterministic defaults (notably B060). Adopt
            // this route only if it reaches an actual A152/D018 owner decision.
            if staged
                .apply_web_round_boundary(action.clone(), &SimpleHarvestDetails)
                .is_ok()
                && staged
                    .pending()
                    .is_some_and(crate::returning_home::is_pre_harvest_offer)
            {
                return Ok(Some(staged));
            }
            staged = Box::new(self.game.clone());
        }
        let Ok(step) = staged.apply_with_plans(action, early_feeding, None, &SimpleHarvestDetails)
        else {
            return Ok(None);
        };
        match work {
            HarvestWork::NightSchool(_) => return Ok(None),
            HarvestWork::Ordinary(_) => {
                if let Transition::Paused(p) = &step {
                    if p.player != 0 && plow_sites(p).is_some() {
                        let resolution = p
                            .kind
                            .default_resolution()
                            .ok_or("CPU plow requires a legal default")?;
                        staged.resolve_pending_and_resume(resolution)?;
                    }
                }
            }
            HarvestWork::PaidPlow { .. }
            | HarvestWork::PostWorkSequence { .. }
            | HarvestWork::A073Sow { .. }
            | HarvestWork::WaresSalesman { .. }
            | HarvestWork::Mushroom(_) => {
                work.answer_cards(&mut staged, step)?;
            }
            HarvestWork::Furrows { planting, .. } => {
                let Transition::Paused(pending) = &step else {
                    return Ok(None);
                };
                if !crate::on_play_real_actions::is_furrows_pending(&staged, pending, 0) {
                    return Ok(None);
                }
                staged.resolve_pending_and_resume(PendingResolution::FurrowsSow {
                    planting: planting.clone(),
                })?;
            }
            HarvestWork::Construction {
                decision_id,
                choice,
                ..
            } => {
                if !matches!(step, Transition::Paused(_)) {
                    return Ok(None);
                }
                resolve_web_construction(&mut staged, *decision_id, (**choice).clone())?;
            }
        }
        Ok(Some(staged))
    }

    fn sync_night_school_harvest(&mut self) -> Result<(), String> {
        if self.pending.is_some() {
            return Ok(());
        }
        let direct_feeding = self
            .game
            .pending()
            .is_some_and(crate::returning_home::is_night_school_harvest);
        let cube_cutter = self.game.pending().is_some_and(|offer| {
            offer.context["night_school_field_choices"] == true
                && (CubeCutterHarvest::is_offer(&self.game)
                    || matches!(offer.kind, PendingKind::HarvestFeedingPlans))
        });
        if !direct_feeding && !cube_cutter {
            return Ok(());
        }
        let work = self
            .game
            .log
            .events
            .iter()
            .rev()
            .find(|event| event.kind == "work")
            .ok_or("Night-School Student harvest is missing its last work action")?;
        let action = serde_json::from_value(work.payload["Work"]["action"].clone())
            .map_err(|error| error.to_string())?;
        let work = HarvestWork::NightSchool(action);
        self.pending = Some(if cube_cutter {
            PendingHarvest::CubeCutter(CubeCutterHarvest {
                staged: Box::new(self.game.clone()),
                work,
                id: None,
            })
        } else {
            PendingHarvest::Feeding(work)
        });
        Ok(())
    }

    fn queue_harvest(&mut self, work: HarvestWork) -> Result<(), String> {
        let might_offer = crate::returning_home::may_open_pre_harvest_offer(&self.game);
        if self.has_cube_cutter_rule() || might_offer {
            if let Some(staged) = self.replay_final_work_to_card_offer(&work)? {
                if staged
                    .pending()
                    .is_some_and(crate::returning_home::is_pre_harvest_offer)
                {
                    self.game = *staged;
                    self.pending = None;
                    return Ok(());
                }
                if self.has_cube_cutter_rule() && CubeCutterHarvest::is_offer(&staged) {
                    self.pending = Some(PendingHarvest::CubeCutter(CubeCutterHarvest {
                        staged,
                        work,
                        id: None,
                    }));
                    return Ok(());
                }
            }
        }
        work.preview(&self.game, None)?;
        self.pending = Some(PendingHarvest::Feeding(work));
        Ok(())
    }

    fn next_stage_id() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    /// Assign IDs only to real published stages, never to a discarded probe.
    fn bind_stage_id(&mut self) {
        // Imported engine decisions may already be committed to the game
        // log, including an earlier D003 that resumes into a paid plow.
        if self.pending.is_none() {
            self.pending = self
                .game
                .pending()
                .and_then(|p| PaidPlowOffer::from_pending(p, None))
                .map(PendingHarvest::PaidPlow);
        }
        let id = match self.pending.as_mut() {
            Some(PendingHarvest::CubeCutter(stage)) => &mut stage.id,
            Some(PendingHarvest::PostWorkSequence { offer_id, .. }) => offer_id,
            Some(PendingHarvest::MushroomSequence(stage)) => &mut stage.id,
            Some(PendingHarvest::A073Sow { id, .. }) => id,
            Some(PendingHarvest::PaidPlow(offer)) => &mut offer.id,
            Some(PendingHarvest::PlowFields { .. }) => return, // decision_id already set from engine
            _ => return,
        };
        id.get_or_insert_with(Self::next_stage_id);
    }

    pub fn advance_cpu(&mut self) -> Result<(), String> {
        self.advance_cpu_with_budget(DecisionBudgetSpec::new(WEB_CPU_DECISION_LIMIT))
    }

    fn advance_cpu_with_budget(&mut self, spec: DecisionBudgetSpec) -> Result<(), String> {
        // The human's turn may have ended with the last action: commit it before
        // any CPU work, so CPU thinking time is never charged to the human.
        // Once the CPU has moved, the next human turn starts.
        self.settle_match_clock_at(now_millis())?;
        let result = self.advance_cpu_turns(spec);
        self.settle_match_clock_at(now_millis())?;
        result
    }

    fn advance_cpu_turns(&mut self, spec: DecisionBudgetSpec) -> Result<(), String> {
        let details: &dyn DetailPolicy = if self.game.card_set.enabled() {
            &CardChoiceDetails
        } else {
            &SimpleDetails
        };
        let evaluation = DetailAwareEvaluationPolicy {
            weights: WeightedEvaluationPolicy {
                prior_weight: 0.5,
                state_weight: 2.0,
            },
            details,
        };
        let mcts = MctsPolicy {
            simulations: self.budget,
            tree_depth: 2,
        };
        let space: &dyn SpacePolicy = if self.mcts { &mcts } else { &evaluation };
        for _ in 0..320 {
            finish_cpu_final_bonus(&mut self.game)?;
            if self.game.decline_night_school_cpu_field_choices()? {
                continue;
            }
            if let Some(pending) = self.game.pending() {
                if pending.player != 0 && crate::paper_knife::web_offer(pending).is_some() {
                    let answer = pending
                        .headless_default_resolution()
                        .ok_or("missing Paper Knife default")?;
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0 && pending.wares_salesman_options().is_some() {
                    let resolution = pending
                        .headless_default_resolution()
                        .ok_or("missing E144 CPU choice")?;
                    self.game.resolve_pending_and_resume(resolution)?;
                    continue;
                }
                if pending.player != 0
                    && (a073_sow(pending, pending.player) || c016_fences(pending, pending.player))
                {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::GrantedAction {
                            detail: None,
                        })?;
                    continue;
                }
                if let Some(entry) = crate::round_boundary::live_web_round_space_entry(pending)
                    .filter(|_| pending.player != 0)
                {
                    // Only the exact registered type can be declined; do not
                    // consume an unrelated reservation by position zero.
                    // The A019 手押し鋤 / B020 鎖状農具 offer is a FREE
                    // placement, so the CPU keeps the engine's deterministic
                    // auto-placement policy (first legal cell) instead of
                    // declining: declining a free field would only waste the
                    // reservation (the paid D091 鋤手 plow keeps its decline
                    // default). Resolve that very reservation: a D091 entry
                    // queued ahead of it must not receive the free cell.
                    let (entry, detail) = match free_plow_entry(pending, self.game.public.round) {
                        Some((free, _)) => (free, cpu_free_plow_cell(&self.game, pending.player)),
                        None => (entry, None),
                    };
                    self.game
                        .resolve_pending_and_resume(PendingResolution::RoundSpace {
                            entry,
                            detail,
                        })?;
                    continue;
                }
                if pending.player != 0 && matches!(pending.kind, PendingKind::RoundSpace { .. }) {
                    // A CPU reservation whose shape the web cannot present
                    // (not registered in `live_web_round_space_entry`) must
                    // not freeze the session behind a decision nobody can
                    // answer. Consume it with the engine's deterministic
                    // decline default; multi-entry rounds re-queue their
                    // remaining entries and drain here one at a time.
                    // Ordinary dealt cards never reach this fallback today —
                    // A019/B020/D091/E028 are registered above — so this only
                    // closes the dangling-decision gap for reservation shapes
                    // without a typed Web form.
                    let default = pending
                        .headless_default_resolution()
                        .ok_or("CPU round-space reservation has no default resolution")?;
                    self.game.resolve_pending_and_resume(default)?;
                    continue;
                }
                if pending.player != 0
                    && (crate::returning_home::night_school_site_manager(pending).is_some()
                        || crate::returning_home::night_school_fireplace(pending).is_some())
                {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::Custom {
                            payload: json!({"option":null}),
                        })?;
                    continue;
                }
                if pending.player != 0
                    && crate::returning_home::is_night_school_paper_maker(pending)
                {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::Custom {
                            payload: json!({"confirmed":false}),
                        })?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_pre_harvest_offer(pending) {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::Custom {
                            payload: json!({"action":"decline", "manual_harvest":true}),
                        })?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_ale_benches_offer(pending) {
                    let choice = pending
                        .headless_default_resolution()
                        .ok_or("missing A029 default")?;
                    self.game.resolve_pending_and_resume(choice)?;
                    continue;
                }
                if pending.player != 0 && crate::round_boundary::acquirer_offer(pending).is_some() {
                    let choice = pending
                        .headless_default_resolution()
                        .ok_or("missing E102 default")?;
                    self.game.resolve_pending_and_resume(choice)?;
                    continue;
                }
            }
            finish_cpu_final_bonus(&mut self.game)?;
            self.sync_night_school_harvest()?;
            self.bind_stage_id();
            if self.drafting()
                || self.decision_pending()
                || self.game.public.finished
                || self.game.public.active_player == 0
            {
                return Ok(());
            }
            let clock = spec.resolve();
            let used_fallback = self.take_cpu_turn(space, details, clock)?;
            let elapsed = clock.elapsed();
            if elapsed > clock.limit() {
                eprintln!(
                    "Web CPU decision exceeded {} ms: elapsed={} ms, fallback={used_fallback}",
                    clock.limit_ms(),
                    elapsed.as_millis()
                );
            }
        }
        Err("CPU turn count exceeded".into())
    }

    fn take_cpu_turn(
        &mut self,
        space: &dyn SpacePolicy,
        detail: &dyn DetailPolicy,
        clock: DecisionBudget,
    ) -> Result<bool, String> {
        // CPU turns are not charged to the match clock. The human's clock is
        // settled around them (see `advance_cpu_with_budget`), so CPU thinking
        // time never counts against the human.
        let player = self.game.public.active_player;
        let obs = self.game.observation(player)?;
        let legal = self.game.legal_spaces();
        let event_index = self.game.log.events.len() as u64;
        let mut rng = ChaCha8Rng::seed_from_u64(
            self.game.config.seed ^ event_index.wrapping_mul(0x9e37_79b9_7f4a_7c15),
        );
        let policies = WebCpuPolicies { space, detail };
        let mut attempted = None;
        if let Ok((action, outcome)) =
            resolve_decision_with_clock(&obs, &legal, &policies, &policies, &mut rng, Some(clock))
        {
            if self.try_cpu_candidate(&action) {
                return Ok(outcome.used_fallback());
            }
            attempted = Some(action);
        }

        // "Legal spaces" are candidate hints, not a proof for specific
        // details. If the chosen action fails, try inexpensive candidates in
        // board order. A failed attempt must not commit any part of a turn.
        for space in self.game.available_spaces() {
            if let Some(action) = fallback_detail(&obs, space) {
                if attempted.as_ref() != Some(&action) && self.try_cpu_candidate(&action) {
                    return Ok(true);
                }
            }
        }
        // Do not return private information about the CPU's rejected actions.
        Err("CPU could not produce a legal action".into())
    }

    fn try_cpu_candidate(&mut self, action: &Action) -> bool {
        let mut trial = self.clone();
        if trial.queue_or_apply(action.clone()).is_err() {
            return false;
        }
        *self = trial;
        true
    }

    fn drafting(&self) -> bool {
        self.draft.as_ref().is_some_and(|draft| !draft.game_started)
    }

    fn human_turn(&self) -> bool {
        !self.drafting()
            && !self.decision_pending()
            && !self.game.public.finished
            && self.game.public.active_player == 0
    }

    fn decision_pending(&self) -> bool {
        self.pending.is_some() || self.game.has_pending()
    }

    fn can_restore_draft(&self) -> bool {
        self.draft.is_none()
            && !self.decision_pending()
            && !self.game.public.finished
            && self.game.public.round == 1
            // A fresh session may already contain the CPU's opening turn.
            && self.game.log.events.iter().all(|event| event.player != Some(0))
    }

    pub fn view(&self) -> Value {
        let human_turn = self.human_turn();
        let decision = match &self.pending {
            Some(PendingHarvest::PaidPlow(offer))=>offer.view(),
            Some(PendingHarvest::MushroomSequence(stage)) => stage.view(),
            Some(PendingHarvest::A073Sow { id, .. }) => id.map(a073_view),
            Some(PendingHarvest::PostWorkSequence { game, offer_id, .. }) => offer_id.and_then(|id| post_work_sequence_offer(game, id)),
            Some(PendingHarvest::WaresSalesmanHarvest { offer, id, .. }) => Some(json!({
                "type":"wares_salesman","source_card":"E144","decision_id":id,
                "converter":offer.context["converter"],"options":offer.wares_salesman_options()
            })),
            Some(PendingHarvest::CubeCutter(stage)) if CubeCutterHarvest::is_offer(&stage.staged) =>
                stage.id.map(|id| {
                    let source = stage.staged.pending()
                        .and_then(crate::returning_home::night_school_field_bonus)
                        .unwrap_or("C098");
                    let e112_fields = self.cube_cutter_e112_fields(stage).unwrap_or_default();
                    let mut view = json!({"type":"cube_cutter","player":0,"source_card":source,"decision_id":id});
                    if !e112_fields.is_empty() {
                        view["e112_fields"] = json!(e112_fields);
                    }
                    view
                }),
            // These Night-School stages already have a complete harvest UI.
            // Do not project the engine's backing continuation as an
            // unsupported decision ahead of the feeding/breeding editor.
            Some(PendingHarvest::Feeding(HarvestWork::NightSchool(_)))
            | Some(PendingHarvest::Breeding(HarvestWork::NightSchool(_), _)) => None,
            Some(PendingHarvest::CubeCutter(stage))
                if matches!(&stage.work, HarvestWork::NightSchool(_)) =>
            {
                None
            }
            Some(PendingHarvest::Furrows {
                decision_id,
                options,
                ..
            }) => Some(web_furrows_decision(*decision_id, options)),
            Some(PendingHarvest::Construction {
                offer_id, offer, ..
            }) => offer_id.map(|id| offer.decision(id)),
            Some(PendingHarvest::PlowFields {
                decision_id,
                valid_sites,
                amount,
                source_card,
                cost,
            }) => Some(json!({
                "type": "plow_fields",
                "player": 0,
                "source_card": source_card,
                "decision_id": decision_id,
                "valid_sites": valid_sites,
                "amount": amount,
                "food_cost": cost.map(|(_, c)| c).unwrap_or(0),
            })),
            _ => self.game.pending().map(|pending| match &pending.kind {
                PendingKind::RoundSpace { .. } if e152_entry(pending).is_some() => {
                    let entry = e152_entry(pending).unwrap();
                    let options: Vec<_> = e152_options(&self.game, entry)
                        .into_iter()
                        .map(|(label, _)| label)
                        .collect();
                    json!({"type":"e152_minor","decision_id":pending.id,"options":options})
                },
                PendingKind::RoundSpace { .. } if free_plow_offer(&self.game).is_some() => {
                    // B020 鎖状農具 shares A019's typed form; `source_card`
                    // tells the two apart.
                    let offer = free_plow_offer(&self.game).unwrap();
                    json!({"type":"a019_plow","decision_id":offer.decision_id,
                        "source_card":offer.card_id,"card_name":offer.card_name(),"cells":offer.cells})
                },
                PendingKind::ChooseGain { options, .. }
                    if pending.player == 0 && pending.wares_salesman_options().is_some() =>
                    json!({"type":"wares_salesman","source_card":"E144","decision_id":pending.id,
                        "converter":pending.context["converter"],"options":options}),
                PendingKind::RoundSpace { .. } if d091_offer(&self.game).is_some() => {
                    let (id, _, cost, cells) = d091_offer(&self.game).unwrap();
                    json!({"type":"d091_plow","decision_id":id,"cost":cost,"cells":cells,"stables":d091_stable_offers(&self.game)})
                },
                PendingKind::RoundSpace { .. } if !d091_stable_offers(&self.game).is_empty() => {
                    json!({"type":"d091_stable","decision_id":pending.id,"stables":d091_stable_offers(&self.game)})
                },
                _ if pending.player == 0 && crate::paper_knife::web_sequence_offer(&self.game, pending).is_some() =>
                {
                    crate::paper_knife::web_sequence_offer(&self.game, pending).unwrap_or(Value::Null)
                },
                PendingKind::ChooseTriggerOrder { triggers, .. }
                    if matches!(&pending.continuation, crate::pending::Continuation::FreeRenovation { .. }) =>
                {
                    json!({"type":"e013_trigger_order","player":0,"decision_id":pending.id,
                           "cards":triggers.iter().map(|(card, _, _)| card).collect::<Vec<_>>()})
                }
                PendingKind::AfterRenovationBuildStable { source_card, cells, .. }
                    if matches!(&pending.continuation, crate::pending::Continuation::FreeRenovation { .. }) =>
                {
                    json!({"type":"e013_renovation_stable","player":0,"decision_id":pending.id,
                           "source_card":source_card,"cells":cells})
                }
                PendingKind::ChooseTriggerOrder { .. } if stock_protector_order(&self.game, pending).is_some() => {
                    let (triggers, id) = stock_protector_order(&self.game, pending).unwrap();
                    json!({"type":"b094_trigger_order","decision_id":id,"cards":triggers.iter().map(|(source, _, _)| source).collect::<Vec<_>>()})
                },
                PendingKind::Custom { .. } if pending.player == 0 && pending.is_stock_protector_offer() =>
                    json!({"type":"b094_followup","decision_id":pending.id}),
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::night_school_fireplace(pending).is_some() =>
                {
                    let mut view = ConstructionOffer::Fireplace(
                        crate::returning_home::night_school_fireplace(pending).unwrap_or_default()
                    ).decision(pending.id);
                    view["night_school"] = json!(true);
                    view
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::night_school_site_manager(pending).is_some() =>
                {
                    let mut view = ConstructionOffer::SiteManager(
                        crate::returning_home::night_school_site_manager(pending).unwrap_or_default()
                    ).decision(pending.id);
                    view["night_school"] = json!(true);
                    view
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_night_school_paper_maker(pending) =>
                {
                    json!({"type":"night_school_paper_maker", "decision_id":pending.id})
                },
                PendingKind::Custom { source_card, .. }
                    if pending.player == 0 && (crate::returning_home::is_night_school_offer(pending)
                        || crate::returning_home::is_d097_free_occupation_offer(pending)) =>
                {
                    json!({
                        "type": "night_school",
                        "source_card": source_card,
                        "decision_id": pending.id,
                        "options": crate::returning_home::night_school_choices(pending).unwrap_or_default(),
                    })
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_paid_farmland_offer(pending) =>
                {
                    json!({
                        "type": "steam_plow",
                        "decision_id": pending.id,
                        "options": crate::returning_home::farmland_plow_options(&self.game, 0),
                    })
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_ale_benches_offer(pending) =>
                {
                    json!({"type":"ale_benches", "decision_id":pending.id})
                },
                PendingKind::Custom { source_card, .. } if source_card == "E102" && pending.player == 0 => {
                    use crate::round_boundary::{acquirer_offer, RoundBoundaryOfferKind};
                    match acquirer_offer(pending).map(|offer| offer.kind) {
                        Some(RoundBoundaryOfferKind::AcquirerPurchase { cost, options }) => json!({
                            "type":"acquirer_purchase", "player":0, "source_card":"E102",
                            "decision_id":pending.id, "cost":cost, "options":options
                        }),
                        _ => json!({"type":"unsupported"}),
                    }
                },
                PendingKind::BeforeWorkerExchange {
                    source_card,
                    pay_good: Good::Grain,
                    pay_amount,
                    gain_good: Good::Food,
                    gain_amount,
                    ..
                } if pending.player == 0 && source_card == "B063" => json!({
                    "type":"a168_b063_exchange", "player":0, "source_card":"B063",
                    "decision_id":pending.id, "grain":pay_amount, "food":gain_amount,
                }),
                PendingKind::BuildRooms {
                    source_card,
                    valid_sites,
                    default_sites,
                    reed_discount_per_room,
                    trigger_space,
                } => json!({
                    "type": "build_rooms",
                    "player": pending.player,
                    "source_card": source_card,
                    "valid_sites": valid_sites,
                    "default_sites": default_sites,
                    "reed_discount_per_room": reed_discount_per_room,
                    "trigger_space": trigger_space,
                }),
                PendingKind::FurrowsSow { options }
                    if crate::on_play_real_actions::is_furrows_pending(&self.game, pending, 0) =>
                {
                    web_furrows_decision(pending.id, options)
                }
                PendingKind::Custom { .. }
                    if pending.player == 0 && pending.asset_value_options().is_some() =>
                {
                    json!({"type":"asset_value_purchase", "decision_id":pending.id,
                        "options":pending.asset_value_options()})
                },
                PendingKind::HarvestDecisionWindow(_)
                    if pending.player == 0 && pending.is_d132_exemption_offer() =>
                {
                    let player = &self.game.public.players[0];
                    let sites = crate::cards::unused_scoring_space_indices(player);
                    let maximum = sites.len().min(player.supply.food as usize);
                    json!({"type":"d132_exemption","decision_id":pending.id,
                        "sites":sites,"maximum":maximum})
                }
                PendingKind::FinalHarvestBonus { card_id, maximum }
                    if pending.player == 0 && matches!(card_id.as_str(), "D099" | "E132") =>
                {
                    json!({"type":"final_harvest_bonus","player":0,"source_card":card_id,
                        "decision_id":pending.id,"maximum":maximum})
                }
                PendingKind::SpendResource {
                    source_card,
                    options,
                    optional,
                } => json!({
                    "type": "spend_resource",
                    "player": pending.player,
                    "source_card": source_card,
                    "options": options,
                    "optional": optional,
                }),
                _ if c016_fences(pending, 0) => c016_view(&self.game, pending.id, false),
                _ if a073_sow(pending, 0) => a073_view(pending.id),
                _ => json!({"type": "unsupported"}),
            }),
        };
        let harvest = match &self.pending {
            None
            | Some(
                PendingHarvest::PaidPlow(_)
                | PendingHarvest::PostWorkSequence { .. }
                | PendingHarvest::WaresSalesmanHarvest { .. }
                | PendingHarvest::MushroomSequence(_)
                | PendingHarvest::Furrows { .. }
                | PendingHarvest::A073Sow { .. }
                | PendingHarvest::Construction { .. }
                | PendingHarvest::PlowFields { .. },
            ) => Value::Null,
            Some(PendingHarvest::CubeCutter(stage)) => stage.phase().map_or(Value::Null, |phase| {
                json!({
                    "phase":phase,"preview":&stage.staged.public,"decision_id":stage.id,
                })
            }),
            Some(PendingHarvest::Feeding(action)) => {
                let mut projected = action
                    .final_work_projection(&self.game)
                    .expect("validated action");
                projected
                    .prepare_pre_harvest()
                    .expect("validated harvest preparation");
                let e112_fields = if projected.card_set.definition("E112").is_some()
                    && projected.public.players[0]
                        .played_cards
                        .iter()
                        .any(|id| id == "E112")
                {
                    crate::harvest::e112_standing_grain_fields(&projected.public.players[0])
                } else {
                    Vec::new()
                };
                let mut view = json!({
                    "phase": "feeding",
                    "preview": projected.project_harvest_after_preparation(None).expect("validated harvest"),
                });
                if !e112_fields.is_empty() {
                    view["e112_fields"] = json!(e112_fields);
                }
                view
            }
            Some(PendingHarvest::Breeding(action, feeding)) => json!({
                "phase": "breeding",
                "preview": action.preview(&self.game, Some(feeding)).expect("validated plans"),
            }),
        };
        let detail_hints = if human_turn {
            let mut map = serde_json::Map::new();
            for space in self.game.available_spaces() {
                if let Ok(Value::String(key)) = serde_json::to_value(space) {
                    let hints = self.game.detail_hints(space);
                    if let Ok(mut value) = serde_json::to_value(&hints) {
                        let player = &self.game.public.players[0];
                        let set = &self.game.card_set;
                        let quote = match space {
                            Space::FarmExpansion => crate::engine::room_quote(player, 0, set),
                            Space::HouseRedevelopment | Space::FarmRedevelopment => {
                                crate::engine::renovation_quote(player, set)
                            }
                            _ => None,
                        };
                        if let Some(quote) = quote {
                            value["payment"] = json!(quote);
                        }
                        if matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment) {
                            value["renovation_payments"] =
                                json!(self.game.worker_renovation_quotes(space));
                        }
                        if let Some(wood) = self.wood_expert_hints(space) {
                            value["wood_expert"] = wood;
                        }
                        if space == Space::MeetingPlace
                            && player.played_cards.iter().any(|id| id == "D131")
                        {
                            value["d131_payments"] =
                                json!(self.d131_meeting_place_payments(&hints.improvements));
                        }
                        map.insert(key, value);
                    }
                }
            }
            Value::Object(map)
        } else {
            Value::Object(serde_json::Map::new())
        };
        let human_player = &self.game.public.players[0];
        let free_action_hints = if human_turn {
            let mut hints = json!(crate::hints::free_action_hints(human_player));
            let exchanges: Vec<_> = self
                .game
                .legal_anytime_actions(0)
                .into_iter()
                .filter(|action| {
                    matches!(
                        action,
                        FreeAction::CardAnytime {
                            payload: crate::engine::AnytimePayload::RateMix(_)
                                | crate::engine::AnytimePayload::FarmAnimalExchange(_),
                            ..
                        }
                    )
                })
                .collect();
            if !exchanges.is_empty() {
                hints["exchanges"] = json!(exchanges);
            }
            let crop_moves: Vec<_> = self
                .game
                .legal_anytime_actions(0)
                .into_iter()
                .filter(|action| {
                    matches!(
                        action,
                        FreeAction::CardAnytime {
                            payload: crate::engine::AnytimePayload::MoveCrop { .. },
                            ..
                        }
                    )
                })
                .collect();
            if !crop_moves.is_empty() {
                hints["crop_moves"] = json!(crop_moves);
            }
            let renovation = self.game.legal_anytime_actions(0).into_iter().find(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "E013")
            });
            if let Some(action) = renovation {
                hints["e013_renovation"] = json!(action);
            }
            hints
        } else {
            Value::Null
        };
        let fence_hints = if human_turn {
            serde_json::to_value(self.game.fence_hints()).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let b026_fence_only = human_turn
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B026")
            && self.game.legal_spaces().contains(&Space::GrainUtilization)
            && crate::engine::can_fence(&self.game.public.players[0]);
        let b026_fence_hints =
            b026_fence_only.then(|| self.game.fence_hints_for(Space::GrainUtilization));

        let farm_redevelopment_fence_hints = if human_turn
            && self
                .game
                .public
                .revealed
                .contains(&crate::model::RoundCard::FarmRedevelopment)
        {
            serde_json::to_value(self.game.fence_hints_for(Space::FarmRedevelopment))
                .unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let feeding_hints = match &self.pending {
            Some(PendingHarvest::CubeCutter(stage)) if stage.phase() == Some("feeding") => {
                serde_json::to_value(crate::hints::feeding_hints(&stage.staged.public.players[0]))
                    .unwrap_or(Value::Null)
            }
            Some(PendingHarvest::Feeding(action)) => action
                .preview(&self.game, None)
                .ok()
                .map(|preview| {
                    serde_json::to_value(crate::hints::feeding_hints(&preview.players[0]))
                        .unwrap_or(Value::Null)
                })
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let breeding_hints = match &self.pending {
            Some(PendingHarvest::CubeCutter(stage)) if stage.phase() == Some("breeding") => {
                serde_json::to_value(crate::hints::breeding_hints(
                    &stage.staged.public.players[0],
                ))
                .unwrap_or(Value::Null)
            }
            Some(PendingHarvest::Breeding(action, feeding)) => action
                .preview(&self.game, Some(feeding))
                .ok()
                .map(|preview| {
                    serde_json::to_value(crate::hints::breeding_hints(&preview.players[0]))
                        .unwrap_or(Value::Null)
                })
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let mut view = json!(
            {
                "harvest": harvest,
                "decision": decision,
                "hand": &self.game.cards.hands[0],
                "card_definitions": &self.game.card_set.definitions,
                "card_enabled": self.game.card_set.enabled(),
                "public": &self.game.public,
                "legal": if human_turn { self.game.legal_spaces() } else { vec![] },
                "available": if human_turn { self.game.available_spaces() } else { vec![] },
                "detail_hints": detail_hints,
                "free_action_hints": free_action_hints,
                "fence_hints": fence_hints,
                "b026_fence_only": b026_fence_only,
                "b026_fence_hints": b026_fence_hints,
                "farm_redevelopment_fence_hints": farm_redevelopment_fence_hints,
                "a089_free_stables": 4usize.saturating_sub(
                    self.game.public.players[0].stables_budget_used()
                ),
                "feeding_hints": feeding_hints,
                "breeding_hints": breeding_hints,
                "standings": match standings_for_game(&self.game) {
                    Ok(standings) => json!(standings),
                    Err(error) => json!({ "error": error.to_string() }),
                },
                "last_actions": self.game.log.events.iter().rev().take(5).map(|e| json!({
                    "player": e.player,
                    "kind": &e.kind,
                    "space": e.payload.get("Work").and_then(|w| w.get("action"))
                        .and_then(|a| a.get("space")),
                })).collect::<Vec<_>>(),
                "mcts": self.mcts,
                "seed": self.game.config.seed,
                "draft": self
                    .draft
                    .as_ref()
                    .and_then(|draft| draft_json(draft, 0).ok())
                    .unwrap_or(Value::Null),
            }
        );
        // An unlimited match shows no clock, so its view keeps its shape.
        if !matches!(self.clock.mode, crate::game_clock::ClockMode::Unlimited) {
            view["clock"] = self.clock_view();
        }
        if let Some(id) = self
            .pending
            .as_ref()
            .and_then(PendingHarvest::construction_id)
        {
            let key = if self.pending.as_ref().is_some_and(PendingHarvest::fireplace) {
                "cancel_fireplace_id"
            } else if self
                .pending
                .as_ref()
                .is_some_and(PendingHarvest::site_manager)
            {
                "cancel_site_manager_id"
            } else if self.pending.as_ref().is_some_and(PendingHarvest::rooms) {
                "cancel_room_build_id"
            } else {
                "cancel_dwelling_plan_id"
            };
            view[key] = json!(id);
        }
        if let Some(id) = self.cancel_plow_id() {
            view["cancel_paid_plow_id"] = json!(id);
        }
        if let Some(PendingHarvest::CubeCutter(stage)) = &self.pending {
            view["cube_cutter_id"] = json!(stage.id);
        }
        view
    }

    /// Wood still in the price after normal discounts. The explicit plan
    /// is validated again by the same engine when previewed or committed.
    fn d131_meeting_place_payments(
        &self,
        candidates: &[Improvement],
    ) -> std::collections::BTreeMap<Improvement, Vec<u32>> {
        use crate::alt_action_access::MajorBoardRow;
        use crate::model::{CostSubstitutionEntry, CostSubstitutionPlan, CostSubstitutionScope};

        let owner = &self.game.public.players[0];
        let defs = &self.game.card_set.definitions;
        let Ok(payer) = crate::cards::payer_before_improvement_cost(defs, owner) else {
            return Default::default();
        };
        let scope = CostSubstitutionScope::ImprovementCost;
        candidates
            .iter()
            .copied()
            .filter(|&item| MajorBoardRow::of(item) == MajorBoardRow::Lower)
            .filter_map(|item| {
                // Meeting Place's existing purchase uses via_minor=true and
                // no space-scoped argument. Quote that same cost on the payer.
                let costs =
                    crate::engine::major_improvement_cost_on_space(defs, &payer, item, true, None)
                        .ok()?;
                let cap = if payer.wood_expert_discount(scope) {
                    costs.get(&Good::Wood).copied().unwrap_or(0).min(2)
                } else {
                    0
                };
                let choices: Vec<_> = (0..=cap)
                    .filter(|&amount| {
                        let plan = if amount == 0 {
                            CostSubstitutionPlan::default()
                        } else {
                            CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                                material_from: Good::Wood,
                                material_to: Good::Food,
                                amount,
                            }])
                        };
                        payer
                            .resolve_cost_with_substitution_plan(scope, &costs, Some(&plan))
                            .is_ok()
                    })
                    .collect();
                (!choices.is_empty()).then_some((item, choices))
            })
            .collect()
    }

    fn wood_expert_hints(&self, space: Space) -> Option<Value> {
        use crate::cards::CardKind;
        use crate::model::CostSubstitutionScope;
        use std::collections::BTreeMap;
        let owner = &self.game.public.players[0];
        let allows_minor = matches!(
            space,
            Space::MajorImprovement
                | Space::MeetingPlace
                | Space::FamilyGrowthWithRoom
                | Space::ModestFamilyGrowth
        );
        let allows_major = matches!(space, Space::MajorImprovement | Space::HouseRedevelopment);
        if !(allows_major || allows_minor)
            || !owner.wood_expert_discount(CostSubstitutionScope::ImprovementCost)
        {
            return None;
        }
        let cap = |costs: &BTreeMap<Good, u32>| costs.get(&Good::Wood).copied().unwrap_or(0).min(2);
        let mut minors = BTreeMap::new();
        if allows_minor {
            for card in self.game.cards.hands[0]
                .iter()
                .filter_map(|id| self.game.card_set.definition(id))
                .filter(|card| card.kind == CardKind::MinorImprovement)
            {
                if let Some(costs) =
                    crate::cards::card_costs(card, owner, 0, Some(self.game.public.round))
                {
                    let remaining = cap(&costs);
                    if remaining > 0 {
                        minors.insert(&card.id, remaining);
                    }
                }
            }
        }
        let mut majors = BTreeMap::new();
        if allows_major {
            for &item in &self.game.public.improvement_market {
                if let Ok(costs) = crate::engine::major_improvement_cost_on_space(
                    &self.game.card_set.definitions,
                    owner,
                    item,
                    false,
                    Some(space),
                ) {
                    let remaining = cap(&costs);
                    if remaining > 0 {
                        majors.insert(item, remaining);
                    }
                }
            }
        }
        Some(json!({"minor": minors, "major": majors}))
    }

    // ---- M11 draft foundation (Issue #104) --------------------------------

    fn draft(&self) -> Result<&DraftWeb, String> {
        self.draft.as_ref().ok_or("no draft session".into())
    }

    pub fn draft_view(&self) -> Result<Value, String> {
        draft_json(self.draft()?, 0)
    }

    /// Start a draft using the project-adopted clockwise direction for both
    /// kinds. The 7-7 phase order remains an explicit choice (#155).
    pub fn start_draft(&mut self, input: &Value) -> Result<(), String> {
        if self.decision_pending() {
            return Err("対戦の選択を完了してからドラフトを開始してください。".into());
        }
        let mode = match input.get("mode").and_then(Value::as_str) {
            Some("deal_7") => DraftMode::Deal7,
            Some("draft_7_7") => DraftMode::Draft77,
            Some("draft_10_7_simultaneous") => DraftMode::Draft10_7Simultaneous,
            Some("draft_10_7_sequential") => DraftMode::Draft10_7Sequential,
            Some("choose_10_7") => DraftMode::Choose10_7,
            _ => return Err("unknown draft mode".into()),
        };
        let players = input.get("players").and_then(Value::as_u64).unwrap_or(2) as usize;
        if !(2..=4).contains(&players) {
            return Err("draft players must be 2, 3 or 4".into());
        }
        let direction_occupation = parse_direction(
            input.get("direction_occupation").and_then(Value::as_str),
            "direction_occupation",
        )?;
        let direction_minor = parse_direction(
            input.get("direction_minor").and_then(Value::as_str),
            "direction_minor",
        )?;
        let occupation_phase_first = match input.get("occupation_phase_first") {
            Some(value) => value
                .as_bool()
                .ok_or("occupation_phase_first must be a boolean")?,
            None if mode == DraftMode::Draft77 => {
                return Err("draft_7_7 requires an explicit occupation_phase_first".into())
            }
            None => true,
        };
        let seed = input.get("seed").and_then(Value::as_u64).unwrap_or(42);
        let pool_kind = input
            .get("pool")
            .and_then(Value::as_str)
            .unwrap_or("implemented");
        let (card_set, pool, deck_version, ruleset_id) = web_draft_pool(pool_kind, mode, players)?;
        let draft_ai = match input.get("draft_ai").and_then(Value::as_str) {
            None | Some("random") => DraftAiKind::Random,
            Some("card_value") => DraftAiKind::CardValue,
            Some("synergy") => DraftAiKind::Synergy,
            Some(other) => return Err(format!("unknown draft AI: {other}")),
        };
        let catalog = card_catalog(&card_set);
        let setup = DraftSetup {
            mode,
            ruleset: DraftRuleset::explicit(
                ruleset_id,
                direction_occupation,
                direction_minor,
                occupation_phase_first,
            ),
            pool,
            player_count: players,
            seed,
            deck_version,
        };
        let state = setup.start()?;
        self.draft = Some(DraftWeb {
            setup,
            state,
            card_set,
            pool_kind: pool_kind.to_string(),
            catalog,
            game_started: false,
            draft_ai,
        });
        Ok(())
    }

    /// Seed a real game from the completed draft. The whole operation runs on a
    /// clone, so a rejected request (incomplete draft, wrong player count, or a
    /// fixture card missing from the card set) leaves the session untouched.
    pub fn start_draft_game(&mut self, input: &Value) -> Result<(), String> {
        let budget = input.get("budget").and_then(Value::as_u64).unwrap_or(8);
        if !(1..=256).contains(&budget) {
            return Err("MCTS simulations must be 1..=256".into());
        }
        let mut next = self.clone();
        let config = {
            let draft = next.draft.as_ref().ok_or("no draft session")?;
            if draft.game_started {
                return Err("a game was already started from this draft".into());
            }
            Config {
                players: draft.state.player_count,
                seed: input.get("seed").and_then(Value::as_u64).unwrap_or(42),
                additional_action_space_enabled: input
                    .get("extra")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            }
        };
        let clock = fresh_match_clock(input, config.players)?;
        let game = {
            let draft = next.draft.as_ref().ok_or("no draft session")?;
            start_game_from_draft(&draft.state, draft.card_set.clone(), config)?
        };
        next.game = game;
        next.clock = clock;
        next.clock_match_id = next_clock_match_id();
        next.pending = None;
        next.mcts = input.get("ai").and_then(Value::as_str) == Some("mcts");
        next.budget = budget as usize;
        if let Some(draft) = next.draft.as_mut() {
            draft.game_started = true;
        }
        next.advance_cpu()?;
        *self = next;
        Ok(())
    }

    /// Human seat 0 commits one round pick; the CPU seats then follow.
    pub fn draft_pick(&mut self, input: &Value) -> Result<(), String> {
        let token = input
            .get("token")
            .and_then(Value::as_u64)
            .ok_or("draft token is required")?;
        let occupation = optional_string(input.get("occupation"))?;
        let minor = optional_string(input.get("minor"))?;
        // Whole request is transactional: the human commit and every CPU
        // follow-up either all apply or none do.
        let mut next = self.draft.clone().ok_or("no draft session")?;
        next.state.commit_pick(0, token, occupation, minor)?;
        auto_commit_cpus(&mut next)?;
        self.draft = Some(next);
        Ok(())
    }

    /// Human seat 0 finalises a 10-7 non-draft hand; the CPU seats follow.
    pub fn draft_choice(&mut self, input: &Value) -> Result<(), String> {
        let token = input
            .get("token")
            .and_then(Value::as_u64)
            .ok_or("draft token is required")?;
        let occupations = string_list(input.get("occupations"), "occupations")?;
        let minors = string_list(input.get("minors"), "minors")?;
        let mut next = self.draft.clone().ok_or("no draft session")?;
        next.state.commit_choice(0, token, occupations, minors)?;
        auto_commit_cpus(&mut next)?;
        self.draft = Some(next);
        Ok(())
    }

    pub fn reset_draft(&mut self) {
        self.draft = None;
    }

    // ---- M9 save / restore (Issue #92) ------------------------------------

    // The only staged post-work sequence supported by this sidecar is
    // Paper Knife's final-worker choice. The authoritative pre-work game is
    // still saved normally; a reload proves the exact staged branch by replay.
    fn paper_knife_sidecar(&self) -> Result<Option<Value>, String> {
        let Some(PendingHarvest::PostWorkSequence {
            game,
            action,
            answers,
            ..
        }) = self.pending.as_ref()
        else {
            return Ok(None);
        };
        let Some(decision) = game
            .pending()
            .filter(|p| crate::paper_knife::web_offer(p).is_some())
        else {
            return Ok(None);
        };
        Ok(Some(json!({
            "action":action, "answers":answers, "decision":decision, "staged_integrity":game.integrity_hash(),
        })))
    }

    fn restore_paper_knife_sidecar(&mut self, value: &Value) -> Result<(), String> {
        if self.game.pending().is_some()
            || !self.game.will_harvest_after_work()
            || self.game.public.active_player != 0
        {
            return Err("Paper Knife save does not precede the human's last harvest worker".into());
        }
        let action: Action =
            serde_json::from_value(value["action"].clone()).map_err(|error| error.to_string())?;
        let answers: Vec<PendingResolution> =
            serde_json::from_value(value["answers"].clone()).map_err(|error| error.to_string())?;
        if answers.len() > 7 {
            return Err("invalid Paper Knife answer count".into());
        }
        let mut staged = self.game.clone();
        staged.apply_with_decisions(action.clone())?;
        for answer in &answers {
            if !staged.pending().is_some_and(|p| {
                p.player == 0
                    && (crate::paper_knife::web_sequence_offer(&staged, p).is_some()
                        || crate::paper_knife::fishing_sibling_default(p).as_ref() == Some(answer))
            }) {
                return Err("Paper Knife save crosses an unrelated decision".into());
            }
            staged.resolve_pending_and_resume(answer.clone())?;
        }
        let pending = staged
            .pending()
            .filter(|p| p.player == 0 && crate::paper_knife::web_offer(p).is_some())
            .ok_or("Paper Knife save has no live draw sequence")?;
        if serde_json::to_value(pending).map_err(|error| error.to_string())? != value["decision"]
            || value["staged_integrity"].as_str() != Some(staged.integrity_hash().as_str())
        {
            return Err("Paper Knife saved decision differs from replay".into());
        }
        self.pending = Some(PendingHarvest::PostWorkSequence {
            game: Box::new(staged),
            action,
            answers,
            offer_id: None,
        });
        Ok(())
    }

    /// Points where a save cannot faithfully represent the session.
    ///
    /// A pending harvest holds a preview that is not part of `Game`, and an
    /// in-progress draft holds a separate state machine. Saving there would
    /// silently drop a decision, so the export is refused instead.
    fn save_blocker(&self) -> Option<&'static str> {
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| crate::paper_knife::web_offer(p).is_some()))
        {
            return None;
        }
        if matches!(self.pending, Some(PendingHarvest::A073Sow { .. })) {
            return Some("農業用肥料の選択と収穫を確定してから保存してください。");
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| c016_fences(p, 0)))
        {
            return Some("畑の柵の選択と収穫を確定するか、手を取り消してから保存してください。");
        }
        if matches!(
            self.pending,
            Some(
                PendingHarvest::PostWorkSequence { .. }
                    | PendingHarvest::Feeding(HarvestWork::PostWorkSequence { .. })
                    | PendingHarvest::Breeding(HarvestWork::PostWorkSequence { .. }, _)
                    | PendingHarvest::WaresSalesmanHarvest { .. }
                    | PendingHarvest::Feeding(HarvestWork::WaresSalesman { .. })
                    | PendingHarvest::Breeding(HarvestWork::WaresSalesman { .. }, _)
            )
        ) {
            return Some(
                "牛飼いの女とてき屋の選択を確定するか、手を取り消してから保存してください。",
            );
        }

        match self.pending.as_ref().and_then(PendingHarvest::plow_source) {
            Some(OwnerPlowSource::MolePlow) => {
                return Some("もぐら鋤の選択と必要な収穫を確定してから保存してください。");
            }
            Some(OwnerPlowSource::MoldboardPlow) => {
                return Some("突き鋤の選択と必要な収穫を確定してから保存してください。");
            }
            Some(OwnerPlowSource::ReclamationPlow) => {
                return Some("開墾鋤の選択と必要な収穫を確定してから保存してください。");
            }
            _ => {}
        }
        if matches!(self.pending, Some(PendingHarvest::PaidPlow(_)))
            || self.cancel_plow_id().is_some()
        {
            return Some("種子図鑑の選択と必要な収穫を確定してから保存してください。");
        }
        if matches!(self.pending, Some(PendingHarvest::CubeCutter(_))) {
            return Some("サイコロ彫りの選択と給餌・繁殖を確定してから保存してください。");
        }
        if matches!(self.pending, Some(PendingHarvest::Furrows { .. }))
            || self.game.pending().is_some_and(|pending| {
                crate::on_play_real_actions::is_furrows_pending(&self.game, pending, 0)
            })
        {
            return Some("あぜの溝の種まきまたは辞退を確定してから保存してください。");
        }
        if matches!(self.pending, Some(PendingHarvest::PlowFields { .. })) {
            return Some("追加の耕作を確定してから保存してください。");
        }
        if self
            .pending
            .as_ref()
            .and_then(PendingHarvest::construction_id)
            .is_some()
        {
            if self.pending.as_ref().is_some_and(PendingHarvest::fireplace) {
                return Some("窪地のみはりのかまどと必要な収穫を確定してから保存してください。");
            }
            if self
                .pending
                .as_ref()
                .is_some_and(PendingHarvest::site_manager)
            {
                return Some("現場監督の建設と必要な収穫を確定してから保存してください。");
            }
            if self.pending.as_ref().is_some_and(PendingHarvest::rooms) {
                return Some("増築の選択と必要な収穫を確定してから保存してください。");
            }
            return Some("住居計画の選択と必要な収穫を確定してから保存してください。");
        }
        if self.pending.is_some() {
            return Some(
                "収穫の給餌・繁殖を選択している間は保存できません。選択を完了してから保存してください。",
            );
        }
        // A draft that has not seeded a game yet is not a game save at all.
        // A draft-derived game whose draft completed is saved together with
        // the draft observation history, so only an unfinished draft blocks.
        if let Some(draft) = &self.draft {
            if !draft.game_started {
                return Some("ドラフトが完了してゲームが始まるまで保存できません。ドラフトを完了してから保存してください。");
            }
        }
        None
    }

    /// Whether the human is the player to move and the match is live. The
    /// human's clock runs exactly while this holds (pending choices included).
    fn human_owns_clock_turn(&self) -> bool {
        !self.drafting() && !self.game.public.finished && self.game.public.active_player == 0
    }

    /// Settles the human's match clock at `now`: starts the clock when the
    /// human's turn begins and commits it as soon as that turn ends.
    fn settle_match_clock_at(&mut self, now: u64) -> Result<(), String> {
        if matches!(self.clock.mode, crate::game_clock::ClockMode::Unlimited) {
            // Unlimited matches have no clock to run, so they stay exactly as before.
            return Ok(());
        }
        if self.clock.paused {
            // A restored save is paused until the server resumes it, so no
            // downtime between save and restore is charged to the player.
            self.clock.resume(now)?;
        }
        // A player whose clock expired under the Forfeit policy stays expired:
        // never restart a turn for them (otherwise the timeout would be
        // re-committed, and `timeouts` would grow on every request).
        if self.clock.players.first().is_some_and(|p| p.expired) {
            return Ok(());
        }
        match (self.clock.active_player, self.human_owns_clock_turn()) {
            (Some(0), false) => {
                self.clock.commit_turn(0, now)?;
            }
            (None, true) if !self.waiting_after_a_charged_timeout() => {
                self.clock.start_turn(0, now)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Settles the clock at the current server time (used per request).
    pub fn settle_match_clock(&mut self) -> Result<(), String> {
        self.settle_match_clock_at(now_millis())
    }

    /// Applies the #217 timeout rule to the human's open turn.
    ///
    /// When the bank runs out, the expiry instant is charged (so the timeout is
    /// recorded), and with the default policy a provisional legal move is
    /// played for the human. A pending card or harvest choice cannot be played
    /// on the player's behalf, so it stays overdue until the player answers.
    fn expired_work_charge_id(&self) -> String {
        let log = &self.game.log;
        // A committed work event never reuses its log position, even when
        // returning a worker (e.g. E003) leaves the placement count unchanged.
        // Staging a local feeding/breeding editor does not commit that work.
        let work = log
            .events
            .iter()
            .rposition(|event| event.kind == "work")
            .map_or(0, |index| index + 1);
        format!("web-timeout-work:{}:{work}", log.initial_state_hash)
    }

    fn waiting_after_a_charged_timeout(&self) -> bool {
        self.clock.events.last().is_some_and(|event| {
            let Some(id) = event.client_turn_id.as_deref() else {
                return false;
            };
            event.player == 0
                && event.timed_out
                && id.starts_with("web-timeout-work:")
                && (self.decision_pending() || id == self.expired_work_charge_id())
        })
    }

    fn commit_expired_work_clock(&mut self, charged_at: u64) -> Result<(), String> {
        // Persist the existing event ID in timed saves: if a worker is staged
        // behind feeding, breeding, or a card choice, the same work must not
        // restart its clock while the authoritative placement is unchanged.
        let id = self.expired_work_charge_id();
        self.clock
            .commit_turn_with_client_id(0, charged_at, Some(&id))?;
        Ok(())
    }

    fn expired_work_charge_at(&self, now: u64) -> Option<u64> {
        if self.clock.active_player != Some(0)
            || self.clock.paused
            || matches!(self.clock.mode, crate::game_clock::ClockMode::Unlimited)
            || self.clock.players[0].expired
        {
            return None;
        }
        let started = self.clock.turn_started_ms?;
        let bank = self.clock.players[0].remaining_ms;
        let expiry = started.saturating_add(bank.saturating_sub(self.clock.accumulated_turn_ms));
        if now <= expiry || self.decision_pending() || !self.human_owns_clock_turn() {
            return None;
        }
        // One millisecond past the bank, so the overrun is recorded.
        Some(
            expiry
                .saturating_add(1)
                .min(now)
                .max(self.clock.last_timestamp_ms),
        )
    }

    fn enforce_match_clock_at(&mut self, now: u64) -> Result<(), String> {
        let Some(charged_at) = self.expired_work_charge_at(now) else {
            return Ok(());
        };
        self.commit_expired_turn(charged_at, Self::auto_play_timed_out_turn)
    }

    fn commit_expired_turn(
        &mut self,
        charged_at: u64,
        auto_play: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut next = self.clone();
        next.commit_expired_work_clock(charged_at)?;
        if next.clock.timeout_policy == crate::game_clock::TimeoutPolicy::ProvisionalAutoLegalMove {
            auto_play(&mut next)?;
        }
        // The timeout, auto move, pending choice and following CPU moves are
        // one transaction. A failure leaves the original clock untouched.
        next.advance_cpu()?;
        *self = next;
        Ok(())
    }

    /// Plays one provisional legal move for the human (same policy as the CPU).
    fn auto_play_timed_out_turn(&mut self) -> Result<(), String> {
        let details: &dyn DetailPolicy = if self.game.card_set.enabled() {
            &CardChoiceDetails
        } else {
            &SimpleDetails
        };
        let evaluation = DetailAwareEvaluationPolicy {
            weights: WeightedEvaluationPolicy {
                prior_weight: 0.5,
                state_weight: 2.0,
            },
            details,
        };
        let space: &dyn SpacePolicy = &evaluation;
        let clock = DecisionBudgetSpec::new(WEB_CPU_DECISION_LIMIT).resolve();
        self.take_cpu_turn(space, details, clock).map(|_| ())
    }

    /// Applies any expired human turn at the current server time.
    pub fn enforce_match_clock(&mut self) -> Result<(), String> {
        self.enforce_match_clock_at(now_millis())
    }

    fn timed_work_revision(&self) -> Option<String> {
        if matches!(self.clock.mode, crate::game_clock::ClockMode::Unlimited) {
            return None;
        }
        Some(format!(
            "{}:{}:{}",
            self.clock_match_id,
            self.game.log.events.len(),
            self.clock.players.first()?.timeouts,
        ))
    }

    fn work_revision_matches(&self, input: &Value) -> bool {
        let supplied = input.get("work_revision");
        match self.timed_work_revision() {
            Some(current) => supplied.and_then(Value::as_str) == Some(current.as_str()),
            None => supplied.is_none(),
        }
    }

    fn play_with_match_clock_at(&mut self, input: &Value, now: u64) -> Result<(), String> {
        self.play_with_match_clock_using(input, now, Self::auto_play_timed_out_turn)
    }

    fn play_with_match_clock_using(
        &mut self,
        input: &Value,
        now: u64,
        auto_play: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.work_revision_matches(input) {
            return Err(STALE_TIMED_WORK.into());
        }
        let Some(charged_at) = self.expired_work_charge_at(now) else {
            return self.play(input);
        };
        if self.clock.timeout_policy == crate::game_clock::TimeoutPolicy::RecordOnly {
            return self.commit_manual_expired_work(input, charged_at);
        }
        match self.commit_expired_turn(charged_at, auto_play) {
            Ok(()) => Err(TIMED_OUT_WORK.into()),
            Err(error)
                if self.clock.timeout_policy
                    == crate::game_clock::TimeoutPolicy::ProvisionalAutoLegalMove =>
            {
                // The automatic transaction left the original turn intact. Let
                // this exact revision recover with a legal manual move, while
                // still recording the timeout once. Invalid moves leave both
                // the clock and the game unchanged.
                eprintln!("match clock provisional move failed: {error}");
                self.commit_manual_expired_work(input, charged_at)
            }
            Err(error) => Err(error),
        }
    }

    fn commit_manual_expired_work(&mut self, input: &Value, charged_at: u64) -> Result<(), String> {
        let mut next = self.clone();
        next.commit_expired_work_clock(charged_at)?;
        next.play(input)?;
        *self = next;
        Ok(())
    }

    fn clock_view(&self) -> Value {
        let now = now_millis();
        let players: Vec<Value> = (0..self.clock.players.len())
            .map(|i| {
                let remaining = self.clock.remaining_ms_at(i, now).ok().flatten();
                json!({
                    "remaining_ms": remaining,
                    "total_spent_ms": self.clock.players[i].total_spent_ms,
                    "timeouts": self.clock.players[i].timeouts,
                    "expired": self.clock.players[i].expired,
                })
            })
            .collect();
        json!({
            "mode": self.clock.mode,
            "timeout_policy": self.clock.timeout_policy,
            "active_player": self.clock.active_player,
            "paused": self.clock.paused,
            "work_revision": self.timed_work_revision(),
            "players": players,
        })
    }

    /// A self-contained save of the match, written by the browser.
    ///
    /// The payload embeds the engine's own save (`Game::save_json` shape) so a
    /// restored game is validated by the same code path as any other save: the
    /// event chain, the initial state, the rule/engine versions and the config
    /// must all agree. Hidden information is included on purpose — this is the
    /// player's own local file — so it must never be served by `/api/state`.
    pub fn export_save(&self) -> Result<Value, String> {
        if let Some(reason) = self.save_blocker() {
            return Err(reason.into());
        }
        // Stamp the live state through the engine's canonical save path,
        // rather than copying a possibly stale stamp from the imported log.
        let game: Value =
            serde_json::from_str(&self.game.save_json()?).map_err(|error| error.to_string())?;
        let mut session = serde_json::Map::new();
        session.insert("mcts".into(), json!(self.mcts));
        session.insert("budget".into(), json!(self.budget));
        let mut save = json!({
            "format": SAVE_FORMAT,
            "schema_version": SAVE_SCHEMA_VERSION,
            "session": Value::Object(session),
            "game": game,
        });
        if let Some(sidecar) = self.paper_knife_sidecar()? {
            save["paper_knife"] = sidecar;
        }
        // An unlimited match has no time to preserve, so its save keeps the
        // shape it always had. A timed clock sits beside `session` and is saved
        // paused, with the live turn banked up to now: the file holds no running
        // wall-clock segment, and the restore resumes the clock afterwards.
        if !matches!(self.clock.mode, crate::game_clock::ClockMode::Unlimited) {
            let mut clock = self.clock.clone();
            clock.pause(now_millis().max(clock.last_timestamp_ms))?;
            save["clock"] =
                serde_json::to_value(&clock).map_err(|e| format!("clock serialize failed: {e}"))?;
        }
        // A draft-derived game carries its draft observation history so a
        // restored session can render the draft view. `save_blocker` already
        // refused to reach here while the draft was unfinished, so a draft
        // still present means its game has started. The payload contains the
        // authoritative (hidden) draft state — like the rest of this file it
        // is the owner's private save, never a per-viewer projection.
        if let Some(draft) = &self.draft {
            let mut sidecar = serde_json::Map::new();
            sidecar.insert(
                "setup".into(),
                serde_json::to_value(&draft.setup).map_err(|e| e.to_string())?,
            );
            sidecar.insert(
                "state".into(),
                serde_json::to_value(&draft.state).map_err(|e| e.to_string())?,
            );
            sidecar.insert("pool_kind".into(), Value::from(draft.pool_kind.clone()));
            sidecar.insert(
                "draft_ai".into(),
                serde_json::to_value(draft.draft_ai).map_err(|e| e.to_string())?,
            );
            sidecar.insert(
                "card_set".into(),
                serde_json::to_value(&draft.card_set).map_err(|e| e.to_string())?,
            );
            save["draft"] = Value::Object(sidecar);
        }
        Ok(save)
    }

    /// File name offered to the browser.
    pub fn save_name(&self) -> String {
        format!(
            "agricola-{}p-seed{}-round{}.json",
            self.game.public.players.len(),
            self.game.config.seed,
            self.game.public.round
        )
    }

    /// Restore a save produced by [`Self::export_save`].
    ///
    /// Accepts either `{"save": <save>}` or the save object itself. The second
    /// form is what the browser sends: the file is posted verbatim, because a
    /// JavaScript `JSON.parse`/`JSON.stringify` round trip would silently round
    /// the 64-bit seeds to the nearest double. A save that carries a `draft`
    /// sidecar also restores the draft observation history; the sidecar is
    /// cross-checked against the replayed engine state before anything is applied.
    ///
    /// Transactional: the whole payload is validated into a copy first, so a
    /// corrupted or tampered file leaves the running match untouched.
    pub fn import_save(&mut self, input: &Value) -> Result<(), String> {
        let save = match input.get("save") {
            Some(save) => save,
            None if input.get("format").is_some() => input,
            None => return Err("save payload is required".into()),
        };
        let mut next = self.clone();
        next.restore_save(save)?;
        // The clock must match whose turn it is at the moment of restore, also
        // for a save without a clock (a fresh clock is idle until settled).
        next.settle_match_clock()?;
        *self = next;
        Ok(())
    }

    fn restore_save(&mut self, save: &Value) -> Result<(), String> {
        if save.get("format").and_then(Value::as_str) != Some(SAVE_FORMAT) {
            return Err("アグリコラの保存ファイルではありません".into());
        }
        let version = save
            .get("schema_version")
            .and_then(Value::as_u64)
            .ok_or("保存ファイルの schema_version がありません")?;
        if version != u64::from(SAVE_SCHEMA_VERSION) {
            return Err(format!(
                "保存ファイルの形式 {version} は未対応です（対応: {SAVE_SCHEMA_VERSION}）"
            ));
        }
        let game = save
            .get("game")
            .ok_or("保存ファイルにゲーム状態がありません")?;
        let text = serde_json::to_string(game).map_err(|error| error.to_string())?;
        // Reuses the engine's own validator: version/config/card-set metadata,
        // the initial state snapshot and every event hash are re-checked.
        let game =
            Game::load_json(&text).map_err(|error| format!("保存データが不正です: {error}"))?;
        let session = save.get("session").cloned().unwrap_or(Value::Null);
        let mcts = session
            .get("mcts")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let budget = session.get("budget").and_then(Value::as_u64).unwrap_or(8);
        if !(1..=256).contains(&budget) {
            return Err("保存ファイルのシミュレーション回数が不正です".into());
        }
        self.game = game;
        self.clock_match_id = next_clock_match_id();
        self.mcts = mcts;
        self.budget = budget as usize;
        // Restore the saved clock when present. A legacy save without a
        // clock gets a fresh unlimited clock pinned to the epoch so that
        // re-saving a reloaded game is byte-identical to the original save.
        // The saved timestamps are only moved forward when they lie ahead of
        // this server's clock (a save from a process whose time ran ahead);
        // otherwise the snapshot is kept byte-for-byte.
        // A present-but-invalid clock is a hard error: silently falling back
        // to an unlimited clock would drop the saved time control without a
        // trace, and an unchecked player count would let `enforce_match_clock_at`
        // index out of bounds and take down the server.
        let restored = match save.get("clock") {
            Some(clock_json) => {
                let text = serde_json::to_string(clock_json)
                    .map_err(|e| format!("clock serialize failed: {e}"))?;
                let clock = crate::game_clock::GameClock::from_json(&text)
                    .map_err(|e| format!("保存ファイルの時計情報が不正です: {e}"))?;
                if clock.players.len() != self.game.public.players.len() {
                    return Err(format!(
                        "保存ファイルの時計のプレイヤー数（{}）が対局人数（{}）と一致しません",
                        clock.players.len(),
                        self.game.public.players.len()
                    ));
                }
                Some(clock)
            }
            None => None,
        };
        self.clock = match restored {
            Some(mut clock) => {
                let now = now_millis();
                if clock.last_timestamp_ms > now {
                    clock.rebase_after_restore(now);
                }
                clock
            }
            None => crate::game_clock::GameClock::from_preset(
                self.game.public.players.len(),
                crate::game_clock::ClockPreset::Unlimited,
                crate::game_clock::TimeoutPolicy::default(),
                0,
            )
            .expect("default clock is valid"),
        };
        // Restore the draft sidecar when present. The engine state is already
        // verified at this point, so the draft must agree with it: the same
        // player count, start player, and drafted hands.
        self.draft = match save.get("draft") {
            Some(value) => Some(restore_draft_section(value, &self.game)?),
            None => None,
        };
        self.pending = None;
        if let Some(sidecar) = save.get("paper_knife") {
            self.restore_paper_knife_sidecar(sidecar)?;
        } else {
            self.sync_night_school_harvest()?;
        }
        self.bind_stage_id();
        Ok(())
    }
    pub fn reset(&mut self, input: &Value) -> Result<(), String> {
        let players = input.get("players").and_then(Value::as_u64).unwrap_or(2);
        if !(2..=4).contains(&players) {
            return Err("players must be 2, 3 or 4".into());
        }
        let budget = input.get("budget").and_then(Value::as_u64).unwrap_or(8);
        if !(1..=256).contains(&budget) {
            return Err("MCTS simulations must be 1..=256".into());
        }
        let config = Config {
            players: players as usize,
            seed: input.get("seed").and_then(Value::as_u64).unwrap_or(42),
            additional_action_space_enabled: input
                .get("extra")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };
        let card_set: CardSet = match input.get("preset").and_then(Value::as_str) {
            // The implemented pool is intentionally experimental: it is the
            // registry-derived set used by the Web selector and may contain
            // cards outside the fixed two-player verified preset.
            Some("implemented") => crate::cards::card_set_for_game(config.players, true),
            // Keep the public "verified" name aligned with the verified
            // two-player starter pool. `verified_basic` is an explicit alias
            // for callers that prefer the implementation name.
            Some("verified" | "verified_basic") => {
                crate::cards::verified_basic_card_set(config.players)?
            }
            Some(_) => return Err("unknown card preset".into()),
            None => match input.get("card_set") {
                Some(value) => serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
                None => CardSet::default(),
            },
        };
        let clock = fresh_match_clock(input, config.players)?;
        let mut next = Self {
            game: Game::with_cards(config, card_set)?,
            mcts: input.get("ai").and_then(Value::as_str) == Some("mcts"),
            budget: budget as usize,
            pending: None,
            // A fresh game resets the draft setup; the draft is a distinct
            // pre-game phase and must not leak into a new match.
            draft: None,
            clock,
            clock_match_id: next_clock_match_id(),
        };
        next.advance_cpu()?;
        *self = next;
        Ok(())
    }
    /// Apply only the human part of a turn to a working copy. The same
    /// checks and engine path serve both confirmation and the read-only probe.
    fn stage_human_work(&mut self, input: &Value) -> Result<(), String> {
        if !self.human_turn() {
            return Err("not the human player's turn".into());
        }
        let space: Space =
            serde_json::from_value(input.get("space").cloned().ok_or("space is required")?)
                .map_err(|e| e.to_string())?;
        // Human input is always explicit. SimpleDetails remains CPU-only.
        let detail: Detail = serde_json::from_value(
            input
                .get("detail")
                .cloned()
                .ok_or("manual detail is required")?,
        )
        .map_err(|e| format!("invalid detail: {e}"))?;
        // Human and CPU share the engine's transactional validator. The
        // candidate-narrowed `legal_spaces` listing never defines legality.
        let action = Action { space, detail };
        let (probe, projection) = self.game.probe_action(&action)?;
        if projection
            .pending()
            .and_then(|p| shelter_offer(&projection, p, 0))
            .is_some()
        {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("雨除けの選択を再現できません。".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if projection.pending().is_some_and(|pending| {
            pending.player == 0
                && crate::paper_knife::web_sequence_offer(&projection, pending).is_some()
        }) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("ペーパーナイフの抽選を再現できません。".into());
                };
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|p| c016_fences(p, 0)) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("畑の柵の選択を再現できません。".into());
                };
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|p| a073_sow(p, 0)) {
            if self.game.will_harvest_after_work() {
                self.pending = Some(PendingHarvest::A073Sow { action, id: None });
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if let Some(stage) = MushroomSequence::stage(&self.game, &action, &probe)? {
            self.pending = Some(PendingHarvest::MushroomSequence(stage));
            return Ok(());
        }
        if (animal_purchase_work_space(space) || space == Space::Farmland)
            && post_work_sequence_offer(&projection, 0).is_some_and(|value| {
                matches!(
                    value["type"].as_str(),
                    Some(
                        "b166_trigger_order"
                            | "a168_animal_purchase"
                            | "a168_b063_exchange"
                            | "a168_d092_growth"
                            | "farmland_trigger_order"
                    )
                )
            })
        {
            // The probe omits events for previews; rebuild the staged
            // action on a full clone so a committed chain preserves replay.
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("カードの選択を再現できません。".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if let Transition::Paused(pending) = probe {
            if pending.player == 0
                && (pending.is_stock_protector_offer()
                    || (matches!(&pending.kind, PendingKind::ChooseTriggerOrder { .. })
                        && self.game.stock_protector_offer(0, space, false).is_some()))
            {
                let mut staged = self.game.clone();
                let Transition::Paused(committed) = staged.apply_with_decisions(action)? else {
                    return Err("家畜警護の追加配置を確認できません。".into());
                };
                if !committed.is_stock_protector_offer()
                    && stock_protector_order(&staged, &committed).is_none()
                {
                    return Err("家畜警護の追加配置を確認できません。".into());
                }
                self.game = staged;
                return Ok(());
            }
            if plow_sites(&pending).is_some() && pending.player == 0 {
                self.pending =
                    PaidPlowOffer::from_pending(&pending, Some(HarvestWork::Ordinary(action)))
                        .map(PendingHarvest::PaidPlow);
                return Ok(());
            }
            let player = &projection.public.players[0];
            let offer = if let Some((cost, options)) = pending.b166_purchase() {
                (pending.player == 0).then_some(ConstructionOffer::CattlePurchase { cost, options })
            } else if let PendingKind::SiteManagerPurchase { options } = &pending.kind {
                (pending.player == 0).then(|| ConstructionOffer::SiteManager(options.clone()))
            } else if let PendingKind::ImprovementAction {
                source_card,
                available_improvements,
                available_minors,
                must_spend_stone: true,
                ..
            } = &pending.kind
            {
                (pending.player == 0 && source_card == "A023").then(|| {
                    ConstructionOffer::StoneCompany {
                        majors: available_improvements.clone(),
                        minors: available_minors.clone(),
                    }
                })
            } else if let Some(options) =
                crate::on_play_real_actions::hollow_warden_work_options(&projection, 0)
            {
                Some(ConstructionOffer::Fireplace(options.to_vec()))
            } else if crate::on_play_real_actions::is_dwelling_plan_pending(&self.game, &pending, 0)
            {
                Some(ConstructionOffer::Renovation(
                    crate::engine::renovation_quote(player, &projection.card_set),
                ))
            } else if let PendingKind::BuildRooms {
                source_card,
                trigger_space: Space::TravelingPlayers,
                valid_sites,
                default_sites,
                reed_discount_per_room,
                ..
            } = &pending.kind
            {
                if source_card == "A149" && pending.player == 0 {
                    let price = crate::engine::room_quote(
                        player,
                        *reed_discount_per_room,
                        &projection.card_set,
                    );
                    let own_c098 = self.has_cube_cutter_rule()
                        && self.game.will_harvest_after_work()
                        && player.played_cards.iter().any(|id| id == "C098");
                    let own_a014 = player.played_cards.iter().any(|id| id == "A014");
                    (price.is_some() || own_c098 || own_a014).then(|| ConstructionOffer::Rooms {
                        valid_sites: valid_sites.clone(),
                        default_sites: default_sites.clone(),
                        discount: *reed_discount_per_room,
                        price,
                        supply: player.supply.clone(),
                    })
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(offer) = offer {
                self.pending = Some(PendingHarvest::Construction {
                    action,
                    decision_id: pending.id,
                    offer_id: None,
                    offer: Box::new(offer),
                });
                return Ok(());
            }
            if let PendingKind::FurrowsSow { ref options } = pending.kind {
                if pending.player == 0 {
                    if self.game.will_harvest_after_work() || self.owns_almanac() {
                        self.pending = Some(PendingHarvest::Furrows {
                            action,
                            decision_id: pending.id,
                            options: options.clone(),
                        });
                    } else {
                        self.game.apply_with_decisions(action)?;
                    }
                    return Ok(());
                }
            }
            if let PendingKind::PlowFields {
                valid_sites,
                amount,
                source_card,
                cost,
                ..
            } = &pending.kind
            {
                if pending.player == 0 && !valid_sites.is_empty() && source_card == "B090" {
                    let mut staged = self.game.clone();
                    let Transition::Paused(committed) = staged.apply_with_decisions(action)? else {
                        return Err("B090 PlowFields pause missing after staging action.".into());
                    };
                    self.game = staged;
                    self.pending = Some(PendingHarvest::PlowFields {
                        decision_id: committed.id,
                        valid_sites: valid_sites.clone(),
                        amount: *amount,
                        source_card: source_card.clone(),
                        cost: *cost,
                    });
                    return Ok(());
                }
            }
        }
        if !self.game.will_harvest_after_work()
            && action.space == Space::TravelingPlayers
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|card_id| card_id == "A149")
        {
            // Keep the existing interactive follow-up; all other work uses
            // the normal engine or the already-existing staged harvest.
            self.game.apply_with_decisions(action)?;
            Ok(())
        } else {
            self.queue_or_apply(action)
        }
    }

    pub fn play(&mut self, input: &Value) -> Result<(), String> {
        let mut next = self.clone();
        next.stage_human_work(input)?;
        // Declining to finish this whole turn leaves the engine ID unchanged.
        // An earlier D003 answer is no longer valid on the next presentation.
        if let Some(PendingHarvest::Furrows { decision_id, .. }) = &mut next.pending {
            if self.owns_almanac() {
                *decision_id = Self::next_stage_id();
            }
        }
        if let Some(PendingHarvest::Construction { offer_id, .. }) = &mut next.pending {
            // Cancellation leaves the engine's ID unchanged. Give a new
            // Web offer its own ID; read-only previews never allocate one.
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT_CONSTRUCTION_OFFER: AtomicU64 = AtomicU64::new(1);
            *offer_id = Some(NEXT_CONSTRUCTION_OFFER.fetch_add(1, Ordering::Relaxed));
        }
        if matches!(
            next.pending,
            Some(
                PendingHarvest::PostWorkSequence { .. }
                    | PendingHarvest::MushroomSequence(_)
                    | PendingHarvest::A073Sow { .. }
            )
        ) {
            next.bind_stage_id();
        }
        // No CPU move occurs if work is waiting for a card/harvest choice.
        next.advance_cpu()?;
        *self = next;
        Ok(())
    }

    fn stage_human_free(&mut self, input: &Value) -> Result<(), String> {
        if self.game.public.finished || self.drafting() || self.decision_pending() {
            return Err("free action unavailable at this point in the game".into());
        }
        let action: FreeAction = serde_json::from_value(
            input
                .get("action")
                .cloned()
                .ok_or("free action is required")?,
        )
        .map_err(|e| e.to_string())?;
        self.game.apply_free(0, action)
    }

    pub fn free(&mut self, input: &Value) -> Result<(), String> {
        let mut next = self.clone();
        next.stage_human_free(input)?;
        *self = next;
        Ok(())
    }

    fn preview_action(&self, input: &Value) -> Result<Value, String> {
        self.preview_action_at(input, now_millis())
    }

    fn preview_action_at(&self, input: &Value, now: u64) -> Result<Value, String> {
        // No candidate sets, projected supplies, errors from the engine, or
        // resulting game state cross this boundary. The probe is discarded
        // even on success; it never runs a following CPU turn.
        let timed_out_to_autoplay = self.clock.timeout_policy
            == crate::game_clock::TimeoutPolicy::ProvisionalAutoLegalMove
            && self.expired_work_charge_at(now).is_some();
        let mut probe = self.clone();
        let legal = match input.get("kind").and_then(Value::as_str) {
            Some("work") => {
                self.work_revision_matches(input)
                    && !timed_out_to_autoplay
                    && probe.stage_human_work(input).is_ok()
            }
            Some("free") => !timed_out_to_autoplay && probe.stage_human_free(input).is_ok(),
            _ => return Err("invalid preview request".into()),
        };
        Ok(json!({ "legal": legal }))
    }

    /// `describe` step of the action-details contract (Issue #2651): staged
    /// hints for one space, taken from the exact `view()` payload the UI
    /// already renders, so a describe response can never disagree with the
    /// on-screen hints. Read-only: it runs no clock expiry and commits
    /// nothing. An omitted hint never makes a detail illegal; the engine
    /// validator at preview/commit time remains the authority.
    fn describe_action_details(&self, input: &Value) -> Result<Value, String> {
        let space: Space =
            serde_json::from_value(input.get("space").cloned().ok_or("space is required")?)
                .map_err(|e| e.to_string())?;
        let view = self.view();
        let key = serde_json::to_value(space)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .ok_or("invalid space")?;
        let hints = view
            .get("detail_hints")
            .and_then(|all| all.get(key.as_str()))
            .cloned()
            .unwrap_or(Value::Null);
        let contains_space = |field: &str| {
            view.get(field)
                .and_then(Value::as_array)
                .is_some_and(|spaces| spaces.contains(&json!(space)))
        };
        Ok(json!({
            "player": 0,
            "space": space,
            "category": crate::legal_action_api::classify_work_space(space),
            "stage": "query_parameters",
            "allow_non_simple_details": true,
            "structurally_available": contains_space("available"),
            "in_ai_candidates": contains_space("legal"),
            "hints": hints,
            "fence_hints": if space == Space::Fencing {
                view.get("fence_hints").cloned().unwrap_or(Value::Null)
            } else {
                Value::Null
            },
            "free_action_hints": view.get("free_action_hints").cloned().unwrap_or(Value::Null),
            "feeding_hints": view.get("feeding_hints").cloned().unwrap_or(Value::Null),
            "breeding_hints": view.get("breeding_hints").cloned().unwrap_or(Value::Null),
            "work_revision": self.timed_work_revision(),
            "observation_version": self.timed_work_revision(),
        }))
    }

    /// `commit` step of the action-details contract (Issue #2651). Dispatches
    /// to the identical handlers behind `/api/play` and `/api/free`, so the
    /// commit path re-validates through the engine (and, for timed work, the
    /// `work_revision` stale guard) exactly like the existing endpoints. A
    /// rejected commit leaves the session untouched because both handlers
    /// stage on a clone. The loopback UI has no `request_id` store; timed
    /// matches surface a stale revision as the existing 409 response, and
    /// an unlimited-clock resend simply re-validates and fails unchanged.
    fn commit_action_details(&mut self, input: &Value, now: u64) -> Result<(), String> {
        match input.get("kind").and_then(Value::as_str) {
            Some("work") => self.play_with_match_clock_at(input, now),
            Some("free") => self.free(input),
            _ => Err("invalid action_detail commit request".into()),
        }
    }

    /// A human approves food/workshop choices first, then sees the exact
    /// post-feeding state before choosing animal births. CPU uses its default.
    pub fn harvest(&mut self, input: &Value) -> Result<(), String> {
        let mut next = self.clone();
        let pending = next.pending.take().ok_or("harvest is not pending")?;
        let cube_cutter = input.get("cube_cutter");
        let matching_kind = if matches!(&pending, PendingHarvest::CubeCutter(_)) {
            cube_cutter.and_then(Value::as_bool) == Some(true)
        } else {
            cube_cutter.is_none()
        };
        if !matching_kind {
            return Err("現在の収穫の選択ではありません。画面を再表示してください。".into());
        }
        match pending {
            PendingHarvest::CubeCutter(mut stage) => {
                stage.check_id(input)?;
                match stage.phase() {
                    Some("feeding") => {
                        if input.get("breeding").is_some() {
                            return Err("先に給餌を確定してください。".into());
                        }
                        let plan: FeedingPlan = serde_json::from_value(
                            input.get("feeding").cloned().ok_or("feeding is required")?,
                        )
                        .map_err(|e| e.to_string())?;
                        let mut plans = vec![FeedingPlan::default(); next.game.config.players];
                        plans[0] = plan;
                        if let Some(crate::pending::Continuation::HarvestReplan(replan)) =
                            stage.staged.pending().map(|p| &p.continuation)
                        {
                            let frozen = replan.e112_leave_crop_fields(0);
                            if !plans[0].e112_leave_crop_fields.is_empty()
                                && plans[0].e112_leave_crop_fields.as_slice() != frozen
                            {
                                return Err("給餌の時点では畑に残す小麦を変更できません。".into());
                            }
                            plans[0].e112_leave_crop_fields = frozen.to_vec();
                        }
                        stage.staged.resolve_pending_and_resume(
                            PendingResolution::HarvestFeedingPlans { plans },
                        )?;
                        if stage.phase() != Some("breeding") {
                            return Err("サイコロ彫りの給餌後の盤面を確認できません。".into());
                        }
                        stage.id = None;
                        next.pending = Some(PendingHarvest::CubeCutter(stage));
                        next.bind_stage_id();
                    }
                    Some("breeding") => {
                        if input.get("feeding").is_some() {
                            return Err("給餌は確定済みです。繁殖を指定してください。".into());
                        }
                        let choice: BreedingPlan = serde_json::from_value(
                            input
                                .get("breeding")
                                .cloned()
                                .ok_or("breeding is required")?,
                        )
                        .map_err(|e| e.to_string())?;
                        let mut plans: Vec<_> = stage
                            .staged
                            .public
                            .players
                            .iter()
                            .map(BreedingPlan::simple)
                            .collect();
                        plans[0] = choice;
                        let transition = stage.staged.resolve_pending_and_resume(
                            PendingResolution::HarvestBreedingPlans { plans },
                        )?;
                        finish_web_followups(&mut stage.staged, transition)?;
                        next.game = *stage.staged;
                        finish_cpu_final_bonus(&mut next.game)?;
                        next.advance_cpu()?;
                    }
                    _ => return Err("先にサイコロ彫りの支払いか辞退を指定してください。".into()),
                }
            }
            PendingHarvest::PaidPlow(_) => {
                return Err("先に追加の耕作または辞退を確定してください。".into());
            }
            PendingHarvest::Furrows { .. } => {
                return Err("先にあぜの溝の選択を確定してください。".into())
            }
            PendingHarvest::Construction { .. }
            | PendingHarvest::PostWorkSequence { .. }
            | PendingHarvest::MushroomSequence(_)
            | PendingHarvest::WaresSalesmanHarvest { .. }
            | PendingHarvest::A073Sow { .. } => {
                return Err("先にカードの選択を確定してください。".into())
            }
            PendingHarvest::PlowFields { .. } => {
                return Err("先に追加の耕作を確定してください。".into())
            }
            PendingHarvest::Feeding(action) => {
                let plan: FeedingPlan = serde_json::from_value(
                    input.get("feeding").cloned().ok_or("feeding is required")?,
                )
                .map_err(|e| e.to_string())?;
                plan.validate()?;
                let mut plans = vec![FeedingPlan::default(); next.game.config.players];
                plans[0] = plan;
                action.preview(&next.game, Some(&plans))?;
                next.pending = Some(PendingHarvest::Breeding(action, plans));
            }
            PendingHarvest::Breeding(action, feeding) => {
                let choice: BreedingPlan = serde_json::from_value(
                    input
                        .get("breeding")
                        .cloned()
                        .ok_or("breeding is required")?,
                )
                .map_err(|e| e.to_string())?;
                let preview = action.preview(&next.game, Some(&feeding))?;
                choice.apply(&mut preview.players[0].clone())?;
                let breeding: Vec<BreedingPlan> = preview
                    .players
                    .iter()
                    .enumerate()
                    .map(|(i, player)| {
                        if i == 0 {
                            choice.clone()
                        } else {
                            BreedingPlan::simple(player)
                        }
                    })
                    .collect();
                let policy = ManualHarvest {
                    feeding: feeding.clone(),
                    breeding: breeding.clone(),
                };
                let transition = match action {
                    HarvestWork::NightSchool(_) => {
                        let transition =
                            next.game
                                .resolve_pending_and_resume(PendingResolution::Custom {
                                    payload: json!({ "feeding": feeding, "breeding": breeding }),
                                })?;
                        finish_web_followups(&mut next.game, transition)?;
                        next.game
                            .pending()
                            .map_or(Transition::Completed, |pending| {
                                Transition::Paused(Box::new(pending.clone()))
                            })
                    }
                    work @ (HarvestWork::PaidPlow { .. }
                    | HarvestWork::PostWorkSequence { .. }
                    | HarvestWork::WaresSalesman { .. }
                    | HarvestWork::Mushroom(_)
                    | HarvestWork::A073Sow { .. }
                    | HarvestWork::Construction { .. }) => {
                        let first = next.game.apply_with_plans(
                            work.action().clone(),
                            Some(feeding),
                            Some(breeding),
                            &policy,
                        )?;
                        let step = work.answer_cards(&mut next.game, first)?;
                        finish_web_followups(&mut next.game, step)?;
                        Transition::Completed
                    }
                    work @ HarvestWork::Furrows { .. } => {
                        let first = next.game.apply_with_plans(
                            work.action().clone(),
                            Some(feeding),
                            Some(breeding),
                            &policy,
                        )?;
                        work.answer_cards(&mut next.game, first)?
                    }
                    HarvestWork::Ordinary(action) => {
                        let a149_decision = action.space == Space::TravelingPlayers
                            && next.game.public.players[0]
                                .played_cards
                                .iter()
                                .any(|card_id| card_id == "A149");
                        let final_bonus = next.game.public.round == 14
                            && next.game.public.players.iter().any(|player| {
                                player.played_cards.iter().any(|id| {
                                    crate::harvest::final_bonus_exchange_rule(
                                        &next.game.card_set,
                                        id,
                                    )
                                    .is_some_and(|rule| {
                                        rule.max_play_round.is_none_or(|max_round| {
                                            crate::bonus_scoring_ops::was_card_played_by_round(
                                                player, id, max_round,
                                            )
                                        })
                                    })
                                })
                            });
                        if a149_decision || final_bonus {
                            let transition = next.game.apply_with_plans(
                                action,
                                Some(feeding),
                                Some(breeding),
                                &policy,
                            )?;
                            if final_bonus && !a149_decision {
                                finish_ordinary_harvest_before_final_bonus(
                                    &mut next.game,
                                    transition,
                                )?
                            } else {
                                transition
                            }
                        } else {
                            next.game.apply_web_round_boundary(action, &policy)?
                        }
                    }
                };
                finish_cpu_final_bonus(&mut next.game)?;
                next.pending = None;
                match transition {
                    Transition::Completed => next.advance_cpu()?,
                    Transition::Paused(_)
                        if next.game.pending().is_some_and(|p| {
                            crate::round_boundary::keep_live_web_round_boundary(p)
                                || crate::returning_home::is_ale_benches_offer(p)
                        }) =>
                    {
                        next.advance_cpu()?
                    }
                    Transition::Paused(_) if !next.game.has_pending() => next.advance_cpu()?,
                    Transition::Paused(_) => {}
                }
            }
        }
        *self = next;
        Ok(())
    }

    /// A C098 stage has already projected the fields. For ordinary work,
    /// recompute the pre-field board before accepting an E112 selection.
    fn cube_cutter_e112_fields(&self, stage: &CubeCutterHarvest) -> Result<Vec<usize>, String> {
        if !matches!(stage.work, HarvestWork::Ordinary(_))
            || !CubeCutterHarvest::is_offer(&stage.staged)
            || !self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E112")
            || self.game.card_set.definition("E112").is_none()
        {
            return Ok(Vec::new());
        }
        let mut projected = stage.work.final_work_projection(&self.game)?;
        projected.prepare_pre_harvest()?;
        Ok(crate::harvest::e112_standing_grain_fields(
            &projected.public.players[0],
        ))
    }

    fn resolve_cube_cutter(&mut self, input: &Value) -> Result<(), String> {
        if input.get("cube_cutter").and_then(Value::as_bool) != Some(true) {
            return Err("サイコロ彫りの選択を指定してください。".into());
        }
        let mut next = self.clone();
        let Some(PendingHarvest::CubeCutter(mut stage)) = next.pending.take() else {
            return Err("現在のサイコロ彫りの選択ではありません。".into());
        };
        stage.check_id(input)?;
        match (input.get("cancel"), input.get("confirmed")) {
            (Some(Value::Bool(true)), None) => {
                if matches!(stage.work, HarvestWork::NightSchool(_)) {
                    // The returning-home occupation was already committed. Reset
                    // only the harvest input, not the completed work or the card.
                    stage.staged = Box::new(next.game.clone());
                    stage.id = None;
                    next.pending = Some(PendingHarvest::CubeCutter(stage));
                } else if next.game.public.active_player != 0 {
                    stage.staged = next
                        .replay_final_work_to_card_offer(&stage.work)?
                        .filter(|game| CubeCutterHarvest::is_offer(game))
                        .ok_or("サイコロ彫りの選択を再現できません。")?;
                    stage.id = None;
                    next.pending = Some(PendingHarvest::CubeCutter(stage));
                }
            }
            (None, Some(Value::Bool(confirmed))) if CubeCutterHarvest::is_offer(&stage.staged) => {
                if let Some(raw) = input.get("e112_leave_crop_fields") {
                    let fields: Vec<usize> =
                        serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                    if !fields.is_empty() {
                        let candidates = next.cube_cutter_e112_fields(&stage)?;
                        if fields.iter().any(|field| !candidates.contains(field)) {
                            return Err("小麦を残せる畑を指定してください。".into());
                        }
                        let mut feeding = vec![FeedingPlan::default(); next.game.config.players];
                        feeding[0].e112_leave_crop_fields = fields;
                        stage.staged = next
                            .replay_final_work_to_card_offer_with_feeding(
                                &stage.work,
                                Some(feeding),
                            )?
                            .filter(|game| CubeCutterHarvest::is_offer(game))
                            .ok_or("この畑の指定ではサイコロ彫りの選択を再現できません。")?;
                    }
                }
                stage.staged.resolve_pending_and_resume(
                    PendingResolution::HarvestBonusAndRefreshPlans {
                        choice: if *confirmed {
                            HarvestDecisionChoice::Accept
                        } else {
                            HarvestDecisionChoice::Decline
                        },
                    },
                )?;
                if matches!(stage.work, HarvestWork::NightSchool(_)) {
                    for _ in 0..next.game.config.players {
                        if !stage.staged.decline_night_school_cpu_field_choices()? {
                            break;
                        }
                    }
                }
                if stage.phase() != Some("feeding") && !CubeCutterHarvest::is_offer(&stage.staged) {
                    return Err("畑の選択後の給餌前の盤面を確認できません。".into());
                }
                stage.id = None;
                next.pending = Some(PendingHarvest::CubeCutter(stage));
            }
            _ => return Err("現在のサイコロ彫りではその選択はできません。".into()),
        }
        next.bind_stage_id();
        *self = next;
        Ok(())
    }

    /// Resolve a supported card decision belonging to the human player.
    /// The engine remains the authority for legal choices and continuation.
    pub fn resolve_decision(&mut self, input: &Value) -> Result<(), String> {
        if let Some(value) = input.get("wares_salesman_option") {
            let staged = match &self.pending {
                Some(PendingHarvest::WaresSalesmanHarvest {
                    action,
                    prior_answers,
                    offer,
                    id,
                }) => Some((action, prior_answers, offer, *id)),
                _ => None,
            };
            let (pending, id) = if let Some((_, _, offer, id)) = staged {
                (offer, id)
            } else {
                let offer = self.game.pending().ok_or("no Wares Salesman choice")?;
                (offer, offer.id)
            };
            if pending.player != 0 || input["decision_id"].as_u64() != Some(id) {
                return Err("not the current Wares Salesman choice".into());
            }
            let options = pending
                .wares_salesman_options()
                .ok_or("no Wares Salesman choice")?;
            let chosen = value
                .as_u64()
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| options.get(index))
                .ok_or("invalid Wares Salesman resource")?
                .clone();
            let mut next = self.clone();
            let answer = PendingResolution::ChooseGain { chosen };
            if let Some((action, prior_answers, _, _)) = staged {
                next.queue_harvest(HarvestWork::WaresSalesman {
                    action: action.clone(),
                    prior_answers: prior_answers.clone(),
                    answer,
                })?;
                next.bind_stage_id();
            } else {
                next.game.resolve_pending_and_resume(answer)?;
                next.advance_cpu()?;
            }
            *self = next;
            return Ok(());
        }
        if let Some(PendingHarvest::A073Sow {
            action,
            id: Some(id),
        }) = &self.pending
        {
            let work = HarvestWork::A073Sow {
                action: action.clone(),
                answer: a073_answer(input, *id)?,
            };
            let mut next = self.clone();
            next.after_card_answer(work)?;
            *self = next;
            return Ok(());
        }
        if let Some(value) = input.get("e152_minor") {
            let entry = self
                .game
                .pending()
                .filter(|p| input["decision_id"].as_u64() == Some(p.id))
                .and_then(e152_entry)
                .ok_or("現在のバーゲンハンターの選択ではありません。")?;
            let detail = if value.is_null() {
                None
            } else {
                let index = value
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("小進歩を指定してください。")?;
                let (_, detail) = e152_options(&self.game, entry)
                    .into_iter()
                    .nth(index)
                    .ok_or("この小進歩は出せません。")?;
                Some(detail)
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(value) = input.get("d091_stable_entry") {
            let pending = self
                .game
                .pending()
                .ok_or("現在の予約選択ではありません。")?;
            if input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の予約選択ではありません。".into());
            }
            let entry = value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or("厩の予約を指定してください。")?;
            let offer = d091_stable_offers(&self.game)
                .into_iter()
                .find(|item| item.entry == entry)
                .ok_or("厩の予約を指定してください。")?;
            let detail = match input.get("d091_stable_cell") {
                Some(Value::Null) => None,
                Some(value) => {
                    let cell = value
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .filter(|cell| offer.cells.contains(cell))
                        .ok_or("厩を建てられるマスを指定してください。")?;
                    Some(Detail::Build {
                        rooms: vec![],
                        stables: vec![cell],
                    })
                }
                None => return Err("厩の建設か辞退を指定してください。".into()),
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(offer) = free_plow_offer(&self.game) {
            let (entry, name) = (offer.entry, offer.card_name());
            if input["decision_id"].as_u64() != Some(offer.decision_id) {
                return Err(format!("現在の{name}の選択ではありません。"));
            }
            let detail = match input.get("a019_cell") {
                Some(Value::Null) => None,
                Some(value) => {
                    let cell = value
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .filter(|cell| offer.cells.contains(cell))
                        .ok_or_else(|| format!("{name}で選べる空きマスを指定してください。"))?;
                    Some(Detail::Plow { cell })
                }
                None => return Err(format!("{name}の耕作か辞退を指定してください。")),
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some((id, entry, _, cells)) = d091_offer(&self.game) {
            if input["decision_id"].as_u64() != Some(id) {
                return Err("現在の鋤手の選択ではありません。".into());
            }
            let detail = match input.get("d091_cell") {
                Some(Value::Null) => None,
                Some(value) => {
                    let cell = value
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .filter(|cell| cells.contains(cell))
                        .ok_or("鋤手で選べる空きマスを指定してください。")?;
                    Some(Detail::Plow { cell })
                }
                None => return Err("鋤手の耕作か辞退を指定してください。".into()),
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some((_, id)) = self
            .game
            .pending()
            .and_then(|p| stock_protector_order(&self.game, p))
        {
            if input["decision_id"].as_u64() != Some(id) {
                return Err("現在のカード順の選択ではありません。".into());
            }
            let chosen_order = serde_json::from_value::<Vec<usize>>(input["order"].clone())
                .map_err(|_| "すべてのカードの順番を選んでください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order,
                })?;
            if !next.game.has_pending() {
                next.advance_cpu()?;
            }
            *self = next;
            return Ok(());
        }
        if let Some(pending) = self.game.pending().filter(|p| p.is_stock_protector_offer()) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の家畜警護の選択ではありません。".into());
            }
            let extra = input["b094_continue"]
                .as_bool()
                .ok_or("追加配置するか辞退してください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"confirmed":extra}),
                })?;
            if !next.game.has_pending() {
                next.advance_cpu()?;
            }
            *self = next;
            return Ok(());
        }

        if matches!(self.pending, Some(PendingHarvest::MushroomSequence(_))) {
            return self.resolve_mushroom_sequence(input);
        }
        if matches!(self.pending, Some(PendingHarvest::PostWorkSequence { .. })) {
            return self.resolve_post_work_sequence(input);
        }

        if matches!(self.pending, Some(PendingHarvest::PaidPlow(_)))
            || input.get("paid_plow").is_some()
        {
            return self.resolve_paid_plow(input);
        }
        if input.get("cube_cutter").is_some()
            || matches!(self.pending, Some(PendingHarvest::CubeCutter(_)))
        {
            return self.resolve_cube_cutter(input);
        }
        if let Some(id) = self
            .pending
            .as_ref()
            .and_then(PendingHarvest::construction_id)
        {
            if input.get("cancel").and_then(Value::as_bool) == Some(true) {
                check_construction_id(input, id)?;
                if [
                    "confirmed",
                    "with_wood",
                    "sites",
                    "wood_sites",
                    "improvement_id",
                ]
                .iter()
                .any(|key| input.get(*key).is_some())
                    || (self
                        .pending
                        .as_ref()
                        .is_some_and(PendingHarvest::site_manager)
                        && (input.get("option").is_some() || input.get("baking").is_some()))
                    || self.game.public.active_player != 0
                    || self.game.public.finished
                {
                    return Err("この手の取消を受け付けられません。".into());
                }
                self.pending = None;
                return Ok(());
            }
        }
        if let Some(PendingHarvest::Furrows {
            action,
            decision_id,
            options,
        }) = &self.pending
        {
            if self.game.public.active_player != 0 || self.game.public.finished {
                return Err("the pending decision does not belong to the human player".into());
            }
            let planting = web_furrows_resolution(input, *decision_id)?;
            if planting
                .as_ref()
                .is_some_and(|planting| !options.contains(planting))
            {
                return Err("この畑と作物は選択できません。".into());
            }
            let work = HarvestWork::Furrows {
                action: action.clone(),
                planting,
            };
            return self.after_card_answer(work);
        }
        if let Some(PendingHarvest::Construction {
            action,
            decision_id,
            offer_id: Some(offer_id),
            offer,
        }) = &self.pending
        {
            if self.game.public.active_player != 0 || self.game.public.finished {
                return Err("the pending decision does not belong to the human player".into());
            }
            let choice = offer.resolve(input, *offer_id)?;
            return self.after_card_answer(HarvestWork::Construction {
                action: action.clone(),
                decision_id: *decision_id,
                offer_id: *offer_id,
                choice: Box::new(choice),
            });
        }
        if self.pending.is_some() || self.game.public.finished {
            return Err("no card decision can be resolved right now".into());
        }
        let pending = self.game.pending().ok_or("no card decision is pending")?;
        if pending.is_d132_exemption_offer() {
            use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の隠れ農夫の選択ではありません。".into());
            }
            let sites: Vec<usize> =
                serde_json::from_value(input["sites"].clone()).map_err(|err| err.to_string())?;
            let choice = if sites.is_empty() {
                HarvestDecisionChoice::Decline
            } else {
                HarvestDecisionChoice::Accept
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up: None,
                    sites,
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.asset_value_options().is_some() {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の資産価値の選択ではありません。".into());
            }
            let purchase = input
                .get("purchase")
                .ok_or("資材を選ぶか、辞退してください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"purchase":purchase}),
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if matches!(&pending.kind, PendingKind::FinalHarvestBonus { card_id, .. }
            if matches!(card_id.as_str(), "D099" | "E132"))
        {
            if pending.player != 0
                || input.get("decision_id").and_then(Value::as_u64) != Some(pending.id)
                || !input
                    .as_object()
                    .is_some_and(|input| input.len() == 2 && input.contains_key("count"))
            {
                return Err("現在の終局ボーナスの選択ではありません。".into());
            }
            let count = input
                .get("count")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("交換数を指定してください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::FinalHarvestBonus { count })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(options) = crate::returning_home::night_school_fireplace(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在のかまどの選択ではありません。".into());
            }
            let payload = if input.get("option").is_some_and(Value::is_null) {
                json!({"option":null})
            } else {
                let PendingResolution::ImprovementAction { improvement_index } =
                    ConstructionOffer::Fireplace(options).resolve(input, pending.id)?
                else {
                    return Err("このかまどは選べません。".into());
                };
                json!({"option":improvement_index})
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom { payload })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(options) = crate::returning_home::night_school_site_manager(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の現場監督の選択ではありません。".into());
            }
            let payload = if input.get("option").is_some_and(Value::is_null) {
                json!({"option":null})
            } else {
                let PendingResolution::SiteManagerPurchase {
                    option_index,
                    baking,
                } = ConstructionOffer::SiteManager(options).resolve(input, pending.id)?
                else {
                    return Err("この支払いは選べません。".into());
                };
                json!({"option":option_index,"baking":baking})
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom { payload })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_night_school_paper_maker(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の紙すきの選択ではありません。".into());
            }
            let confirmed = input["confirmed"]
                .as_bool()
                .ok_or("支払うか辞退してください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"confirmed":confirmed}),
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_night_school_offer(pending)
            || crate::returning_home::is_d097_free_occupation_offer(pending)
        {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err(
                    if crate::returning_home::is_d097_free_occupation_offer(pending) {
                        "現在の無心する学生の選択ではありません。"
                    } else {
                        "現在の夜学生の選択ではありません。"
                    }
                    .into(),
                );
            }
            let option = input
                .get("occupation")
                .ok_or("職業を選ぶか辞退してください。")?;
            let resolution = if option.is_null() {
                PendingResolution::Custom {
                    payload: json!({"action":"decline", "manual_harvest":true}),
                }
            } else {
                let index = option.as_u64().ok_or("この職業は選べません。")?;
                PendingResolution::Custom {
                    payload: json!({"action":"choose_option", "index":index, "manual_harvest":true}),
                }
            };
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(resolution)?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_paid_farmland_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の蒸気鋤の選択ではありません。".into());
            }
            let cells: Option<Vec<usize>> = serde_json::from_value(
                input
                    .get("steam_plow")
                    .cloned()
                    .ok_or("畑にするマスを選ぶか、辞退してください。")?,
            )
            .map_err(|_| "このマスは選べません。")?;
            let payload = match cells.as_deref() {
                None => json!({"action":"decline", "manual_harvest":true}),
                Some(cells) => {
                    let detail = match *cells {
                        [cell] => Detail::Plow { cell },
                        [first, second] => Detail::PlowTwo {
                            cells: [first, second],
                        },
                        _ => return Err("このマスは選べません。".into()),
                    };
                    json!({"action":"accept", "detail":detail, "manual_harvest":true})
                }
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom { payload })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_ale_benches_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在のビールベンチの選択ではありません。".into());
            }
            let answer = input["ale_benches"]
                .as_bool()
                .ok_or("小麦1を支払うか、辞退してください。")?;
            use crate::returning_home::ReturningHomeResolution;
            let choice = if answer {
                ReturningHomeResolution::Accept
            } else {
                ReturningHomeResolution::Decline
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::to_value(choice).map_err(|err| err.to_string())?,
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::round_boundary::acquirer_offer(pending).is_some() {
            use crate::round_boundary::{AcquirerPurchase, RoundBoundaryResolution};
            if pending.player != 0
                || input.get("decision_id").and_then(Value::as_u64) != Some(pending.id)
            {
                return Err("現在の購入選択ではありません。".into());
            }
            let purchase: Option<AcquirerPurchase> = serde_json::from_value(
                input
                    .get("purchase")
                    .cloned()
                    .ok_or("品物を選ぶか、辞退してください。")?,
            )
            .map_err(|_| "この品物は選択できません。")?;
            let choice = purchase.map_or(RoundBoundaryResolution::Decline, |purchase| {
                RoundBoundaryResolution::AcceptAcquirerPurchase { purchase }
            });
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::to_value(choice).map_err(|err| err.to_string())?,
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.player != 0 || self.game.public.active_player != 0 {
            return Err("the pending decision does not belong to the human player".into());
        }
        let resolution = match &pending.kind {
            PendingKind::MajorOrMinorImprovementAction { .. }
            | PendingKind::ChooseTriggerOrder { .. }
                if crate::paper_knife::web_sequence_offer(&self.game, pending).is_some() =>
            {
                check_construction_id(input, pending.id)?;
                paper_knife_grant_answer(
                    input,
                    &crate::paper_knife::web_sequence_offer(&self.game, pending).unwrap(),
                )?
            }
            _ if c016_fences(pending, 0) => c016_answer(input, pending.id)?,
            _ if a073_sow(pending, 0) => a073_answer(input, pending.id)?,
            PendingKind::ChooseGain { options, .. }
                if pending.context["paper_knife_gain"] == true =>
            {
                check_construction_id(input, pending.id)?;
                let index = input["gain_index"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("追加の品物を選んでください。")?;
                let chosen = options.get(index).cloned().ok_or("選べない品物です。")?;
                PendingResolution::ChooseGain { chosen }
            }
            PendingKind::Custom { source_card, .. } if source_card == "A003" => {
                check_construction_id(input, pending.id)?;
                PendingResolution::Custom {
                    payload: input
                        .get("paper_knife")
                        .cloned()
                        .ok_or("ペーパーナイフの選択がありません。")?,
                }
            }
            PendingKind::ChooseTriggerOrder { .. }
                if matches!(
                    &pending.continuation,
                    crate::pending::Continuation::FreeRenovation { .. }
                ) =>
            {
                check_construction_id(input, pending.id)?;
                let chosen_order = serde_json::from_value(
                    input
                        .get("order")
                        .cloned()
                        .ok_or("効果の順番を選んでください。")?,
                )
                .map_err(|_| "選択した効果の順番が不正です。")?;
                PendingResolution::ChooseTriggerOrder { chosen_order }
            }
            PendingKind::AfterRenovationBuildStable { .. }
                if matches!(
                    &pending.continuation,
                    crate::pending::Continuation::FreeRenovation { .. }
                ) =>
            {
                check_construction_id(input, pending.id)?;
                let cell = serde_json::from_value(
                    input
                        .get("stable_cell")
                        .cloned()
                        .ok_or("厩の場所または辞退を指定してください。")?,
                )
                .map_err(|_| "厩の指定が不正です。")?;
                PendingResolution::AfterRenovationBuildStable { cell }
            }
            PendingKind::BuildRooms {
                source_card,
                trigger_space,
                ..
            } if source_card == "A149" && *trigger_space == Space::TravelingPlayers => {
                if input.get("wood_sites").is_some() || input.get("decision_id").is_some() {
                    return Err("この増築の選択ではありません。".into());
                }
                let sites: Vec<usize> = serde_json::from_value(
                    input.get("sites").cloned().ok_or("sites are required")?,
                )
                .map_err(|e| format!("invalid room-site sequence: {e}"))?;
                PendingResolution::BuildRooms { sites }
            }
            PendingKind::FurrowsSow { .. }
                if crate::on_play_real_actions::is_furrows_pending(&self.game, pending, 0) =>
            {
                PendingResolution::FurrowsSow {
                    planting: web_furrows_resolution(input, pending.id)?,
                }
            }
            PendingKind::BeforeWorkerExchange { source_card, .. } if source_card == "B063" => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("職業費用の交換を受諾するか辞退してください。")?;
                PendingResolution::BeforeWorkerExchange { take: confirmed }
            }
            PendingKind::SpendResource { .. } => {
                let option_index: Option<usize> = match input.get("option_index") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(
                        serde_json::from_value(v.clone())
                            .map_err(|e| format!("invalid spend_resource option_index: {e}"))?,
                    ),
                };
                PendingResolution::SpendResource { option_index }
            }
            _ => {
                return Err("the pending card decision is not supported by this web action".into())
            }
        };

        let paper_knife_sequence =
            crate::paper_knife::web_sequence_offer(&self.game, pending).is_some();
        let mut next = self.clone();
        next.game.resolve_pending_and_resume(resolution)?;
        if paper_knife_sequence {
            while let Some(answer) = next
                .game
                .pending()
                .and_then(crate::paper_knife::fishing_sibling_default)
            {
                next.game.resolve_pending_and_resume(answer)?;
            }
        }
        finish_cpu_final_bonus(&mut next.game)?;
        if next.game.has_pending() {
            next.bind_stage_id();
        } else {
            next.advance_cpu()?;
        }
        *self = next;
        Ok(())
    }
}

/// Advance every CPU seat that has not yet committed, using only each seat's
/// own observation. Never reads another seat's private packet. The caller runs
/// this on a clone so a failure cannot partially mutate the session.
fn auto_commit_cpus(draft: &mut DraftWeb) -> Result<(), String> {
    let players = draft.state.player_count;
    let mode = draft.state.mode;
    for seat in 1..players {
        let pending = draft.state.commitments[seat].is_none() && !draft.state.is_complete();
        if !pending {
            continue;
        }
        let token = draft.state.current_token();
        let obs = draft
            .state
            .observe_with_catalog(seat, token, &draft.catalog)?;
        let ai = draft.draft_ai;
        let mut rng = decision_rng(draft.setup.seed, seat, token, ai);
        match mode {
            DraftMode::Choose10_7 => {
                let decision = ai.decide_choice(&obs, &mut rng)?;
                draft
                    .state
                    .commit_choice(seat, token, decision.occupations, decision.minors)?;
            }
            _ => {
                let decision = ai.decide_pick(&obs, &mut rng)?;
                draft
                    .state
                    .commit_pick(seat, token, decision.occupation, decision.minor)?;
            }
        }
    }
    Ok(())
}

/// Rebuild a draft session from the sidecar stored by [`Session::export_save`].
///
/// The engine state is loaded and verified before this runs, so the draft is
/// cross-checked against it: player count, start player, and the drafted
/// hands must match the replay-verified initial state. Any mismatch aborts
/// the restore, leaving the running session untouched.
fn restore_draft_section(value: &Value, game: &Game) -> Result<DraftWeb, String> {
    let setup: DraftSetup = serde_json::from_value(
        value
            .get("setup")
            .cloned()
            .ok_or("保存ファイルのドラフト情報に setup がありません")?,
    )
    .map_err(|e| format!("ドラフト設定が不正です: {e}"))?;
    let state_text = serde_json::to_string(
        value
            .get("state")
            .ok_or("保存ファイルのドラフト情報に state がありません")?,
    )
    .map_err(|e| e.to_string())?;
    let state = DraftState::from_json_verified(&state_text)
        .map_err(|e| format!("ドラフト状態が不正です: {e}"))?;
    if !state.is_complete() {
        return Err("完了していないドラフトは復元できません".into());
    }
    if setup.mode != state.mode
        || setup.player_count != state.player_count
        || setup.seed != state.seed
        || setup.deck_version != state.deck_version
        || setup.ruleset != state.ruleset
    {
        return Err("保存ファイルのドラフト設定とドラフト状態が一致しません".into());
    }
    if state.player_count != game.public.players.len() {
        return Err("ドラフトの人数が対局の人数と一致しません".into());
    }
    if game.log.initial_start_player_override != Some(state.start_player) {
        return Err("ドラフトの開始プレイヤーが対局の記録と一致しません".into());
    }
    let card_set: CardSet = serde_json::from_value(
        value
            .get("card_set")
            .cloned()
            .ok_or("保存ファイルのドラフト情報に card_set がありません")?,
    )
    .map_err(|e| format!("ドラフトのカードセットが不正です: {e}"))?;
    let hands = hands_from_completed_draft(&state, &card_set)
        .map_err(|e| format!("ドラフトの手札を復元できません: {e}"))?;
    match &game.log.initial_hands {
        Some(saved) if *saved == hands => {}
        _ => return Err("ドラフトの手札が対局の初期手札と一致しません".into()),
    }
    let pool_kind = value
        .get("pool_kind")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let draft_ai: DraftAiKind = match value.get("draft_ai") {
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| format!("ドラフトAIの指定が不正です: {e}"))?,
        None => DraftAiKind::Random,
    };
    // The catalog is public vocabulary; rebuild it from the card set instead
    // of trusting the file so a tampered catalog cannot inject fake cards.
    let catalog = card_catalog(&card_set);
    Ok(DraftWeb {
        setup,
        state,
        card_set,
        pool_kind,
        catalog,
        game_started: true,
        draft_ai,
    })
}

/// Build the observable draft payload for the browser. It contains only the
/// human seat's own packets and history plus public counts; the seed, other
/// seats' packets, and the private discard pile are never serialized here.
fn draft_json(draft: &DraftWeb, viewer: usize) -> Result<Value, String> {
    let obs =
        draft
            .state
            .observe_with_catalog(viewer, draft.state.current_token(), &draft.catalog)?;
    let complete = draft.state.is_complete();
    // Only the viewer's own final hand may be revealed. Other seats' hands are
    // private even after the draft ends.
    let own_final_hands = if complete {
        draft
            .state
            .final_hands()
            .get(viewer)
            .map(|(occupations, minors)| json!({"occupations": occupations, "minors": minors}))
    } else {
        None
    };
    let ruleset = &draft.state.ruleset;
    let direction = |d: Direction| match d {
        Direction::Left => "left",
        Direction::Right => "right",
    };
    Ok(json!({
        "mode": obs.mode.id(),
        "ruleset_id": obs.ruleset_id,
        "pool_kind": &draft.pool_kind,
        "deck_version": &draft.setup.deck_version,
        // Public ruleset parameters, so a player can see which explicitly
        // chosen conventions the server is using. The direction choice is an
        // The clockwise passing rule is user-adopted, not a claim of official rules.
        "player_count": draft.setup.player_count,
        "start_player": obs.start_player,
        "direction_occupation": direction(ruleset.direction_occupation),
        "direction_minor": direction(ruleset.direction_minor),
        "occupation_phase_first": ruleset.occupation_phase_first,
        "ai": draft.draft_ai.id(),
        "phase": match obs.phase {
            DraftPhase::Drafting => "drafting",
            DraftPhase::Choosing => "choosing",
            DraftPhase::Complete => "complete",
        },
        "round": obs.round,
        "active_kind": obs.active_kind.map(CardKind::as_str),
        "hand_counts": obs.hand_counts,
        "own_picked": obs.own_picked,
        "offered_occupation": obs.offered_occupation,
        "offered_minor": obs.offered_minor,
        "remaining_to_pick": obs.remaining_to_pick,
        "request_token": obs.request_token,
        "history": obs.own_observation_history,
        "complete": complete,
        "game_started": draft.game_started,
        "own_final_hands": own_final_hands,
    }))
}

fn web_draft_pool(
    pool_kind: &str,
    mode: DraftMode,
    players: usize,
) -> Result<(CardSet, DraftPool, String, String), String> {
    Ok(match pool_kind {
        "test_fixture" => {
            let pool = fixture_pool(mode, players);
            let set = fixture_card_set(&pool);
            (
                set,
                pool,
                "test-fixture-v1".to_string(),
                format!("fixture-clockwise-v2-{}", mode.id()),
            )
        }
        "implemented" | "verified_basic" => {
            let set = crate::cards::card_set_for_game(players, true);
            let pool = pool_from_card_set(&set);
            (
                set,
                pool,
                format!("implemented-{players}p-v1"),
                format!("implemented-clockwise-v1-{}", mode.id()),
            )
        }
        other => return Err(format!("unknown draft pool kind: {other}")),
    })
}

fn parse_direction(value: Option<&str>, field: &str) -> Result<Direction, String> {
    match value {
        None | Some("right") => Ok(Direction::Right),
        _ => Err(format!(
            "{field} must be right (clockwise) for this ruleset"
        )),
    }
}

/// Deterministic fixture pool. These IDs are NOT official cards; they exist so
/// the draft foundation can be exercised before the verified card pool (#115)
/// and the card subsystem (#139) are ready.
fn fixture_pool(mode: DraftMode, players: usize) -> DraftPool {
    let n = mode.dealt_per_kind() * players;
    DraftPool::new(
        (0..n).map(|i| format!("FIX-OCC-{i:02}")).collect(),
        (0..n).map(|i| format!("FIX-MIN-{i:02}")).collect(),
    )
}

/// Test-only card set for the fixture draft. These definitions let the
/// draft-to-game bridge (#104) run in the browser before the official pool
/// (#115/#139) is large enough. They are never returned by any `verified_*`
/// function and must not be treated as reviewed cards.
fn fixture_card_set(pool: &DraftPool) -> CardSet {
    let definition = |id: &String, kind: crate::cards::CardKind| CardDefinition {
        use_limit: None,
        id: id.clone(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let mut definitions = Vec::new();
    for id in &pool.occupations {
        definitions.push(definition(id, crate::cards::CardKind::Occupation));
    }
    for id in &pool.minors {
        definitions.push(definition(id, crate::cards::CardKind::MinorImprovement));
    }
    CardSet { definitions }
}

fn optional_string(value: Option<&Value>) -> Result<Option<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.is_empty() => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err("expected a string card id".into()),
    }
}

fn string_list(value: Option<&Value>, field: &str) -> Result<Vec<String>, String> {
    let array = value
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{field} must be an array of card ids"))?;
    array
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{field} must contain only strings"))
        })
        .collect()
}

fn local_request_allowed(host: Option<&str>, origin: Option<&str>, port: u16) -> bool {
    let local_host = host.is_some_and(|value| match value.rsplit_once(':') {
        Some((name, value_port)) => {
            (name == "127.0.0.1" || name == "localhost") && value_port.parse::<u16>() == Ok(port)
        }
        None => false,
    });
    let local_origin = origin.is_none_or(|value| {
        value == format!("http://127.0.0.1:{port}") || value == format!("http://localhost:{port}")
    });
    local_host && local_origin
}

fn json_content_type(value: Option<&str>) -> bool {
    value
        .and_then(|content_type| content_type.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
}

fn response(stream: &mut TcpStream, status: &str, mime: &str, content: &str) -> Result<(), String> {
    let bytes = content.as_bytes();
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(bytes).map_err(|e| e.to_string())
}
fn web_view(session: &Session, store: Option<&DraftCheckpointStore>) -> Value {
    let mut view = session.view();
    view["draft_checkpoint"] = json!({
        "enabled": store.is_some(),
        "can_restore": store.is_some() && session.can_restore_draft(),
    });
    view
}

fn handle(
    mut stream: TcpStream,
    session: &mut Session,
    port: u16,
    store: Option<&DraftCheckpointStore>,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .map_err(|e| e.to_string())?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let mut length = 0usize;
    let mut count = 0usize;
    let mut host: Option<String> = None;
    let mut origin: Option<String> = None;
    let mut content_type: Option<String> = None;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if line.is_empty() || line == "\r\n" || line == "\n" {
            break;
        }
        count += 1;
        if count > 80 {
            return response(
                &mut stream,
                "431 Request Header Fields Too Large",
                "application/json",
                "{\"error\":\"too many headers\"}",
            );
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value
                    .trim()
                    .parse()
                    .map_err(|e: std::num::ParseIntError| e.to_string())?;
            } else if name.eq_ignore_ascii_case("host") {
                host = Some(value.trim().to_ascii_lowercase());
            } else if name.eq_ignore_ascii_case("origin") {
                origin = Some(value.trim().to_ascii_lowercase());
            } else if name.eq_ignore_ascii_case("content-type") {
                content_type = Some(value.trim().to_owned());
            }
        }
    }
    if !local_request_allowed(host.as_deref(), origin.as_deref(), port) {
        return response(
            &mut stream,
            "403 Forbidden",
            "application/json",
            "{\"error\":\"non-local request rejected\"}",
        );
    }
    if method == "POST" && !json_content_type(content_type.as_deref()) {
        return response(
            &mut stream,
            "415 Unsupported Media Type",
            "application/json",
            "{\"error\":\"application/json required\"}",
        );
    }
    if length > request_body_limit(path) {
        return response(
            &mut stream,
            "413 Content Too Large",
            "application/json",
            "{\"error\":\"body too large for this endpoint\"}",
        );
    }
    let mut bytes = vec![0u8; length];
    reader.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    if method == "GET" && path == "/" {
        return response(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX);
    }
    // State polling and actions advance the clock. A preview is strictly
    // read-only, even if it arrives just after the deadline.
    let read_only_preview = (method, path) == ("POST", "/api/preview")
        || (method, path) == ("POST", "/api/action_details/describe")
        || (method, path) == ("POST", "/api/action_details/preview");
    if !read_only_preview && (method, path) != ("POST", "/api/play") {
        if let Err(error) = session.enforce_match_clock() {
            eprintln!("match clock timeout: {error}");
        }
    }
    let result: Result<Value, String> = (|| match (method, path) {
        ("GET", "/api/state") => Ok(web_view(session, store)),
        ("POST", "/api/preview") | ("POST", "/api/action_details/preview") => {
            let input = serde_json::from_slice(&bytes).map_err(|_| "invalid preview request")?;
            session.preview_action(&input)
        }
        ("POST", "/api/action_details/describe") => {
            let input = serde_json::from_slice(&bytes)
                .map_err(|_| "invalid action_detail describe request")?;
            session.describe_action_details(&input)
        }
        ("GET", "/api/draft/state") => session.draft_view(),
        ("POST", "/api/draft/checkpoint/save") | ("POST", "/api/draft/checkpoint/restore") => {
            let input: Value =
                serde_json::from_slice(&bytes).map_err(|_| "不正な保存操作です。")?;
            if !input.as_object().is_some_and(|object| object.is_empty()) {
                return Err("保存・再開に追加の入力は指定できません。".into());
            }
            let store = store.ok_or("このサーバーではドラフトの途中保存が無効です。")?;
            if path.ends_with("/save") {
                store.save(session)?;
                Ok(json!({"saved": true}))
            } else {
                store.restore(session)?;
                Ok(web_view(session, Some(store)))
            }
        }
        ("POST", "/api/draft/new")
        | ("POST", "/api/draft/pick")
        | ("POST", "/api/draft/choice")
        | ("POST", "/api/draft/start-game")
        | ("POST", "/api/draft/reset") => {
            let value: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            match path {
                "/api/draft/new" => session.start_draft(&value)?,
                "/api/draft/pick" => session.draft_pick(&value)?,
                "/api/draft/choice" => session.draft_choice(&value)?,
                "/api/draft/start-game" => session.start_draft_game(&value)?,
                _ => session.reset_draft(),
            }
            Ok(web_view(session, store))
        }
        ("POST", "/api/save") => {
            // The save is an explicit user action: it returns the full state,
            // including hidden information, so it is never served by GET.
            //
            // It is returned as *text*, not as a JSON object: the 64-bit seeds
            // exceed 2^53, so a JavaScript `JSON.parse`/`JSON.stringify` round
            // trip would round them and the file would no longer load.
            let save = session.export_save()?;
            let text = serde_json::to_string_pretty(&save).map_err(|e| e.to_string())?;
            Ok(json!({
                "save_text": text,
                "download_name": session.save_name(),
            }))
        }
        ("POST", "/api/load") => {
            let value: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            session.import_save(&value)?;
            Ok(web_view(session, store))
        }
        ("POST", "/api/new")
        | ("POST", "/api/play")
        | ("POST", "/api/free")
        | ("POST", "/api/harvest")
        | ("POST", "/api/decision")
        | ("POST", "/api/action_details/commit") => {
            let value: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            if path == "/api/new" {
                session.reset(&value)?;
            } else if path == "/api/play" {
                session.play_with_match_clock_at(&value, now_millis())?;
            } else if path == "/api/free" {
                session.free(&value)?;
            } else if path == "/api/action_details/commit" {
                session.commit_action_details(&value, now_millis())?;
            } else if path == "/api/harvest" {
                session.harvest(&value)?;
            } else {
                session.resolve_decision(&value)?;
            }
            Ok(web_view(session, store))
        }
        _ => Err("endpoint not found".into()),
    })();
    if !read_only_preview {
        if let Err(error) = session.settle_match_clock() {
            eprintln!("match clock settle: {error}");
        }
    }
    match result {
        Ok(value) => response(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            &value.to_string(),
        ),
        Err(error) if error == STALE_TIMED_WORK || error == TIMED_OUT_WORK => response(
            &mut stream,
            "409 Conflict",
            "application/json; charset=utf-8",
            &json!({
                "error": error,
                "reason": if error == TIMED_OUT_WORK { "work_timeout" } else { "stale_work" },
                "state": web_view(session, store),
            })
            .to_string(),
        ),
        Err(error) => response(
            &mut stream,
            "400 Bad Request",
            "application/json; charset=utf-8",
            &json!({"error": error}).to_string(),
        ),
    }
}
/// Start the local UI on the port from `AGRICOLA_WEB_PORT`, or 8787.
pub fn serve(config: Config) -> Result<(), String> {
    let port = std::env::var("AGRICOLA_WEB_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8787);
    serve_on(config, port)
}

/// Bind the loopback-only UI on `port` and serve until the process stops.
///
/// Port `0` asks the OS for a free port and prints the bound URL. Only
/// loopback `Host`/`Origin` values for the bound port are accepted, so the
/// boundary stays single-user and local regardless of the chosen port.
pub fn serve_on(config: Config, port: u16) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("failed to bind 127.0.0.1:{port}: {error}"))?;
    let bound = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let mut session = Session::new(config)?;
    let store = DraftCheckpointStore::from_environment();
    println!("Agricola local UI: http://127.0.0.1:{bound}/");
    for accepted in listener.incoming() {
        match accepted {
            Ok(stream) => {
                if let Err(error) = handle(stream, &mut session, bound, store.as_ref()) {
                    eprintln!("UI request error: {error}");
                }
            }
            Err(error) => eprintln!("UI connection error: {error}"),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::evaluation::EvaluationPolicy;

    #[test]
    fn e152_web_accepts_only_the_current_owners_offer() {
        let game = crate::cards::per_card_generated::e152::tests::opening(0, 1);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let offer = &session.view()["decision"];
        assert_eq!(offer["type"], "e152_minor");
        assert_eq!(offer["options"], json!(["D067", "A014"]));
        let id = offer["decision_id"].as_u64().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id + 1, "e152_minor":1}))
            .is_err());
        session
            .resolve_decision(&json!({"decision_id":id, "e152_minor":1}))
            .unwrap();
        assert_eq!(session.game.cards.hands[0], ["D067"]);
        assert_eq!(session.game.public.players[0].supply.food, 0);
    }

    #[test]
    fn e144_web_retains_human_choice_after_cpu_e122_with_and_without_harvest() {
        use crate::cards::{card_set_for_game, CardKind};

        for harvesting in [false, true] {
            let set = card_set_for_game(3, true);
            let mut occupations = set.definitions.iter().filter(|card| {
                card.kind == CardKind::Occupation && !matches!(card.id.as_str(), "E122" | "E144")
            });
            let mut minors = set
                .definitions
                .iter()
                .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B053");
            let mut hands = vec![vec!["E144".to_owned()], vec!["E122".to_owned()], Vec::new()];
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    occupations
                        .by_ref()
                        .take(7 - hand.len())
                        .map(|card| card.id.clone()),
                );
                if seat == 1 {
                    hand.push("B053".to_owned());
                }
                hand.extend(
                    minors
                        .by_ref()
                        .take(14 - hand.len())
                        .map(|card| card.id.clone()),
                );
            }
            let config = Config {
                seed: 2465,
                players: 3,
                additional_action_space_enabled: false,
            };
            let mut game =
                Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0)
                    .unwrap();
            let none = Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            };
            let use_space = |space| Action {
                space,
                ..none.clone()
            };
            let occupation = |space, card_id: &str| Action {
                space,
                detail: Detail::PlayOccupation {
                    card_id: card_id.to_owned(),
                },
            };
            for action in [
                occupation(Space::Lessons, "E144"),
                occupation(Space::ExtraLessons, "E122"),
                use_space(Space::ClayPit),
                use_space(Space::DayLaborer),
                use_space(Space::GrainSeeds),
                use_space(Space::Forest),
                use_space(Space::ReedBank),
            ] {
                game.apply(action).unwrap();
            }
            if harvesting {
                for space in [
                    Space::GrainSeeds,
                    Space::MeetingPlace, // Seat 2 becomes start player; seat 1 goes last.
                    Space::Fishing,
                    Space::Forest,
                    Space::ClayPit,
                ] {
                    game.apply(use_space(space)).unwrap();
                }
                for round in 3..=4 {
                    assert_eq!(game.public.round, round);
                    let actions = [
                        Space::ClayPit,
                        Space::ReedBank,
                        Space::GrainSeeds,
                        Space::Fishing,
                        Space::Forest,
                        Space::DayLaborer,
                    ];
                    for space in actions.into_iter().take(if round == 4 { 5 } else { 6 }) {
                        game.apply(use_space(space)).unwrap();
                    }
                }
            }
            assert_eq!(game.public.active_player, 1);
            assert_eq!(game.will_harvest_after_work(), harvesting);
            // CPU selectability and replay are separate: feed this legal
            // candidate through the exact route used by the ordinary Web CPU.
            let mut session = Session::new(config).unwrap();
            session.game = game;
            let initial_stone = session.game.public.players[0].supply.stone;
            let before_reed = session.game.public.players[0].supply.reed;
            let action = Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B053".to_owned(),
                },
            };
            assert!(
                session.try_cpu_candidate(&action),
                "ordinary CPU path: harvesting={harvesting}, queue result={:?}",
                session.clone().queue_or_apply(action),
            );
            let offered = session.view();
            assert_eq!(offered["decision"]["type"], "wares_salesman");
            assert!(offered["harvest"].is_null());
            let id = offered["decision"]["decision_id"].as_u64().unwrap();
            if !harvesting {
                let saved = session.export_save().unwrap();
                let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
                assert!(loaded.pending().is_some_and(
                    |offer| offer.player == 0 && offer.wares_salesman_options().is_some()
                ));
            }
            session
                .resolve_decision(&json!({ "decision_id": id, "wares_salesman_option": 1 }))
                .unwrap();
            if harvesting {
                assert_eq!(session.view()["harvest"]["phase"], "feeding");
                session
                    .harvest(&json!({ "feeding": FeedingPlan::default() }))
                    .unwrap();
                assert_eq!(session.view()["harvest"]["phase"], "breeding");
                let breeding = BreedingPlan::simple(&session.game.public.players[0]);
                session.harvest(&json!({ "breeding": breeding })).unwrap();
                assert_eq!(session.game.public.round, 5);
            }
            let saved = session.export_save().unwrap();
            let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(loaded.public.players[0].supply.stone, initial_stone + 1);
            assert_eq!(loaded.public.players[0].supply.reed, before_reed + 1);
        }
    }

    #[test]
    fn d018_web_offers_farmland_before_the_manual_harvest() {
        use crate::cards::{card_set_for_game, CardKind};

        let set = card_set_for_game(2, true);
        let mut hands = vec![vec!["D018".to_owned()], Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "D018")
                .map(|card| card.id.clone());
            let reserved = usize::from(kind == CardKind::MinorImprovement);
            hands[0].extend(pool.by_ref().take(7 - reserved));
            hands[1].extend(pool.take(7));
        }
        let cfg = Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(cfg, set, hands, 0).unwrap();
        let last = Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        };
        for round in 1..=4 {
            let second = if round == 1 {
                let card_id = "D018".to_owned();
                (Space::MeetingPlace, Detail::PlayMinor { card_id })
            } else {
                (Space::ReedBank, Detail::None)
            };
            for (space, detail) in [
                (Space::Forest, Detail::None),
                (Space::ClayPit, Detail::None),
                second,
            ] {
                game.apply(Action { space, detail }).unwrap();
            }
            if round < 4 {
                game.apply(last.clone()).unwrap();
            }
        }
        let mut session = Session {
            game,
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock_match_id: next_clock_match_id(),
            clock: crate::game_clock::GameClock::from_preset(
                2,
                crate::game_clock::ClockPreset::Unlimited,
                crate::game_clock::TimeoutPolicy::default(),
                now_millis(),
            )
            .unwrap(),
        };
        session.queue_or_apply(last).unwrap();
        session.advance_cpu().unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "steam_plow");
        let id = offer["decision_id"].as_u64().unwrap();
        let wood = session.game.public.players[0].supply.wood;
        let saved = session.export_save().unwrap();
        for cells in [Value::Null, json!([4])] {
            let mut restored = session.clone();
            restored.import_save(&saved).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            for stale in [
                json!({"decision_id": id + 1, "steam_plow": cells}),
                json!({"decision_id": id, "steam_plow": [0]}),
                json!({"decision_id": id}),
            ] {
                assert!(restored.resolve_decision(&stale).is_err());
            }
            assert_eq!(restored.export_save().unwrap(), saved);
            restored
                .resolve_decision(&json!({"decision_id": id, "steam_plow": cells}))
                .unwrap();
            let paid = !cells.is_null();
            let owner = &restored.game.public.players[0];
            assert_eq!(owner.supply.wood, wood - 2 * u32::from(paid));
            assert_eq!(owner.farm_fields(), usize::from(paid));
            assert_eq!(restored.view()["harvest"]["phase"], "feeding");
            restored
                .harvest(&json!({ "feeding": FeedingPlan::default() }))
                .unwrap();
            let breeding = BreedingPlan::simple(&restored.game.public.players[0]);
            restored.harvest(&json!({ "breeding": breeding })).unwrap();
            assert_eq!(restored.game.public.round, 5);
        }
    }

    #[test]
    fn a029_web_owner_choice_survives_round_end_and_save() {
        use crate::cards::{card_set_for_game, CardKind};

        let set = card_set_for_game(2, true);
        let named = ["A029", "A101", "A104"];
        let mut hands = vec![named.map(str::to_owned).to_vec(), Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
            let reserved = if kind == CardKind::Occupation { 2 } else { 1 };
            hands[0].extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            hands[1].extend(pool.take(7).map(|card| card.id.clone()));
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, space, detail| {
            game.apply(Action { space, detail }).unwrap();
        };
        for id in ["A101", "A104"] {
            work(
                &mut game,
                Space::Lessons,
                Detail::PlayOccupation { card_id: id.into() },
            );
            work(&mut game, Space::ClayPit, Detail::None);
            if id == "A101" {
                work(&mut game, Space::Forest, Detail::None);
            } else {
                work(
                    &mut game,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "A029".into(),
                    },
                );
            }
            work(&mut game, Space::ReedBank, Detail::None);
        }
        work(&mut game, Space::GrainSeeds, Detail::None);
        work(&mut game, Space::ClayPit, Detail::None);
        work(&mut game, Space::Forest, Detail::None);
        let mut session = Session {
            game,
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock_match_id: next_clock_match_id(),
            clock: crate::game_clock::GameClock::from_preset(
                2,
                crate::game_clock::ClockPreset::Unlimited,
                crate::game_clock::TimeoutPolicy::default(),
                now_millis(),
            )
            .unwrap(),
        };
        session.advance_cpu().unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "ale_benches");
        let id = offer["decision_id"].as_u64().unwrap();
        let saved = session.export_save().unwrap();
        let grain = session.game.public.players[0].supply.grain;
        let points = session.game.public.players[0].bonus_points;
        let food = session.game.public.players[1].supply.food;
        for accept in [false, true] {
            let mut restored = session.clone();
            restored.import_save(&saved).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            assert!(restored
                .resolve_decision(&json!({"decision_id": id+1, "ale_benches": accept}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), saved);
            restored
                .resolve_decision(&json!({"decision_id": id, "ale_benches": accept}))
                .unwrap();
            assert!(restored.game.pending().is_none());
            assert_eq!(restored.game.public.round, 4);
            assert_eq!(
                restored.game.public.players[0].supply.grain,
                grain - u32::from(accept)
            );
            assert_eq!(
                restored.game.public.players[0].bonus_points,
                points + i32::from(accept)
            );
            assert_eq!(
                restored.game.public.players[1].supply.food,
                food + u32::from(accept)
            );
            let updated_save = restored.export_save().unwrap();
            let mut again = restored.clone();
            again.import_save(&updated_save).unwrap();
            assert_eq!(again.game.public, restored.game.public);
        }
    }

    #[test]
    fn e102_web_accepts_goods_or_decline_and_rejects_stale_answers() {
        let mut session = Session {
            game: Game::with_cards(
                Config {
                    players: 2,
                    seed: 42,
                    additional_action_space_enabled: false,
                },
                crate::cards::card_set_for_game(2, true),
            )
            .unwrap(),
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock_match_id: next_clock_match_id(),
            clock: crate::game_clock::GameClock::from_preset(
                2,
                crate::game_clock::ClockPreset::Unlimited,
                crate::game_clock::TimeoutPolicy::default(),
                now_millis(),
            )
            .unwrap(),
        };
        session.game.public.start_player = 0;
        let owner = &mut session.game.public.players[0];
        owner.played_cards.push("E102".into());
        owner.supply.food = 2;
        session.game.start_round().unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "acquirer_purchase");
        let id = decision["decision_id"].as_u64().unwrap();
        assert_eq!(decision["cost"], 2);
        assert!(decision["options"]
            .as_array()
            .unwrap()
            .contains(&json!("cattle")));
        let original = session.game.state_hash();
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"purchase":"reed"}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"purchase":"food"}))
            .is_err());
        assert_eq!(session.game.state_hash(), original);
        let mut decline = session.clone();
        decline
            .resolve_decision(&json!({"decision_id":id,"purchase":null}))
            .unwrap();
        assert_eq!(decline.game.public.players[0].supply.food, 2);
        assert!(!decline.game.has_pending());
        session
            .resolve_decision(&json!({"decision_id":id,"purchase":"reed"}))
            .unwrap();
        assert_eq!(session.game.public.players[0].supply.food, 0);
        assert_eq!(session.game.public.players[0].supply.reed, 1);
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"purchase":"reed"}))
            .is_err());
    }

    fn ready_cpu_session(players: usize, mcts: bool) -> Session {
        let mut session = Session::new(Config {
            players,
            seed: 42,
            ..Config::default()
        })
        .unwrap();
        let available = session.game.available_spaces();
        let space = [
            Space::DayLaborer,
            Space::Forest,
            Space::GrainSeeds,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .expect("an opening work space is available");
        session
            .stage_human_work(&json!({"space": space, "detail": Detail::None}))
            .unwrap();
        assert_ne!(session.game.public.active_player, 0);
        session.mcts = mcts;
        session
    }

    struct ClockProbe {
        search: std::cell::Cell<Option<std::time::Instant>>,
        details: std::cell::Cell<Option<std::time::Instant>>,
        bad_detail: bool,
    }

    impl SpacePolicy for ClockProbe {
        fn select(&self, _: &Observation, _: &[Space], _: &mut ChaCha8Rng) -> Option<Space> {
            panic!("Web CPU must use the timed selection entry point");
        }

        fn select_with_deadline(
            &self,
            _: &Observation,
            legal: &[Space],
            _: &mut ChaCha8Rng,
            deadline: Option<std::time::Instant>,
        ) -> Option<Space> {
            assert!(self.search.replace(deadline).is_none());
            legal.first().copied()
        }
    }

    impl DetailPolicy for ClockProbe {
        fn produce(&self, _: &Observation, _: Space) -> Option<Action> {
            panic!("Web CPU must use the timed details entry point");
        }

        fn produce_with_deadline(
            &self,
            obs: &Observation,
            space: Space,
            deadline: Option<std::time::Instant>,
        ) -> Option<Action> {
            assert!(self.details.replace(deadline).is_none());
            if self.bad_detail {
                // Cell 0 is the initial house, never a valid plow target.
                return Some(Action {
                    space,
                    detail: Detail::Plow { cell: 0 },
                });
            }
            SimpleDetails.produce(obs, space)
        }
    }

    #[test]
    fn cpu_passes_one_absolute_clock_to_search_and_details() {
        let mut session = ready_cpu_session(2, false);
        let probe = ClockProbe {
            search: Default::default(),
            details: Default::default(),
            bad_detail: false,
        };
        let clock = DecisionBudgetSpec::with_reserve(
            std::time::Duration::from_secs(2),
            std::time::Duration::from_millis(87),
        )
        .resolve();
        let before = session.game.log.events.len();
        assert!(!session.take_cpu_turn(&probe, &probe, clock).unwrap());
        assert_eq!(probe.search.get(), Some(clock.search_deadline()));
        assert_eq!(probe.details.get(), Some(clock.deadline()));
        assert_eq!(session.game.log.events.len(), before + 1);
        assert_eq!(session.game.public.active_player, 0);
    }

    #[test]
    fn cpu_expiry_or_rejected_detail_does_not_run_a_second_detailed_search() {
        for (limit, bad_detail) in [
            (std::time::Duration::ZERO, false),
            (std::time::Duration::from_secs(2), true),
        ] {
            let mut session = ready_cpu_session(2, false);
            let probe = ClockProbe {
                search: Default::default(),
                details: Default::default(),
                bad_detail,
            };
            let before = session.game.log.events.len();
            assert!(session
                .take_cpu_turn(&probe, &probe, DecisionBudgetSpec::new(limit).resolve())
                .unwrap());
            assert_eq!(probe.search.get().is_some(), bad_detail);
            assert_eq!(probe.details.get().is_some(), bad_detail);
            assert_eq!(session.game.log.events.len(), before + 1);
            assert_eq!(session.game.public.active_player, 0);
            session.game.validate().unwrap();
            let restored = Game::load_json(&session.game.save_json().unwrap()).unwrap();
            assert_eq!(restored.log.events, session.game.log.events);
            assert_eq!(restored.state_hash(), session.game.state_hash());
        }
    }

    #[test]
    fn expired_web_cpu_turns_still_complete_for_both_builtin_policies() {
        for players in [2, 4] {
            for mcts in [false, true] {
                let mut session = ready_cpu_session(players, mcts);
                let before = session.game.log.events.len();
                session.budget = 100_000;
                session
                    .advance_cpu_with_budget(DecisionBudgetSpec::new(std::time::Duration::ZERO))
                    .unwrap();
                assert!(session.game.log.events.len() > before);
                assert_eq!(session.game.public.active_player, 0);
                session.game.validate().unwrap();
                let restored = Game::load_json(&session.game.save_json().unwrap()).unwrap();
                assert_eq!(restored.state_hash(), session.game.state_hash());
            }
        }
    }

    #[test]
    fn action_preview_matches_the_existing_web_actions_without_changing_the_save() {
        let session = Session::new(Config::default()).unwrap();
        let before = session.export_save().unwrap();
        for (kind, payload, legal) in [
            (
                "work",
                json!({"space": "farmland", "detail": {"Plow": {"cell": 2}}}),
                true,
            ),
            (
                "work",
                json!({"space": "farmland", "detail": {"Plow": {"cell": 0}}}),
                false,
            ),
            (
                "free",
                json!({"action": {"DiscardGood": {"good": "food", "quantity": 1}}}),
                true,
            ),
            (
                "free",
                json!({"action": {"DiscardGood": {"good": "food", "quantity": 999}}}),
                false,
            ),
        ] {
            let mut preview = payload.clone();
            preview["kind"] = json!(kind);
            assert_eq!(
                session.preview_action(&preview).unwrap(),
                json!({"legal": legal})
            );
            let mut committing = session.clone();
            let result = if kind == "work" {
                committing.play(&payload)
            } else {
                committing.free(&payload)
            };
            assert_eq!(result.is_ok(), legal, "{payload}");
            assert_eq!(session.export_save().unwrap(), before);
            assert_eq!(committing.export_save().unwrap() != before, legal);
        }
    }

    #[test]
    fn timed_action_preview_uses_current_revision_and_timeout_policy() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

        let mut session = seeded_session(44);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 1_000,
                increment_ms: 0,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(1).unwrap();
        let action = json!({
            "kind": "work",
            "space": Space::Farmland,
            "detail": Detail::Plow { cell: 2 },
            "work_revision": session.timed_work_revision().unwrap(),
        });
        let mut stale = action.clone();
        stale["work_revision"] = json!("old");
        assert_eq!(
            session.preview_action_at(&action, 501).unwrap(),
            json!({"legal": true})
        );
        assert_eq!(
            session.preview_action_at(&stale, 501).unwrap(),
            json!({"legal": false})
        );
        assert_eq!(
            session.preview_action_at(&action, 1_002).unwrap(),
            json!({"legal": false})
        );
        let before = session.game.save_json().unwrap();
        session.clock.timeout_policy = TimeoutPolicy::RecordOnly;
        let clock = session.clock.clone();
        assert_eq!(
            session.preview_action_at(&action, 1_002).unwrap(),
            json!({"legal": true})
        );
        assert_eq!(session.game.save_json().unwrap(), before);
        assert_eq!(session.clock, clock);
    }

    #[test]
    fn expired_http_action_preview_keeps_clock_and_game_unchanged() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

        let mut session = seeded_session(44);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 1_000,
                increment_ms: 0,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(1).unwrap();
        assert!(session.expired_work_charge_at(now_millis()).is_some());
        let before_game = session.game.save_json().unwrap();
        let before_clock = serde_json::to_value(&session.clock).unwrap();
        let body = json!({
            "kind": "work",
            "space": Space::Farmland,
            "detail": Detail::Plow { cell: 2 },
            "work_revision": session.timed_work_revision().unwrap(),
        })
        .to_string();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle(stream, &mut session, port, None).unwrap();
            session
        });
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        write!(
            client,
            "POST /api/preview HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(body).unwrap(),
            json!({"legal": false})
        );
        let session = server.join().unwrap();
        assert_eq!(session.game.save_json().unwrap(), before_game);
        assert_eq!(serde_json::to_value(&session.clock).unwrap(), before_clock);
    }

    #[test]
    fn action_preview_shares_turn_and_pending_rules_and_cannot_authorize_later_play() {
        let mut session = Session::new(Config::default()).unwrap();
        let payload = json!({"kind": "work", "space": "farmland", "detail": {"Plow": {"cell": 2}}});
        assert_eq!(
            session.preview_action(&payload).unwrap(),
            json!({"legal": true})
        );

        let mut cpu_turn = session.clone();
        cpu_turn.game.public.active_player = 1;
        assert_eq!(
            cpu_turn.preview_action(&payload).unwrap(),
            json!({"legal": false})
        );
        assert!(cpu_turn.play(&payload).is_err());

        let mut resolving = session.clone();
        resolving.pending = Some(PendingHarvest::Feeding(HarvestWork::Ordinary(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })));
        let free =
            json!({"kind": "free", "action": {"DiscardGood": {"good": "food", "quantity": 1}}});
        let unresolved_save = resolving.game.save_json().unwrap();
        assert_eq!(
            resolving.preview_action(&payload).unwrap(),
            json!({"legal": false})
        );
        assert_eq!(
            resolving.preview_action(&free).unwrap(),
            json!({"legal": false})
        );
        assert!(resolving.free(&free).is_err());
        assert_eq!(resolving.game.save_json().unwrap(), unresolved_save);

        session.play(&payload).unwrap();
        let after = session.export_save().unwrap();
        assert_eq!(
            session.preview_action(&payload).unwrap(),
            json!({"legal": false})
        );
        assert!(
            session.play(&payload).is_err(),
            "a preview never grants permission"
        );
        assert_eq!(session.export_save().unwrap(), after);
        Game::load_json(&session.game.save_json().unwrap()).unwrap();
    }

    #[test]
    fn action_details_describe_preview_commit_share_the_web_engine_path() {
        let mut session = Session::new(Config::default()).unwrap();
        let describe = session
            .describe_action_details(&json!({"space": "farmland"}))
            .unwrap();
        assert_eq!(describe["space"], json!("farmland"));
        assert_eq!(describe["category"], json!("fields"));
        assert_eq!(describe["allow_non_simple_details"], json!(true));
        assert_eq!(describe["structurally_available"], json!(true));
        assert!(describe["hints"]["plow_cells"]
            .as_array()
            .is_some_and(|cells| cells.contains(&json!(2))));

        let before = session.export_save().unwrap();
        let payload = json!({"kind": "work", "space": "farmland", "detail": {"Plow": {"cell": 2}}});
        assert_eq!(
            session.preview_action(&payload).unwrap(),
            json!({"legal": true})
        );
        assert_eq!(session.export_save().unwrap(), before);

        session
            .commit_action_details(&payload, now_millis())
            .unwrap();
        let after = session.export_save().unwrap();
        assert_ne!(after, before);
        assert!(session
            .commit_action_details(&payload, now_millis())
            .is_err());
        assert_eq!(session.export_save().unwrap(), after);
    }

    #[test]
    fn local_api_rejects_cross_site_and_simple_form_posts() {
        assert!(local_request_allowed(Some("127.0.0.1:8787"), None, 8787));
        assert!(local_request_allowed(
            Some("localhost:8787"),
            Some("http://localhost:8787"),
            8787
        ));
        assert!(!local_request_allowed(
            Some("evil.example:8787"),
            Some("http://evil.example:8787"),
            8787
        ));
        assert!(!local_request_allowed(
            Some("127.0.0.1:8787"),
            Some("https://evil.example"),
            8787
        ));
        assert!(!local_request_allowed(None, None, 8787));
        assert!(!local_request_allowed(Some("127.0.0.1:9999"), None, 8787));
        assert!(json_content_type(Some("application/json; charset=utf-8")));
        assert!(!json_content_type(Some("text/plain")));
        assert!(!json_content_type(None));
    }

    #[test]
    fn rejects_invalid_configuration_and_move() {
        let mut session = Session::new(Config::default()).unwrap();
        assert!(session.reset(&json!({"players":5})).is_err());
        assert!(session.play(&json!({"space":"not_a_space"})).is_err());
        session
            .reset(&json!({"players":4,"seed":100,"extra":true}))
            .unwrap();
        assert_eq!(session.game.public.players.len(), 4);
        session.game.validate().unwrap();
    }

    #[test]
    fn web_verified_preset_is_not_the_experimental_implemented_pool() {
        let mut session = Session::new(Config::default()).unwrap();
        let verified = crate::cards::verified_basic_card_set(2).unwrap();
        session
            .reset(&json!({"players":2,"seed":22,"preset":"verified"}))
            .unwrap();
        assert_eq!(
            session.game.card_set.content_hash(),
            verified.content_hash()
        );
        assert!(session.game.card_set.definition("E124").is_none());

        session
            .reset(&json!({"players":2,"seed":22,"preset":"implemented"}))
            .unwrap();
        assert!(session.game.card_set.definition("E124").is_some());
        assert!(session
            .reset(&json!({"players":3,"preset":"verified"}))
            .is_err());
    }

    #[test]
    fn a089_web_lessons_and_round_start_stable_keep_choices_on_save_and_replay() {
        use crate::cards::{card_set_for_game, CardKind};

        let mut set = card_set_for_game(2, true);
        assert!(set.definition("A089").is_none(), "validation only");
        set.definitions.extend(
            crate::hard_cluster_2_ops::cluster_two_cards()
                .into_iter()
                .filter(|card| card.id == "A089"),
        );
        let mut hands = vec![vec!["A089".into()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "A089");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        };
        let mut session = Session::new(config.clone()).unwrap();
        session.game =
            Game::with_cards_and_hands_with_start_player(config, set.clone(), hands.clone(), 1)
                .unwrap();
        session
            .game
            .apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(session.game.public.active_player, 0);
        assert_eq!(session.view()["a089_free_stables"], 4);
        let opening = session.export_save().unwrap();
        let lesson = |rounds| {
            json!({"space":Space::Lessons,"detail":
            Detail::PlayOccupationWithRoundSpaces {card_id:"A089".into(),rounds}})
        };
        for illegal in [vec![4, 4], vec![4, 6], vec![4, 15]] {
            assert!(session.play(&lesson(illegal)).is_err());
            assert_eq!(session.export_save().unwrap(), opening);
        }
        let mut skip = session.clone();
        skip.play(&lesson(vec![])).unwrap();
        assert!(skip.game.public.players[0]
            .round_space_deliveries
            .is_empty());
        session.play(&lesson(vec![4, 10])).unwrap();
        assert_eq!(session.game.public.players[0].stables_committed(), 2);
        assert_eq!(session.view()["a089_free_stables"], 2);

        // Start player is seat 1; complete real ordinary rounds, then use
        // Session for the placement that must preserve R4's human offer.
        let legal_work = |game: &Game| {
            [
                Space::ReedBank,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::DayLaborer,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| game.legal_spaces().contains(space))
            .unwrap()
        };
        while session.game.public.round < 3 {
            let space = legal_work(&session.game);
            session
                .game
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
        }
        assert_eq!(session.game.public.active_player, 1);
        for _ in 0..3 {
            let space = legal_work(&session.game);
            session
                .game
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
        }
        assert_eq!(session.game.public.active_player, 0);
        let space = legal_work(&session.game);
        session
            .play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(session.game.public.round, 4);
        assert_eq!(offer["type"], "d091_stable");
        assert_eq!(offer["stables"][0]["card_id"], "A089");
        let id = offer["decision_id"].as_u64().unwrap();
        let entry = offer["stables"][0]["entry"].as_u64().unwrap();
        let saved = session.export_save().unwrap();
        let cell = offer["stables"][0]["cells"][0].as_u64().unwrap() as usize;
        let answer = |id, cell: Option<usize>| {
            json!({
                "decision_id":id,"d091_stable_entry":entry,"d091_stable_cell":cell
            })
        };
        for invalid in [answer(id + 1, Some(cell)), answer(id, Some(99))] {
            assert!(session.resolve_decision(&invalid).is_err());
            assert_eq!(session.export_save().unwrap(), saved);
        }
        for accept in [false, true] {
            let mut branch = session.clone();
            branch.import_save(&saved).unwrap();
            assert_eq!(branch.view()["decision"], offer);
            let wood = branch.game.public.players[0].supply.wood;
            branch
                .resolve_decision(&answer(id, accept.then_some(cell)))
                .unwrap();
            let player = &branch.game.public.players[0];
            assert_eq!(player.farm[cell].stable, accept);
            assert_eq!(player.supply.wood, wood);
            assert!(!player.round_space_deliveries.contains_key(&4));
            assert_eq!(player.round_space_deliveries[&10][0].card_id, "A089");
            assert_eq!(player.stables_committed(), 1 + usize::from(accept));
            assert!(branch
                .game
                .public
                .used_by_player
                .first()
                .is_none_or(|spaces| spaces.is_empty()));
            let state = branch.game.public.clone();
            let result = branch.export_save().unwrap();
            branch.import_save(&result).unwrap();
            assert_eq!(branch.game.public, state);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(1),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, state);
        }
    }

    #[test]
    fn b026_web_replaces_one_grain_action_and_replays_the_same_worker() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::BakeAllocation;
        use crate::model::{Crop, Improvement, RoundCard, Tile};

        let set = card_set_for_game(2, true);
        let mut hands = vec![vec!["B026".to_owned(), "D088".to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| !["B026", "D088"].contains(&card.id.as_str()) && card.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let kept = usize::from(seat == 0);
                hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
            }
        }
        let setup = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                let mut early = game.public.revealed.clone();
                early.extend(game.hidden_round_deck.iter().rev().take(2).copied());
                early.contains(&RoundCard::MajorImprovement).then_some(game)
            })
            .expect("legal deal with major improvement by R3");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };

        for mode in 0..5 {
            let mut game = setup.clone();
            for round in 1..=3 {
                let (first, first_detail, second) = match (round, mode) {
                    (1, _) => (
                        Space::MeetingPlace,
                        Detail::PlayMinor {
                            card_id: "B026".into(),
                        },
                        Space::ClayPit,
                    ),
                    (2, 3 | 4) => (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "D088".into(),
                        },
                        Space::Forest,
                    ),
                    (3, 3 | 4) => (Space::Farmland, Detail::Plow { cell: 2 }, Space::ReedBank),
                    (2, _) => (Space::ClayPit, Detail::None, Space::Forest),
                    (3, 0) => (Space::Forest, Detail::None, Space::ReedBank),
                    (3, 1) => (Space::Farmland, Detail::Plow { cell: 2 }, Space::GrainSeeds),
                    (3, _) => (
                        Space::MajorImprovement,
                        Detail::Buy {
                            improvement: Improvement::Fireplace2,
                            instant_bake: 0,
                        },
                        Space::GrainSeeds,
                    ),
                    _ => unreachable!(),
                };
                work(&mut game, 0, first, first_detail);
                work(&mut game, 1, Space::Fishing, Detail::None);
                work(&mut game, 0, second, Detail::None);
                let other_last = if round == 1 && mode == 4 {
                    Space::Forest
                } else {
                    Space::DayLaborer
                };
                work(&mut game, 1, other_last, Detail::None);
            }
            assert_eq!(game.public.round, 4);
            let mut session = Session::new(game.config.clone()).unwrap();
            session.game = game;
            assert_eq!(session.view()["b026_fence_only"], true);
            let before = session.game.public.players[0].clone();
            if mode >= 3 {
                use crate::model::{CostSubstitutionEntry, CostSubstitutionPlan, Good};
                let detail = Detail::AgrarianFences {
                    pastures: vec![vec![6]],
                    occupancy: None,
                    plantings: vec![],
                    baking: vec![],
                    fence_first: true,
                };
                assert_eq!(before.supply.grain, 1);
                assert_eq!(before.supply.wood, if mode == 4 { 3 } else { 6 });
                let exact = |amount| Detail::WithCostSubstitution {
                    detail: Box::new(detail.clone()),
                    plan: CostSubstitutionPlan::new(if amount == 0 {
                        vec![]
                    } else {
                        vec![CostSubstitutionEntry {
                            material_from: Good::Wood,
                            material_to: Good::Grain,
                            amount,
                        }]
                    }),
                };
                let saved = session.export_save().unwrap();
                for (selection, payable, grain) in [
                    (detail.clone(), true, u32::from(mode == 4)),
                    (exact(0), mode == 3, 0),
                    (exact(1), true, 1),
                    (exact(2), false, 0),
                ] {
                    let mut branch = session.clone();
                    let response = branch.play(&json!({
                        "space": Space::GrainUtilization,
                        "detail": selection,
                    }));
                    assert_eq!(response.is_ok(), payable, "{response:?}");
                    if !payable {
                        assert_eq!(branch.export_save().unwrap(), saved);
                        continue;
                    }
                    let player = &branch.game.public.players[0];
                    assert_eq!(player.supply.grain, before.supply.grain - grain);
                    assert_eq!(player.supply.wood, before.supply.wood - (4 - grain));
                    assert_eq!(player.pastures.len(), 1);
                    assert_eq!(branch.game.public.used_by_player[0].len(), 1);
                    assert!(branch.game.public.used_by_player[0].contains(&Space::GrainUtilization));
                    let replay = Game::replay_with_setup_and_start_player(
                        branch.game.config.clone(),
                        set.clone(),
                        Some(hands.clone()),
                        Some(0),
                        &branch.game.log.events,
                    )
                    .unwrap();
                    let state = branch.game.public.clone();
                    assert_eq!(replay.public, state);
                    let save = branch.export_save().unwrap();
                    branch.import_save(&save).unwrap();
                    assert_eq!(branch.game.public, state);
                }
                continue;
            }
            assert!(before.supply.wood >= 4);
            assert_eq!(before.supply.grain, u32::from(mode != 0));
            let saved = session.export_save().unwrap();
            let plantings = if mode == 1 {
                vec![crate::engine::Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }]
            } else {
                vec![]
            };
            let baking = if mode == 2 {
                vec![BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                }]
            } else {
                vec![]
            };
            let action = |cell, fence_first| Detail::AgrarianFences {
                pastures: vec![vec![cell]],
                occupancy: None,
                plantings: plantings.clone(),
                baking: baking.clone(),
                fence_first,
            };
            for fence_first in [false, true] {
                let mut branch = session.clone();
                assert!(branch
                    .play(&json!({"space":Space::GrainUtilization,"detail":action(0,fence_first)}))
                    .is_err());
                assert_eq!(branch.export_save().unwrap(), saved);
                branch
                    .play(&json!({"space":Space::GrainUtilization,"detail":action(6,fence_first)}))
                    .unwrap();
                let p = &branch.game.public.players[0];
                assert_eq!(p.supply.wood, before.supply.wood - 4);
                assert_eq!(p.supply.grain, 0);
                assert_eq!(
                    p.supply.food,
                    before.supply.food + if mode == 2 { 2 } else { 0 }
                );
                assert_eq!(p.pastures.len(), 1);
                assert_eq!(branch.game.public.used_by_player[0].len(), 1);
                assert!(branch.game.public.used_by_player[0].contains(&Space::GrainUtilization));
                assert!(!branch.game.public.used_by_player[0].contains(&Space::Fencing));
                assert_eq!(
                    matches!(
                        p.farm[2].tile,
                        Tile::Field {
                            crop: Some(Crop::Grain),
                            ..
                        }
                    ),
                    mode == 1
                );
                let result = branch.game.public.clone();
                let save = branch.export_save().unwrap();
                branch.import_save(&save).unwrap();
                assert_eq!(branch.game.public, result);
                let replay = Game::replay_with_setup_and_start_player(
                    branch.game.config.clone(),
                    set.clone(),
                    Some(hands.clone()),
                    Some(0),
                    &branch.game.log.events,
                )
                .unwrap();
                assert_eq!(replay.public, result);
            }
            if mode != 0 {
                session
                    .play(&json!({"space":Space::GrainUtilization,"detail":
                    Detail::SowDetailed { plantings, baking }}))
                    .unwrap();
                assert_eq!(
                    session.game.public.players[0].supply.wood,
                    before.supply.wood
                );
                assert!(session.game.public.players[0].pastures.is_empty());
            }
        }
    }

    #[test]
    fn b026_final_worker_fences_then_a073_sows_before_manual_harvest() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::model::{Crop, RoundCard, Tile};

        let cards = card_set_for_game(2, true);
        let featured = ["B026", "A073"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 && kind == CardKind::MinorImprovement {
                    2
                } else {
                    0
                };
                hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .expect("ordinary deal");
                let mut opening = game.public.revealed.clone();
                opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
                (opening[..2].contains(&RoundCard::Fencing)
                    && opening.contains(&RoundCard::MajorImprovement))
                .then_some(game)
            })
            .expect("Fencing by round two and Major Improvement by round three");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(
                game.legal_spaces().contains(&space),
                "unavailable {space:?}"
            );
            game.apply(Action { space, detail }).unwrap();
        };
        let minor = |card_id: &str| Detail::PlayMinor {
            card_id: card_id.into(),
        };
        for round in 1..=3 {
            let (first, first_detail, second, second_detail) = match round {
                1 => (
                    Space::MeetingPlace,
                    minor("B026"),
                    Space::Farmland,
                    Detail::Plow { cell: 2 },
                ),
                2 => (
                    Space::Forest,
                    Detail::None,
                    Space::Fencing,
                    Detail::Fence {
                        pastures: vec![vec![6]],
                    },
                ),
                _ => (
                    Space::MajorImprovement,
                    minor("A073"),
                    Space::GrainSeeds,
                    Detail::None,
                ),
            };
            work(&mut game, 0, first, first_detail);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, second, second_detail);
            let last = if round == 3 {
                Space::MeetingPlace
            } else {
                Space::ClayPit
            };
            work(&mut game, 1, last, Detail::None);
        }
        assert_eq!(game.public.round, 4);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.active_player, 0);
        assert!(game.will_harvest_after_work());
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let before = session.game.public.clone();
        let pastures = vec![vec![6], vec![7, 8]];
        let detail = Detail::AgrarianFences {
            pastures,
            occupancy: None,
            plantings: vec![],
            baking: vec![],
            fence_first: true,
        };
        session
            .play(&json!({"space":Space::GrainUtilization,"detail":detail}))
            .unwrap();
        let view = session.view();
        assert_eq!(
            view["decision"]["type"], "a073_sow",
            "actual fence result must trigger A073 once"
        );
        assert!(view["harvest"].is_null());
        let id = view["decision"]["decision_id"].as_u64().unwrap();
        for accepted in [false, true] {
            let mut branch = session.clone();
            let plantings = if accepted {
                json!([{"cell":2,"crop":"grain"}])
            } else {
                Value::Null
            };
            branch
                .resolve_decision(&json!({"decision_id":id,"plantings":plantings}))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("A073 should continue to ordinary manual feeding");
            };
            let projected = work.preview(&branch.game, None).unwrap();
            assert_eq!(
                branch.game.public, before,
                "quote must not pay or place a worker"
            );
            let owner = &projected.players[0];
            let placements = &projected.used_by_player[0];
            assert_eq!(placements.len(), 2);
            assert!(placements.contains(&Space::Forest));
            assert!(placements.contains(&Space::GrainUtilization));
            assert!(!placements.contains(&Space::Fencing));
            assert_eq!(owner.pastures.len(), 2);
            let new_fences = owner.fences.len() - before.players[0].fences.len();
            assert!(new_fences > 0);
            assert_eq!(
                owner.supply.wood,
                before.players[0].supply.wood - new_fences as u32
            );
            assert_eq!(
                owner.farm[2].tile,
                if accepted {
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 2,
                    }
                } else {
                    Tile::Field {
                        crop: None,
                        remaining: 0,
                    }
                },
            );
            branch
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding follows feeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(replay.public, branch.game.public);
        }
    }

    #[test]
    fn a003_web_owner_chooses_three_and_reloads_the_fixed_draw_before_play_or_decline() {
        use crate::cards::{card_set_for_game, CardEffect, CardKind};

        let cards = card_set_for_game(2, true);
        let trio: Vec<_> = cards
            .definitions
            .iter()
            .filter(|card| {
                card.kind == CardKind::Occupation
                    && card.cost.is_empty()
                    && card.effects.iter().all(|effect| {
                        matches!(
                            effect,
                            CardEffect::OnPlayGain {
                                good: Good::Grain | Good::Clay | Good::Reed | Good::Stone,
                                ..
                            } | CardEffect::EndGameBonus { .. }
                        )
                    })
            })
            .take(3)
            .map(|card| card.id.clone())
            .collect();
        assert_eq!(
            trio.len(),
            3,
            "three simple real occupations in the standard pool"
        );
        let mut hands = vec![trio.clone(), vec![]];
        hands[0].push("A003".to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "A003" && !trio.contains(&card.id));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::Occupation) => 4,
                    (0, CardKind::MinorImprovement) => 6,
                    _ => 7,
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3,
                additional_action_space_enabled: false,
            },
            cards.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        for space in [Space::Forest, Space::ClayPit] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let before = session.game.public.clone();
        session
            .play(&json!({"space":Space::MeetingPlace,
            "detail":Detail::PlayMinor{card_id:"A003".into()}}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "a003_select");
        assert_eq!(offer["count"], 3);
        assert_eq!(offer["eligible"].as_array().unwrap().len(), 7);
        let save = session.export_save().unwrap();
        session.import_save(&save).unwrap();
        assert_eq!(session.view()["decision"], offer);
        assert!(session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],
            "paper_knife":{"answer":"select","cards":[trio[0],trio[0],trio[2]]}}))
            .is_err());
        assert_eq!(session.export_save().unwrap(), save);
        session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],
            "paper_knife":{"answer":"select","cards":trio}}))
            .unwrap();
        let draw = session.view()["decision"].clone();
        assert_eq!(draw["type"], "a003_drawn");
        assert_eq!(draw["may_play"], true);
        let chosen = draw["card"].as_str().unwrap();
        assert!(trio.iter().any(|id| id == chosen));
        let drawn_save = session.export_save().unwrap();
        for play in [false, true] {
            let mut branch = session.clone();
            branch.import_save(&drawn_save).unwrap();
            assert_eq!(branch.view()["decision"], draw);
            assert!(branch
                .resolve_decision(&json!({"decision_id":offer["decision_id"],
                "paper_knife":{"answer":"play","play":play}}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), drawn_save);
            branch
                .resolve_decision(&json!({"decision_id":draw["decision_id"],
                "paper_knife":{"answer":"play","play":play}}))
                .unwrap();
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.supply.wood, before.players[0].supply.wood - 1);
            assert_eq!(owner.supply.food, before.players[0].supply.food);
            assert_eq!(owner.played_cards.iter().any(|id| id == chosen), play);
            assert_eq!(
                branch.game.cards.hands[0].iter().any(|id| id == chosen),
                !play
            );
            assert!(branch.game.cards.hands[1].iter().any(|id| id == "A003"));
            assert!(!branch.game.cards.hands[1].iter().any(|id| id == chosen));
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
            assert_eq!(replay.cards.hands, branch.game.cards.hands);
        }
    }

    #[test]
    fn a003_final_worker_draw_restores_real_special_occupations_and_manual_harvest() {
        use crate::cards::{card_set_for_game, CardKind};

        let cards = card_set_for_game(2, true);
        let named = ["A111", "E145", "E139", "C120", "E157", "A117", "E104"];
        let mut hands = vec![named.map(str::to_owned).to_vec(), vec![]];
        hands[0].push("A003".into());
        hands[1].push("A121".into());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = cards.definitions.iter().filter(|card| {
                card.kind == kind
                    && card.id != "A003"
                    && card.id != "A121"
                    && !named.contains(&card.id.as_str())
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::Occupation) => 7 - named.len(),
                    (1, CardKind::Occupation) => 6,
                    (0, CardKind::MinorImprovement) => 6,
                    _ => 7,
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let work = |game: &mut Game, seat, space| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        };
        let mut staged_by_seed: std::collections::HashMap<u64, Session> = Default::default();
        for desired in named {
            let trio: Vec<_> = std::iter::once(desired)
                .chain(named.into_iter().filter(|id| *id != desired))
                .take(3)
                .map(str::to_owned)
                .collect();
            let matching_seed = (1..=64)
                .find(|&seed| {
                    let base = staged_by_seed.entry(seed).or_insert_with(|| {
                        let mut game = Game::with_cards_and_hands_with_start_player(
                            Config {
                                players: 2,
                                seed,
                                additional_action_space_enabled: false,
                            },
                            cards.clone(),
                            hands.clone(),
                            0,
                        )
                        .unwrap();
                        for round in 1..=3 {
                            assert_eq!(game.public.round, round);
                            work(&mut game, 0, Space::Forest);
                            if round == 1 {
                                assert_eq!(game.public.active_player, 1);
                                game.apply(Action {
                                    space: Space::Lessons,
                                    detail: Detail::PlayOccupation {
                                        card_id: "A121".into(),
                                    },
                                })
                                .unwrap();
                            } else {
                                work(&mut game, 1, Space::ClayPit);
                            }
                            work(
                                &mut game,
                                0,
                                if round == 2 {
                                    Space::ReedBank
                                } else {
                                    Space::DayLaborer
                                },
                            );
                            work(
                                &mut game,
                                1,
                                if round == 3 {
                                    Space::MeetingPlace
                                } else {
                                    Space::Fishing
                                },
                            );
                        }
                        assert_eq!(game.public.round, 4);
                        work(&mut game, 1, Space::ClayPit);
                        work(&mut game, 0, Space::Forest);
                        work(&mut game, 1, Space::Fishing);
                        assert!(game.will_harvest_after_work());
                        let mut session = Session::new(game.config.clone()).unwrap();
                        session.game = game;
                        session
                            .play(&json!({"space":Space::MeetingPlace,
                        "detail":Detail::PlayMinor{card_id:"A003".into()}}))
                            .unwrap();
                        session
                    });
                    let mut probe = base.clone();
                    let first = probe.view()["decision"].clone();
                    assert_eq!(first["type"], "a003_select");
                    probe
                        .resolve_decision(&json!({"decision_id":first["decision_id"],
                    "paper_knife":{"answer":"select","cards":trio}}))
                        .unwrap();
                    probe.view()["decision"]["card"] == desired
                })
                .expect("a seed whose genuine draw picks the requested card");
            let mut session = staged_by_seed[&matching_seed].clone();
            let first = session.view()["decision"].clone();
            assert_eq!(first["type"], "a003_select");
            let saved_select = session.export_save().unwrap();
            session.import_save(&saved_select).unwrap();
            let current = session.view()["decision"].clone();
            assert_eq!(current["eligible"], first["eligible"]);
            session
                .resolve_decision(&json!({"decision_id":current["decision_id"],
            "paper_knife":{"answer":"select","cards":trio}}))
                .unwrap();
            let drawn = session.view()["decision"].clone();
            assert_eq!(drawn["card"], desired);
            let saved = session.export_save().unwrap();
            assert_eq!(drawn["may_play"], true);
            let mut corrupt = saved.clone();
            corrupt["paper_knife"]["decision"]["id"] = json!(0);
            assert!(session.import_save(&corrupt).is_err());
            session.import_save(&saved).unwrap();
            let resumed = session.view()["decision"].clone();
            assert_eq!(resumed["card"], desired);
            assert_eq!(resumed["options"], drawn["options"]);
            let pick = |option: &Value| match desired {
                "E145" => option["good"] == "reed",
                "E139" => option["round"] == 9,
                _ => option["kind"] == "plain",
            };
            let index = resumed["options"]
                .as_array()
                .unwrap()
                .iter()
                .position(pick)
                .unwrap();
            let before = session.game.public.players[0].clone();
            let Some(PendingHarvest::PostWorkSequence { game: paid, .. }) = &session.pending else {
                panic!("the suspended Paper Knife purchase must remain staged");
            };
            let wood_after_paying_for_knife = paid.public.players[0].supply.wood;
            assert_eq!(wood_after_paying_for_knife + 1, before.supply.wood);
            session.resolve_decision(&json!({
                "decision_id":resumed["decision_id"],"paper_knife":{"answer":"play","play":true,"option":index},
            })).unwrap();
            let Some(PendingHarvest::Feeding(work)) = &session.pending else {
                panic!("Paper Knife must lead to the usual manual feeding");
            };
            let preview = work.preview(&session.game, None).unwrap();
            let owner = &preview.players[0];
            assert!(owner.played_cards.iter().any(|id| id == desired));
            match desired {
                "E145" => assert_eq!(owner.supply.reed, before.supply.reed * 2),
                "E139" => assert!(owner.round_space_deliveries[&9].iter().any(|delivery| {
                    delivery.card_id == "E139"
                        && delivery.payload
                            == (crate::model::RoundSpacePayload::Good {
                                good: Good::Food,
                                amount: 5,
                            })
                })),
                "E157" => assert_eq!(owner.supply.food, before.supply.food + 1),
                "A117" => {
                    assert_eq!(owner.supply.wood, wood_after_paying_for_knife + 1);
                    assert!(!owner.played_cards.iter().any(|id| id == "A003"));
                }
                "E104" => {
                    let deliveries = &owner.round_space_deliveries[&11];
                    assert_eq!(deliveries.len(), 1);
                    assert_eq!(deliveries[0].card_id, "E104");
                    assert_eq!(
                        deliveries[0].payload,
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Vegetable,
                            amount: 3,
                        }
                    );
                }
                "C120" => {
                    assert_eq!(owner.supply.food, before.supply.food - 1);
                    assert_eq!(preview.card_accumulations[&0]["C120"][&Good::Clay], 8);
                }
                _ => {}
            }
            session
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
                panic!("manual breeding must follow feeding");
            };
            let fed = work.preview(&session.game, Some(feeding)).unwrap();
            session
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(session.game.public.round, 5);
            assert!(session.game.cards.hands[1].iter().any(|id| id == "A003"));
            assert!(!session.game.cards.hands[1].iter().any(|id| id == desired));
            if desired == "A111" {
                assert_eq!(session.game.public.active_player, 0);
                session
                    .play(&json!({"space":Space::FarmExpansion,
                    "detail":Detail::Build{rooms:vec![1],stables:vec![]}}))
                    .unwrap();
                for round in 6..=9 {
                    assert!(
                        session.game.public.players[0].round_space_deliveries[&round]
                            .iter()
                            .any(|delivery| delivery.card_id == "A111")
                    );
                }
            }
            let text = session.export_save().unwrap();
            session.import_save(&text).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                session.game.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &session.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, session.game.public);
            assert_eq!(replay.cards.hands, session.game.cards.hands);
        }
    }

    fn a095_r4_fishing_fixture(owner: usize) -> (Game, crate::cards::CardSet, Vec<Vec<String>>) {
        use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};

        let mut definitions: Vec<_> = crate::cards::verified_band_a_cards()
            .into_iter()
            .filter(|card| matches!(card.id.as_str(), "A003" | "A095"))
            .collect();
        let mut hands = vec![Vec::new(), Vec::new()];
        hands[owner] = vec!["A095".into(), "A003".into()];
        if owner != 0 {
            definitions.push(
                crate::cards::verified_band_e_cards()
                    .into_iter()
                    .find(|card| card.id == "E122")
                    .unwrap(),
            );
            hands[owner].push("E122".into());
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == owner)
                    + usize::from(seat == owner && owner != 0 && kind == CardKind::Occupation);
                for index in 0..7 - reserved {
                    let id = format!("A095_WEB_{}_{seat}_{index}", kind as u8);
                    hand.push(id.clone());
                    definitions.push(CardDefinition {
                        id,
                        kind,
                        use_limit: None,
                        points: 0,
                        cost: Vec::new(),
                        effects: Vec::new(),
                        post_play: PostPlayDestination::PlayedArea,
                    });
                }
            }
        }
        let cards = CardSet { definitions };
        let config = Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            cards.clone(),
            hands.clone(),
            owner,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A095".into(),
            },
        })
        .unwrap();
        for space in [
            Space::GrainSeeds,
            Space::Forest,
            Space::ClayPit, // R1
            Space::DayLaborer,
            Space::Fishing,
            Space::ReedBank,
            Space::ClayPit, // R2
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
            Space::MeetingPlace, // R3
            Space::Forest,
            Space::ReedBank,
            Space::ClayPit, // R4, seat 0 still has the last worker
        ] {
            let e122 = owner != 0
                && game.public.round == 3
                && game.public.active_player == owner
                && space == Space::Forest;
            game.apply(Action {
                space: if e122 { Space::Lessons } else { space },
                detail: if e122 {
                    Detail::PlayOccupation {
                        card_id: "E122".into(),
                    }
                } else {
                    Detail::None
                },
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, owner);
        assert!(game.will_harvest_after_work());
        (game, cards, hands)
    }

    #[test]
    fn a095_final_fishing_offers_paper_knife_before_ordinary_feeding_and_reloads() {
        let (game, cards, hands) = a095_r4_fishing_fixture(0);
        let config = game.config.clone();
        let stock = game.public.players[0].supply.clone();
        let fishing = game.public.accumulations[&Space::Fishing];
        let mut session = Session::new(config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space": Space::Fishing, "detail": Detail::None}))
            .unwrap();
        let first = session.view()["decision"].clone();
        assert_eq!(first["type"], "a003_granted_purchase");
        assert_eq!(first["declinable"], false);
        let index = first["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| option["card_id"] == "A003")
            .unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":first["decision_id"],"option":null}))
            .is_err());
        session
            .resolve_decision(&json!({"decision_id":first["decision_id"],"option":index}))
            .unwrap();
        let select = session.view()["decision"].clone();
        assert_eq!(select["type"], "a003_select");
        assert_ne!(select["decision_id"], first["decision_id"]);
        let selected: Vec<_> = select["eligible"]
            .as_array()
            .unwrap()
            .iter()
            .take(3)
            .cloned()
            .collect();
        session
            .resolve_decision(&json!({"decision_id":select["decision_id"],
            "paper_knife":{"answer":"select","cards": selected}}))
            .unwrap();
        let drawn = session.view()["decision"].clone();
        assert_eq!(drawn["type"], "a003_drawn");
        assert!(selected.contains(&drawn["card"]));
        let save = session.export_save().unwrap();
        session.import_save(&save).unwrap();
        let restored = session.view()["decision"].clone();
        assert_eq!(restored["card"], drawn["card"]);
        session
            .resolve_decision(&json!({"decision_id":restored["decision_id"],
            "paper_knife":{"answer":"play","play":false}}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("granted Paper Knife must lead to manual feeding");
        };
        let preview = work.preview(&session.game, None).unwrap();
        assert_eq!(preview.players[0].supply.wood, stock.wood - 1);
        assert_eq!(preview.players[0].supply.food, stock.food + fishing);
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual feeding must lead to ordinary breeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config,
            cards,
            Some(hands),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
        assert_eq!(replay.cards.hands, session.game.cards.hands);
        assert!(session.game.cards.hands[1].iter().any(|id| id == "A003"));
    }

    #[test]
    fn cpu_final_fishing_completes_paper_knife_and_cottar_without_stranding_harvest() {
        let (game, cards, hands) = a095_r4_fishing_fixture(1);
        let config = game.config.clone();
        let wood_before = game.public.players[1].supply.wood;
        let action = Action {
            space: Space::Fishing,
            detail: Detail::None,
        };
        let mut probe = game.clone();
        let Transition::Paused(pending) = probe.apply_with_decisions(action.clone()).unwrap()
        else {
            panic!("CPU must reach a real Angler offer");
        };
        assert!(probe.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == "E122"));
        assert!(
            matches!(&pending.kind, PendingKind::MajorOrMinorImprovementAction { options, .. }
            if matches!(options.first(), Some(crate::pending::MajorOrMinorOption::Minor {card_id, ..}) if card_id == "A003"))
        );
        let mut session = Session::new(config.clone()).unwrap();
        session.game = game;
        session.queue_or_apply(action).unwrap();
        assert!(matches!(
            session.pending,
            Some(PendingHarvest::Feeding(
                HarvestWork::PostWorkSequence { .. }
            ))
        ));
        assert!(session.export_save().is_err());
        assert!(session.game.pending().is_none());
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("CPU Paper Knife must finish the feeding projection");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_ne!(session.game.public.round, 4);
        assert!(session.game.pending().is_none());
        assert!(session.game.cards.hands[0]
            .iter()
            .any(|card| card == "A003"));
        assert_eq!(session.game.public.players[1].supply.wood, wood_before);
        assert!(session.game.log.events.iter().any(|event| {
            let answer = &event.payload["PendingResolution"]["resolution"];
            event.kind == "pending_resolution"
                && event.player == Some(1)
                && answer["kind"] == "choose_gain"
                && answer["chosen"]["good"] == "wood"
        }));
        let replay = Game::replay_with_setup_and_start_player(
            config,
            cards,
            Some(hands),
            Some(1),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
        assert_eq!(replay.cards.hands, session.game.cards.hands);
        let save = session.export_save().unwrap();
        session.import_save(&save).unwrap();
        assert_eq!(replay.public, session.game.public);
    }

    #[test]
    fn a095_paper_knife_and_harpooner_complete_in_both_fishing_trigger_orders() {
        use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};

        let mut definitions: Vec<_> = crate::cards::verified_band_a_cards()
            .into_iter()
            .filter(|card| matches!(card.id.as_str(), "A003" | "A095" | "A138"))
            .collect();
        let mut hands = vec![
            vec!["A095".into(), "A138".into(), "A003".into()],
            Vec::new(),
            Vec::new(),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    1 + usize::from(kind == CardKind::Occupation)
                } else {
                    0
                };
                for index in 0..7 - reserved {
                    let id = format!("A095_ORDER_{}_{seat}_{index}", kind as u8);
                    hand.push(id.clone());
                    definitions.push(CardDefinition {
                        id,
                        kind,
                        use_limit: None,
                        points: 0,
                        cost: Vec::new(),
                        effects: Vec::new(),
                        post_play: PostPlayDestination::PlayedArea,
                    });
                }
            }
        }
        let cards = CardSet { definitions };
        let config = Config {
            players: 3,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            cards.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
        for (space, detail) in [
            (Space::Lessons, occupation("A095")),
            (Space::MeetingPlace, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::ClayPit, Detail::None), // R1; seat 1 starts next
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Lessons, occupation("A138")),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Forest, Detail::None), // R2
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::GrainSeeds, Detail::None), // R3
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None), // R4; owner is last
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, 0);
        assert!(game.will_harvest_after_work());
        let wood_before = game.public.players[0].supply.wood;
        let mut before = Session::new(config.clone()).unwrap();
        before.game = game;
        before
            .play(&json!({"space":Space::Fishing,"detail":Detail::None}))
            .unwrap();
        let order = before.view()["decision"].clone();
        assert_eq!(order["type"], "a003_grant_order");
        let triggers = order["cards"].as_array().unwrap();
        let a095 = triggers.iter().position(|id| id == "A095").unwrap();
        let a138 = triggers.iter().position(|id| id == "A138").unwrap();
        for proposed in [[a095, a138], [a138, a095]] {
            let mut session = before.clone();
            session
                .resolve_decision(&json!({"decision_id":order["decision_id"],"order":proposed}))
                .unwrap();
            let choose = session.view()["decision"].clone();
            assert_eq!(choose["type"], "a003_granted_purchase");
            let index = choose["options"]
                .as_array()
                .unwrap()
                .iter()
                .position(|option| option["card_id"] == "A003")
                .unwrap();
            session
                .resolve_decision(&json!({"decision_id":choose["decision_id"],"option":index}))
                .unwrap();
            let select = session.view()["decision"].clone();
            assert_eq!(select["type"], "a003_select");
            let selected: Vec<_> = select["eligible"]
                .as_array()
                .unwrap()
                .iter()
                .take(3)
                .cloned()
                .collect();
            session
                .resolve_decision(&json!({"decision_id":select["decision_id"],
                "paper_knife":{"answer":"select","cards":selected}}))
                .unwrap();
            let saved = session.export_save().unwrap();
            session.import_save(&saved).unwrap();
            let draw = session.view()["decision"].clone();
            assert_eq!(draw["type"], "a003_drawn");
            session
                .resolve_decision(&json!({"decision_id":draw["decision_id"],
                "paper_knife":{"answer":"play","play":false}}))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &session.pending else {
                panic!("both trigger orders must reach manual feeding");
            };
            let projected = work.preview(&session.game, None).unwrap();
            assert_eq!(projected.players[0].supply.wood, wood_before - 1);
            session
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
                panic!("the accepted feeding must lead to ordinary breeding");
            };
            let fed = work.preview(&session.game, Some(feeding)).unwrap();
            session
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(session.game.public.round, 5);
            assert!(session.game.pending().is_none());
            assert!(session.game.cards.hands[1]
                .iter()
                .any(|card| card == "A003"));
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &session.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, session.game.public);
        }
    }

    #[test]
    fn e013_web_renovation_order_and_optional_b016_survive_ordinary_save_replay() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::model::{House, RoundCard};

        let cards = card_set_for_game(4, true);
        let ids = ["D081", "B016", "E013", "D111", "B055"];
        let mut hands = vec![
            ids.map(str::to_owned).to_vec(),
            vec!["D163".to_owned()],
            vec![],
            vec![],
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = cards.definitions.iter().filter(|card| {
                card.kind == kind && !ids.contains(&card.id.as_str()) && card.id != "D163"
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::MinorImprovement) => 3,
                    (0 | 1, CardKind::Occupation) => 6,
                    _ => 7,
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment))
                    .then_some(game)
            })
            .unwrap();
        let other_spaces = [
            Space::ClayPit,
            Space::Fishing,
            Space::ReedBank,
            Space::Copse,
            Space::Grove,
            Space::DayLaborer,
        ];
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.available_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=4 {
            assert_eq!(game.public.round, round);
            let (first, detail) = match round {
                1 => (Space::Forest, Detail::None),
                2 => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D111".into(),
                    },
                ),
                _ => (Space::ResourceMarket, Detail::None),
            };
            work(&mut game, 0, first, detail);
            for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
                if round == 1 && seat == 0 {
                    work(
                        &mut game,
                        1,
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "D163".into(),
                        },
                    );
                } else {
                    work(&mut game, seat + 1, space, Detail::None);
                }
            }
            if round == 4 {
                work(&mut game, 0, Space::Hollow, Detail::None);
            } else {
                work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: ids[usize::from(round) - 1].into(),
                    },
                );
            }
            for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].house, House::Wood);
        assert_eq!(game.public.players[0].supply.clay, 8);
        assert_eq!(game.public.players[0].supply.stone, 1);
        let free = FreeAction::CardAnytime {
            card_id: "E013".into(),
            effect_index: 0,
            payload: crate::engine::AnytimePayload::Simple,
        };
        assert!(!game.legal_anytime_actions(0).contains(&free));
        assert!(game.validate_free(0, &free).is_err());
        work(&mut game, 0, Space::ResourceMarket, Detail::None);
        for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        work(
            &mut game,
            0,
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );
        for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        assert_eq!(game.public.round, 6);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(
            game.public.players[0].supply.stone, 3,
            "D081 rewarded the ordinary first renovation"
        );
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B055".into(),
            },
        );
        for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        work(&mut game, 0, Space::Forest, Detail::None);
        for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.active_player, 0);
        let stock =
            |game: &Game| game.public.card_accumulations[&0]["B055"][&crate::model::Good::Food];
        assert_eq!(
            stock(&game),
            2,
            "Forest consumes one of the three B055 food"
        );
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        let before = session.game.public.clone();
        assert_eq!(before.players[0].supply.stone, 2);
        assert_eq!(
            before.players[1].supply.stone, 2,
            "D163 did not react to the first clay renovation"
        );
        assert_eq!(
            session.view()["free_action_hints"]["e013_renovation"],
            json!(free)
        );
        session.free(&json!({"action":free})).unwrap();
        let choice = session.view()["decision"].clone();
        assert_eq!(choice["type"], "e013_trigger_order");
        assert_eq!(
            session.game.public.players[1].supply.stone, 3,
            "D163 gets exactly one before the owner's prompt"
        );
        assert_eq!(session.game.public.players[0].house, House::Stone);
        assert_eq!(
            session.game.public.players[0].supply.stone,
            before.players[0].supply.stone - 2
        );
        assert_eq!(
            session.game.public.players[0].supply.reed,
            before.players[0].supply.reed
        );
        assert_eq!(session.game.public.workers_placed, before.workers_placed);
        assert_eq!(session.game.public.used, before.used);
        let saved = session.export_save().unwrap();
        let order_id = choice["decision_id"].as_u64().unwrap();
        let options = choice["cards"].as_array().unwrap();
        assert_eq!(options.len(), 4);
        let b016 = options.iter().position(|id| id == "B016").unwrap();
        let d081 = options.iter().position(|id| id == "D081").unwrap();
        let d111 = options.iter().position(|id| id == "D111").unwrap();
        let b055 = options.iter().position(|id| id == "B055").unwrap();
        let deliveries = |game: &Game, round| {
            game.public.players[0]
                .round_space_deliveries
                .get(&round)
                .map_or(0, |items| {
                    items.iter().filter(|item| item.card_id == "D111").count()
                })
        };
        for target in 8..=11 {
            assert_eq!(
                deliveries(&session.game, target),
                1,
                "first renovation's delivery"
            );
        }
        assert_eq!(deliveries(&session.game, 13), 0);
        for (order, place) in [
            (vec![b016, d081, d111, b055], true),
            (vec![b055, d111, d081, b016], false),
        ] {
            let mut branch = session.clone();
            branch.import_save(&saved).unwrap();
            assert_eq!(branch.view()["decision"], choice);
            assert!(branch
                .resolve_decision(&json!({"decision_id":order_id,"order":[b016,b016,d111,b055]}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), saved);
            let stable_first = order[0] == b016;
            branch
                .resolve_decision(&json!({"decision_id":order_id,"order":order}))
                .unwrap();
            let stable = branch.view()["decision"].clone();
            assert_eq!(stable["type"], "e013_renovation_stable");
            assert_eq!(
                branch.game.public.players[0].supply.stone,
                before.players[0].supply.stone - 2 + u32::from(!stable_first)
            );
            assert_eq!(
                deliveries(&branch.game, 8),
                if stable_first { 1 } else { 2 }
            );
            assert_eq!(
                deliveries(&branch.game, 13),
                if stable_first { 0 } else { 1 }
            );
            assert_eq!(stock(&branch.game), if stable_first { 2 } else { 3 });
            let cell = stable["cells"][0].as_u64().unwrap();
            let paused = branch.export_save().unwrap();
            branch.import_save(&paused).unwrap();
            assert_eq!(branch.view()["decision"], stable);
            assert_eq!(stock(&branch.game), if stable_first { 2 } else { 3 });
            assert_eq!(branch.game.public.players[1].supply.stone, 3);
            assert_eq!(
                deliveries(&branch.game, 8),
                if stable_first { 1 } else { 2 }
            );
            branch
                .resolve_decision(&json!({
                    "decision_id":stable["decision_id"],"stable_cell":place.then_some(cell),
                }))
                .unwrap();
            assert_eq!(
                branch.game.public.players[0].farm[cell as usize].stable,
                place
            );
            assert_eq!(
                branch.game.public.players[0].supply.wood,
                before.players[0].supply.wood
            );
            assert_eq!(
                branch.game.public.players[0].supply.stone,
                before.players[0].supply.stone - 1
            );
            assert_eq!(branch.game.public.workers_placed, before.workers_placed);
            assert_eq!(
                branch.game.public.players[1].supply.stone, 3,
                "resume cannot reward D163 again"
            );
            for target in 8..=11 {
                assert_eq!(
                    deliveries(&branch.game, target),
                    2,
                    "one delivery per renovation"
                );
            }
            assert_eq!(deliveries(&branch.game, 12), 1);
            assert_eq!(deliveries(&branch.game, 13), 1);
            assert_eq!(stock(&branch.game), 3, "B055 restocks in either order");
            assert!(!branch.game.legal_anytime_actions(0).contains(&free));
            let settled = branch.export_save().unwrap();
            branch.import_save(&settled).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
        }
    }

    fn c016_web_game(final_worker: bool) -> Session {
        use crate::cards::{verified_basic_card_set, CardKind};
        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions
            .push(crate::cards::per_card_generated::c016::card_definition());
        let mut hands = vec![vec!["C016".to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.id != "C016" && card.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
        let work = |game: &mut Game, seat: usize, space: Space, detail: Detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        if final_worker {
            work(&mut game, 0, Space::Forest, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
            work(&mut game, 0, Space::Forest, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::GrainSeeds, Detail::None);
            work(&mut game, 1, Space::MeetingPlace, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
            assert_eq!(game.public.round, 4);
        } else {
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.will_harvest_after_work(), final_worker);
        let mut session = Session::new(config).unwrap();
        session.game = game;
        session
    }

    #[test]
    fn c016_web_live_offer_can_decline_or_build_and_replay() {
        // The browser test requests these ordinary saves from `cargo test c016`;
        // without that opt-in the same test still verifies the Web engine paths.
        if let Some(dir) = std::env::var_os("AGRICOLA_C016_FIXTURE_DIR") {
            let dir = std::path::PathBuf::from(dir);
            for (name, final_worker) in [("normal", false), ("final", true)] {
                std::fs::write(
                    dir.join(format!("{name}.json")),
                    serde_json::to_vec(&c016_web_game(final_worker).export_save().unwrap())
                        .unwrap(),
                )
                .unwrap();
            }
        }
        for accepted in [false, true] {
            let mut session = c016_web_game(false);
            session.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor { card_id:"C016".into() }})).unwrap();
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "c016_fences");
            assert_eq!(offer["cancellable"], false);
            assert!(offer["hints"]["proposals"]
                .as_array()
                .unwrap()
                .iter()
                .any(|proposal| {
                    proposal["pastures"] == json!([[3]]) && proposal["cost_wood"] == 3
                }));
            let id = offer["decision_id"].as_u64().unwrap();
            assert!(session
                .resolve_decision(&json!({"decision_id":id+1,"detail":null}))
                .is_err());
            assert!(session
                .resolve_decision(&json!({"decision_id":id,"detail":Detail::None}))
                .is_err());
            assert_eq!(session.view()["decision"], offer);
            let saved = session.export_save().unwrap();
            session.import_save(&saved).unwrap();
            assert_eq!(session.view()["decision"], offer);
            let detail = if accepted {
                json!(Detail::Fence {
                    pastures: vec![vec![3]]
                })
            } else {
                Value::Null
            };
            session
                .resolve_decision(&json!({"decision_id":id,"detail":detail}))
                .unwrap();
            let player = &session.game.public.players[0];
            assert_eq!(player.fences.len(), if accepted { 4 } else { 0 });
            assert_eq!(player.supply.wood, if accepted { 0 } else { 3 });
            assert!(!player.free_field_fences_once);
            let replay = Game::replay_with_setup_and_start_player(
                session.game.config.clone(),
                session.game.card_set.as_ref().clone(),
                session.game.log.initial_hands.clone(),
                Some(0),
                &session.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, session.game.public);
        }
    }

    #[test]
    fn c016_web_final_worker_stages_fencing_before_manual_harvest() {
        let session = c016_web_game(true);
        let before = session.game.public.clone();
        let mut cancelled = session.clone();
        cancelled.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor { card_id:"C016".into() }})).unwrap();
        let offer = cancelled.view()["decision"].clone();
        assert_eq!(offer["type"], "c016_fences");
        assert_eq!(offer["cancellable"], true);
        assert!(cancelled.view()["harvest"].is_null());
        assert!(cancelled.export_save().is_err());
        let id = offer["decision_id"].as_u64().unwrap();
        cancelled
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .unwrap();
        assert_eq!(cancelled.game.public, before);
        assert!(cancelled.view()["decision"].is_null());
        for accepted in [false, true] {
            let mut branch = session.clone();
            branch.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor { card_id:"C016".into() }})).unwrap();
            let id = branch.view()["decision"]["decision_id"].as_u64().unwrap();
            let detail = if accepted {
                json!(Detail::Fence {
                    pastures: vec![vec![3]]
                })
            } else {
                Value::Null
            };
            branch
                .resolve_decision(&json!({"decision_id":id,"detail":detail}))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("manual feeding must follow C016");
            };
            let preview = work.preview(&branch.game, None).unwrap();
            assert_eq!(
                preview.players[0].fences.len(),
                if accepted { 4 } else { 0 }
            );
            assert_eq!(branch.game.public, before);
            branch
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding follows feeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch.game.public.players[0].fences.len(),
                if accepted { 4 } else { 0 }
            );
            assert!(!branch.game.public.players[0].free_field_fences_once);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                branch.game.card_set.as_ref().clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
        }
    }

    fn a073_web_before_real_r4_fence(final_worker: bool) -> Session {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::model::RoundCard;

        let set = card_set_for_game(2, true);
        let mut hands = vec![vec!["A073".to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.id != "A073" && card.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let keep = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(pool.by_ref().take(7 - keep).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .expect("ordinary deal");
                let mut opening = game.public.revealed.clone();
                opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
                (opening[..2].contains(&RoundCard::Fencing)
                    && (!final_worker || opening.contains(&RoundCard::MajorImprovement)))
                .then_some(game)
            })
            .expect("Fencing available by R2");
        let work = |game: &mut Game, player: usize, space: Space, detail: Detail| {
            assert_eq!(game.public.active_player, player);
            assert!(game.available_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=3 {
            let (first, first_detail, second, second_detail) = match round {
                1 => (
                    Space::Forest,
                    Detail::None,
                    Space::Farmland,
                    Detail::Plow { cell: 2 },
                ),
                2 => (
                    Space::Forest,
                    Detail::None,
                    Space::Fencing,
                    Detail::Fence {
                        pastures: vec![vec![6]],
                    },
                ),
                _ => (
                    if final_worker {
                        Space::MajorImprovement
                    } else {
                        Space::MeetingPlace
                    },
                    Detail::PlayMinor {
                        card_id: "A073".into(),
                    },
                    Space::GrainSeeds,
                    Detail::None,
                ),
            };
            work(&mut game, 0, first, first_detail);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, second, second_detail);
            let last = if round == 3 && final_worker {
                Space::MeetingPlace
            } else {
                Space::ClayPit
            };
            work(&mut game, 1, last, Detail::None);
        }
        assert_eq!(game.public.round, 4);
        if final_worker {
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::Forest, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
        } else {
            work(&mut game, 0, Space::Forest, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.will_harvest_after_work(), final_worker);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::Fencing,"detail":
            Detail::Fence { pastures: vec![vec![6], vec![7, 8]] }}))
            .unwrap();
        session
    }

    #[test]
    fn a073_web_ratifies_a_real_fence_then_replays_sow_or_decline() {
        use crate::model::{Crop, Tile};
        let session = a073_web_before_real_r4_fence(false);
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "a073_sow");
        let id = offer["decision_id"].as_u64().unwrap();
        let live = session.export_save().unwrap();
        let mut restored = session.clone();
        restored.import_save(&live).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        assert!(restored
            .resolve_decision(&json!({"decision_id":id + 1,"plantings":null}))
            .is_err());
        let planting = json!({"cell":2,"crop":"grain"});
        assert!(restored
            .resolve_decision(&json!({
                "decision_id":id,"plantings":[planting.clone(), planting.clone()]
            }))
            .is_err());
        assert_eq!(restored.view()["decision"], offer);
        assert_eq!(restored.game.public, session.game.public);
        for accepted in [false, true] {
            let mut branch = restored.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"plantings":
                    if accepted { json!([planting.clone()]) } else { Value::Null }
                }))
                .unwrap();
            assert!(branch
                .game
                .log
                .events
                .iter()
                .any(|e| e.kind == "pending_resolution" && e.player == Some(0)));
            if matches!(branch.pending, Some(PendingHarvest::Feeding(_))) {
                branch
                    .harvest(&json!({"feeding": FeedingPlan::default()}))
                    .unwrap();
                let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                    panic!("manual breeding follows feeding");
                };
                let preview = work.preview(&branch.game, Some(feeding)).unwrap();
                let breeding = BreedingPlan::simple(&preview.players[0]);
                branch.harvest(&json!({"breeding": breeding})).unwrap();
            }
            let p = &branch.game.public.players[0];
            // CPU may complete R4; compare sowing itself, not the crop stack
            // before/after its next harvest.
            assert_eq!(
                matches!(
                    p.farm[2].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        ..
                    }
                ),
                accepted
            );
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                (*branch.game.card_set).clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
        }
    }

    fn e132_before_normal_harvest(target: u8, limited_grain: bool, with_d099: bool) -> Session {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::model::RoundCard;

        let cards = card_set_for_game(2, true);
        assert!(cards.definition("E132").is_some());
        let mut hands = vec![vec!["E132".to_owned()], Vec::new()];
        if with_d099 {
            hands[0].push("D099".to_owned());
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let count0 = if kind == CardKind::Occupation {
                if with_d099 {
                    5
                } else {
                    6
                }
            } else {
                7
            };
            let mut pool = cards
                .definitions
                .iter()
                .filter(|d| d.id != "E132" && (!with_d099 || d.id != "D099") && d.kind == kind);
            hands[0].extend(pool.by_ref().take(count0).map(|d| d.id.clone()));
            hands[1].extend(pool.by_ref().take(7).map(|d| d.id.clone()));
        }
        let mut game = (1..=64)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game.hidden_round_deck.iter().rev().nth(6) == Some(&RoundCard::VegetableSeeds))
                    .then_some(game)
            })
            .expect("a genuine R8 vegetable seeds reveal");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.available_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=target {
            assert_eq!(game.public.round, round);
            let first = match round {
                1 => Space::Lessons,
                2 if with_d099 => Space::Lessons,
                3 if with_d099 => Space::ClayPit,
                5..=7 if limited_grain => Space::ReedBank,
                2..=7 => Space::GrainSeeds,
                _ => Space::VegetableSeeds,
            };
            let detail = if round == 1 {
                Detail::PlayOccupation {
                    card_id: "E132".into(),
                }
            } else if round == 2 && with_d099 {
                Detail::PlayOccupation {
                    card_id: "D099".into(),
                }
            } else {
                Detail::None
            };
            work(&mut game, 0, first, detail);
            work(&mut game, 1, Space::Forest, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            if round == target {
                break;
            }
            work(&mut game, 1, Space::Fishing, Detail::None);
        }
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space: Space::Fishing,
            detail: Detail::None
        }));
        assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
        session
    }

    fn e132_finish_web_harvest(session: &mut Session, exchange: bool) {
        session
            .harvest(&json!({"feeding": FeedingPlan {
                e132_exchange: exchange, ..FeedingPlan::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding after the feeding decision");
        };
        let preview = work.preview(&session.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&preview.players[0]);
        session.harvest(&json!({"breeding": breeding})).unwrap();
    }

    #[test]
    fn e132_grain_and_vegetable_are_spent_once_per_harvest() {
        let initial = e132_before_normal_harvest(9, false, false);
        let mut kept = initial.clone();
        let mut swapped = initial.clone();
        e132_finish_web_harvest(&mut kept, false);
        e132_finish_web_harvest(&mut swapped, true);
        let (a, b) = (
            &kept.game.public.players[0].supply,
            &swapped.game.public.players[0].supply,
        );
        assert_eq!(
            (b.grain, b.vegetable, b.food),
            (a.grain - 1, a.vegetable - 1, a.food + 6)
        );
    }

    #[test]
    fn e132_final_harvest_spent_pair_cannot_score_and_other_pairs_are_optional() {
        let mut insufficient = e132_before_normal_harvest(14, true, false);
        e132_finish_web_harvest(&mut insufficient, true);
        assert_eq!(
            insufficient.view()["decision"]["maximum"],
            2,
            "the pair spent for food cannot be paid again during final scoring"
        );

        let mut initial = e132_before_normal_harvest(14, false, false);
        e132_finish_web_harvest(&mut initial, true);
        let view = initial.view()["decision"].clone();
        assert_eq!(view["source_card"], "E132");
        assert_eq!(view["maximum"], 3);
        let id = view["decision_id"].as_u64().unwrap();
        assert!(!initial.game.public.finished);
        let save = initial.export_save().unwrap();
        initial.import_save(&save).unwrap();
        assert_eq!(initial.view()["decision"], view);
        assert!(initial
            .resolve_decision(&json!({"decision_id":id,"count":4}))
            .is_err());
        assert!(initial
            .resolve_decision(&json!({"decision_id":id+1,"count":1}))
            .is_err());
        assert_eq!(initial.view()["decision"], view);
        let before = initial.game.public.players[0].clone();
        for count in 0..=3 {
            let mut branch = initial.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"count":count}))
                .unwrap();
            assert!(branch.game.public.finished);
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.supply.grain, before.supply.grain - count);
            assert_eq!(owner.supply.vegetable, before.supply.vegetable - count);
            assert_eq!(owner.bonus_points, before.bonus_points + count as i32 * 2);
            let score = crate::score::score_with_cards(
                crate::score::scoring_input_for_game_player(&branch.game, owner.id).unwrap(),
                &branch.game.card_set,
            );
            let mut paid = before.clone();
            paid.supply.grain -= count;
            paid.supply.vegetable -= count;
            let base = crate::score::score(&paid);
            assert_eq!(score.categories["grain"], base.categories["grain"]);
            assert_eq!(
                score.categories["vegetables"],
                base.categories["vegetables"]
            );
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                (*branch.game.card_set).clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
        }
    }

    #[test]
    fn a073_human_final_worker_can_sow_before_manual_feeding_and_breeding() {
        use crate::model::{Crop, Tile};
        let session = a073_web_before_real_r4_fence(true);
        let view = session.view();
        assert_eq!(view["decision"]["type"], "a073_sow");
        assert!(view["harvest"].is_null());
        assert!(session.export_save().is_err(), "the work is staged");
        let id = view["decision"]["decision_id"].as_u64().unwrap();
        let before = session.game.public.clone();
        let mut declined = session.clone();
        assert!(
            declined
                .resolve_decision(&json!({
                    "decision_id":id,"plantings":[{"cell":6,"crop":"grain"}],
                }))
                .is_err(),
            "a pasture is not a field"
        );
        assert_eq!(declined.game.public, before);
        assert_eq!(declined.view()["decision"], view["decision"]);

        for accepted in [false, true] {
            let mut branch = session.clone();
            let plantings = if accepted {
                json!([{"cell":2,"crop":"grain"}])
            } else {
                Value::Null
            };
            branch
                .resolve_decision(&json!({"decision_id":id,"plantings":plantings}))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("A073 must continue to manual feeding");
            };
            let preview = work.preview(&branch.game, None).unwrap();
            let expected = if accepted {
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 2,
                }
            } else {
                Tile::Field {
                    crop: None,
                    remaining: 0,
                }
            };
            assert_eq!(preview.players[0].farm[2].tile, expected);
            assert_eq!(
                branch.game.public, before,
                "feeding preview must not commit work"
            );
            branch
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding follows feeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(branch.game.public.players[0].farm[2].tile, expected);
            let score_state = branch.game.public.clone();
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(branch.game.public, score_state);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                (*branch.game.card_set).clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, score_state);
        }
    }

    fn e112_before_r4_web_harvest(second_occupation: Option<&str>, human_last: bool) -> Session {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::model::{Crop, RoundCard};

        let cards = card_set_for_game(2, true);
        let mut hands = vec![vec!["E112".to_owned()], Vec::new()];
        if let Some(occupation) = second_occupation {
            hands[0].push(occupation.to_owned());
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = cards.definitions.iter().filter(|d| {
                d.id != "E112" && second_occupation != Some(d.id.as_str()) && d.kind == kind
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                let size = if seat == 0 && kind == CardKind::Occupation {
                    if second_occupation.is_some() {
                        5
                    } else {
                        6
                    }
                } else {
                    7
                };
                hand.extend(pool.by_ref().take(size).map(|d| d.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                let early = game.public.revealed.contains(&RoundCard::GrainUtilization)
                    || game
                        .hidden_round_deck
                        .iter()
                        .rev()
                        .take(2)
                        .any(|c| *c == RoundCard::GrainUtilization);
                early.then_some(game)
            })
            .expect("a legal third-round sow space");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.available_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=3 {
            let (first, detail) = if round == 1 {
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "E112".into(),
                    },
                )
            } else {
                (Space::GrainSeeds, Detail::None)
            };
            work(&mut game, 0, first, detail);
            work(&mut game, 1, Space::Fishing, Detail::None);
            let (second, detail) = match round {
                1 | 2 => (Space::Farmland, Detail::Plow { cell: round + 1 }),
                _ => (
                    Space::GrainUtilization,
                    Detail::Sow {
                        plantings: [2, 3]
                            .into_iter()
                            .map(|cell| Plant {
                                cell,
                                crop: Crop::Grain,
                                extra: false,
                            })
                            .collect(),
                        bake: 0,
                    },
                ),
            };
            work(&mut game, 0, second, detail);
            let opponent_work = if round == 3 && human_last {
                Space::MeetingPlace
            } else {
                Space::Forest
            };
            work(&mut game, 1, opponent_work, Detail::None);
        }
        if human_last {
            assert!(
                second_occupation.is_none(),
                "two-card regressions use the CPU final worker"
            );
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::Forest, Detail::None);
            assert!(game.will_harvest_after_work());
            let mut session = Session::new(game.config.clone()).unwrap();
            session.game = game;
            session
                .play(&json!({"space":Space::ReedBank,"detail":Detail::None}))
                .unwrap();
            return session;
        }
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        if let Some(occupation) = second_occupation {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: occupation.into(),
                },
            );
        } else {
            work(&mut game, 0, Space::ReedBank, Detail::None);
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, 1);
        assert!(game.will_harvest_after_work());
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space: Space::Forest,
            detail: Detail::None
        }));
        session.bind_stage_id();
        session
    }

    #[test]
    fn e112_normal_web_only_fires_d126_for_fields_actually_harvested_and_replays() {
        use crate::model::{Crop, Tile};
        let mut session = e112_before_r4_web_harvest(Some("D126"), false);
        let stock_before = session.game.public.players[0].supply.clone();
        // The second Lessons action costs one food. This R4 harvest must
        // feed two adults with three food plus exactly one of the two grains.
        assert_eq!(stock_before.food, 3);
        let tokens_before =
            crate::card_stack::get_stack(&session.game.public.card_stacks, 0, "D126")
                .expect("playing D126 installs its seven-token stack");
        assert_eq!(tokens_before.len(), 7);
        assert!(
            crate::card_stack::get_stack(&session.game.public.card_stacks, 1, "D126").is_none()
        );
        assert_eq!(session.view()["harvest"]["e112_fields"], json!([2, 3]));
        assert!(session
            .harvest(&json!({"feeding": FeedingPlan {
                e112_leave_crop_fields: vec![2,2], ..FeedingPlan::default()
            }}))
            .is_err());
        assert_eq!(session.view()["harvest"]["e112_fields"], json!([2, 3]));

        for retained in [vec![], vec![2], vec![2, 3]] {
            let mut branch = session.clone();
            branch
                .harvest(&json!({"feeding": FeedingPlan {
                    e112_leave_crop_fields: retained.clone(),
                    ..FeedingPlan::default()
                }}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding after E112");
            };
            let preview = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding": BreedingPlan::simple(&preview.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            let owner = &branch.game.public.players[0];
            for cell in [2, 3] {
                let expected = if retained.contains(&cell) { 3 } else { 2 };
                assert_eq!(
                    owner.farm[cell].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: expected
                    }
                );
            }
            let actual_harvests = 2 - retained.len();
            let stack = crate::card_stack::get_stack(&branch.game.public.card_stacks, 0, "D126")
                .expect("the stack is not exhausted in this round");
            assert_eq!(stack.len(), 7 - actual_harvests);
            assert_eq!(owner.supply.grain, stock_before.grain + 2 - 1);
            assert_eq!(owner.supply.food, 0);
            assert_eq!(
                owner.supply.wood,
                stock_before.wood + u32::from(actual_harvests >= 1)
            );
            assert_eq!(
                owner.supply.clay,
                stock_before.clay + u32::from(actual_harvests == 2)
            );
            assert!(
                crate::card_stack::get_stack(&branch.game.public.card_stacks, 1, "D126").is_none()
            );
            let result = branch.game.public.clone();
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(branch.game.public, result);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                (*branch.game.card_set).clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, result);
        }
    }

    #[test]
    fn e112_retention_precedes_the_real_c098_choice_and_stays_frozen() {
        use crate::model::{Crop, Tile};
        let mut session = e112_before_r4_web_harvest(Some("C098"), false);
        let c098 = session.view()["decision"].clone();
        assert_eq!(c098["type"], "cube_cutter");
        assert_eq!(c098["source_card"], "C098");
        assert_eq!(c098["e112_fields"], json!([2, 3]));
        let id = c098["decision_id"].as_u64().unwrap();
        assert!(session
            .resolve_decision(&json!({
                "cube_cutter":true,"decision_id":id,"confirmed":true,"e112_leave_crop_fields":[2,2]
            }))
            .is_err());
        assert_eq!(session.view()["decision"], c098);
        for (confirmed, fields, remaining) in [(true, vec![2], 3), (false, vec![], 2)] {
            let mut branch = session.clone();
            branch.resolve_decision(&json!({
                "cube_cutter":true,"decision_id":id,"confirmed":confirmed,"e112_leave_crop_fields":fields
            })).unwrap();
            let feeding = branch.view()["harvest"].clone();
            assert_eq!(feeding["phase"], "feeding");
            let points = branch.game.public.players[0].bonus_points;
            branch
                .harvest(
                    &json!({"cube_cutter":true,"decision_id":feeding["decision_id"],
                "feeding":FeedingPlan::default()}),
                )
                .unwrap();
            let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
                panic!("manual breeding must follow C098");
            };
            let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
            branch.harvest(&json!({"cube_cutter":true,"decision_id":branch.view()["harvest"]["decision_id"],
                "breeding": plan})).unwrap();
            let p = &branch.game.public.players[0];
            assert_eq!(p.bonus_points, points + if confirmed { 1 } else { 0 });
            assert_eq!(
                p.farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining
                }
            );
            assert_eq!(
                p.farm[3].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 2
                }
            );
            let result = branch.game.public.clone();
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(branch.game.public, result);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                (*branch.game.card_set).clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, result);
        }
    }

    #[test]
    fn e112_human_final_worker_may_leave_grain_on_the_field() {
        use crate::model::{Crop, Tile};

        let mut session = e112_before_r4_web_harvest(None, true);
        assert_eq!(session.view()["harvest"]["e112_fields"], json!([2, 3]));
        assert_eq!(session.game.public.round, 4);
        session
            .harvest(&json!({"feeding": FeedingPlan {
                e112_leave_crop_fields: vec![3],
                ..FeedingPlan::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding must follow feeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding": BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        let owner = &session.game.public.players[0];
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        assert_eq!(
            owner.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        let saved = session.export_save().unwrap();
        let mut loaded = session.clone();
        loaded.import_save(&saved).unwrap();
        assert_eq!(loaded.game.public, session.game.public);
    }

    #[test]
    fn e132_and_d099_same_owner_get_distinct_ordered_final_harvest_offers() {
        let mut session = e132_before_normal_harvest(14, false, true);
        e132_finish_web_harvest(&mut session, true);
        let d099 = session.view()["decision"].clone();
        assert_eq!(
            d099["source_card"], "D099",
            "same-seat order is card ID order"
        );
        assert_eq!(d099["maximum"], 2);
        let d099_id = d099["decision_id"].as_u64().unwrap();
        let before = session.game.public.players[0].clone();
        assert!(before.supply.clay >= 2);
        for pay_clay in [false, true] {
            let mut branch = session.clone();
            let paused = branch.export_save().unwrap();
            branch.import_save(&paused).unwrap();
            assert_eq!(branch.view()["decision"], d099);
            branch
                .resolve_decision(
                    &json!({"decision_id":d099_id, "count":if pay_clay { 2 } else { 0 }}),
                )
                .unwrap();
            assert!(!branch.game.public.finished, "E132 is still pending");
            let e132 = branch.view()["decision"].clone();
            let id = e132["decision_id"].as_u64().unwrap();
            assert_ne!(id, d099_id);
            assert_eq!(e132["source_card"], "E132");
            assert_eq!(
                e132["maximum"],
                u32::min(before.supply.grain, before.supply.vegetable).min(3)
            );
            let midway = branch.game.public.players[0].clone();
            let clay = if pay_clay { 2 } else { 0 };
            assert_eq!(midway.supply.clay, before.supply.clay - clay);
            assert_eq!(midway.supply.grain, before.supply.grain);
            assert_eq!(midway.supply.vegetable, before.supply.vegetable);
            assert_eq!(midway.bonus_points, before.bonus_points + clay as i32);
            let paused = branch.export_save().unwrap();
            branch.import_save(&paused).unwrap();
            assert_eq!(branch.view()["decision"], e132);
            assert!(branch
                .resolve_decision(&json!({"decision_id":d099_id, "count":1}))
                .is_err());
            assert_eq!(branch.view()["decision"], e132);
            branch
                .resolve_decision(&json!({"decision_id":id,"count":2}))
                .unwrap();
            assert!(branch.game.public.finished);
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.supply.clay, midway.supply.clay);
            assert_eq!(owner.supply.grain, midway.supply.grain - 2);
            assert_eq!(owner.supply.vegetable, midway.supply.vegetable - 2);
            assert_eq!(owner.bonus_points, midway.bonus_points + 4);
            let final_score = standings_for_game(&branch.game).unwrap();
            let saved = branch.export_save().unwrap();
            branch.import_save(&saved).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                (*branch.game.card_set).clone(),
                branch.game.log.initial_hands.clone(),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
            assert_eq!(standings_for_game(&replay).unwrap(), final_score);
        }
    }

    fn play_simple(session: &mut Session, space: Space) {
        let detail = SimpleDetails
            .produce(&session.game.observation(0).unwrap(), space)
            .expect("test policy detail")
            .detail;
        session
            .play(&json!({"space": space, "detail": detail}))
            .unwrap();
        while let Some(pending) = session.pending.clone() {
            match pending {
                PendingHarvest::PaidPlow(_)
                | PendingHarvest::Furrows { .. }
                | PendingHarvest::Construction { .. }
                | PendingHarvest::WaresSalesmanHarvest { .. }
                | PendingHarvest::PostWorkSequence { .. }
                | PendingHarvest::MushroomSequence(_)
                | PendingHarvest::A073Sow { .. }
                | PendingHarvest::CubeCutter(_) => {
                    panic!("no card-specific Web choice in this fixture")
                }
                PendingHarvest::PlowFields {
                    amount,
                    valid_sites,
                    ..
                } => {
                    // Headless default: take the first `amount` valid sites.
                    let site_indices: Vec<usize> =
                        (0..amount.min(valid_sites.len() as u32) as usize).collect();
                    session
                        .game
                        .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                        .unwrap();
                    session.pending = None;
                    session.advance_cpu().unwrap();
                }
                PendingHarvest::Feeding(_) => session
                    .harvest(&json!({"feeding": FeedingPlan::default()}))
                    .unwrap(),
                PendingHarvest::Breeding(action, feeding) => {
                    let preview = action.preview(&session.game, Some(&feeding)).unwrap();
                    let choice = BreedingPlan::simple(&preview.players[0]);
                    session.harvest(&json!({"breeding": choice})).unwrap();
                }
            }
        }
        // Engine-level decision windows (PendingDecision) are surfaced to the
        // real Web client as dialogs, but this headless fixture must resolve
        // them itself. Use the engine's headless defaults — the same choices
        // the AI and CLI paths take — so a card offer (e.g. B094's followup)
        // never stalls the turn loop.
        for _ in 0..32 {
            let Some(pending) = session.game.pending() else {
                break;
            };
            let default = pending
                .headless_default_resolution()
                .unwrap_or_else(|| panic!("no headless default for {:?}", pending.kind));
            session.game.resolve_pending_and_resume(default).unwrap();
            session.advance_cpu().unwrap();
        }
    }

    #[test]
    fn manual_details_required_and_preview_does_not_commit() {
        let mut session = Session::new(Config::default()).unwrap();
        if session.game.public.active_player != 0 {
            session.advance_cpu().unwrap();
        }
        let legal = session.game.legal_spaces();
        let first = legal[0];
        let hash = session.game.state_hash();
        assert!(session.play(&json!({"space": first})).is_err());
        assert_eq!(session.game.state_hash(), hash);
    }

    #[test]
    fn human_path_accepts_a_legal_non_default_detail_and_rejects_illegal() {
        let seed = (0..2_000u64)
            .find(|&seed| {
                let probe = Game::new(Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                });
                probe.public.start_player == 0
                    && probe.public.revealed.first() == Some(&crate::model::RoundCard::Fencing)
            })
            .expect("seed with human start and Fencing revealed");
        let mut session = Session::new(Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        })
        .unwrap();
        assert_eq!(session.game.public.active_player, 0);
        session.game.public.players[0].supply.wood = 10;

        let hash = session.game.state_hash();
        // An illegal detail is rejected by the shared validator without
        // changing state; the web endpoint no longer filters by candidate set.
        assert!(session
            .play(&json!({"space":"fencing","detail":{"Fence":{"pastures":[[0,1]]}}}))
            .is_err());
        assert_eq!(session.game.state_hash(), hash);
        session
            .play(&json!({"space":"fencing","detail":{"Fence":{"pastures":[[1,2]]}}}))
            .expect("legal non-default detail accepted through the human endpoint");
        assert!(session.game.public.players[0]
            .pastures
            .iter()
            .any(|pasture| pasture.cells == vec![1, 2]));
    }

    #[test]
    fn manual_free_action_is_logged_and_replays() {
        let mut session = Session::new(Config {
            seed: 34,
            ..Config::default()
        })
        .unwrap();
        let before = session.game.public.players[0].supply.food;
        session
            .free(&json!({"action": {"DiscardGood": {"good": "food", "quantity": 1}}}))
            .unwrap();
        assert_eq!(session.game.public.players[0].supply.food, before - 1);
        let replay = Game::replay(session.game.config.clone(), &session.game.log.events).unwrap();
        assert_eq!(replay.state_hash(), session.game.state_hash());
    }

    #[test]
    fn a001_shelter_web_validates_the_offer_before_building() {
        use crate::on_play_real_actions::tests::{fenced_shelter_game, shelter_action};
        let mut session = Session {
            game: fenced_shelter_game(false),
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock: crate::game_clock::GameClock::from_preset(
                3,
                crate::game_clock::ClockPreset::Unlimited,
                crate::game_clock::TimeoutPolicy::default(),
                now_millis(),
            )
            .unwrap(),
            clock_match_id: next_clock_match_id(),
        };
        session
            .play(&serde_json::to_value(shelter_action()).unwrap())
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "shelter_stable");
        let id = decision["decision_id"].as_u64().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id": id + 1, "site_index": 0}))
            .is_err());
        assert_eq!(session.view()["decision"], decision);
        session
            .resolve_decision(&json!({"decision_id": id, "site_index": 1}))
            .unwrap();
        assert!(!session.game.public.players[0].farm[2].stable);
        assert!(session.game.public.players[0].farm[3].stable);
    }

    #[test]
    fn b019_c020_choose_order_and_finish_the_real_web_r9_harvest() {
        b019_farmland_optional_plows_preserve_order(false, true);
    }

    #[test]
    fn b019_b090_and_three_way_order_survive_normal_farmland_replay() {
        b019_farmland_optional_plows_preserve_order(true, false);
        b019_farmland_optional_plows_preserve_order(true, true);
    }

    #[test]
    fn b019_farmland_c026_keeps_real_source_and_bake_choice_in_web() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::model::{Improvement, RoundCard};

        let set = card_set_for_game(2, true);
        let featured = ["B019", "C026", "A101"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::MinorImprovement) => 5,
                    (0, CardKind::Occupation) => 6,
                    _ => 7,
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let (config, mut game) = (1..=128)
            .find_map(|seed| {
                let config = Config {
                    seed,
                    ..Config::default()
                };
                let game = Game::with_cards_and_hands_with_start_player(
                    config.clone(),
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game.public.revealed.contains(&RoundCard::MajorImprovement)
                    || game
                        .hidden_round_deck
                        .iter()
                        .rev()
                        .take(2)
                        .any(|card| *card == RoundCard::MajorImprovement))
                .then_some((config, game))
            })
            .expect("market is revealed by R3");
        let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=4 {
            let owner = match round {
                1 => [
                    (Space::Forest, Detail::None),
                    (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "A101".into(),
                        },
                    ),
                ],
                2 => [
                    (Space::MeetingPlace, minor("B019")),
                    (Space::ClayPit, Detail::None),
                ],
                3 => [
                    (Space::MeetingPlace, minor("C026")),
                    (
                        Space::MajorImprovement,
                        Detail::Buy {
                            improvement: Improvement::Fireplace2,
                            instant_bake: 0,
                        },
                    ),
                ],
                _ => [
                    (Space::GrainSeeds, Detail::None),
                    (Space::DayLaborer, Detail::None),
                ],
            };
            for ((space, detail), other) in owner.into_iter().zip([Space::ReedBank, Space::Fishing])
            {
                work(&mut game, 0, space, detail);
                work(&mut game, 1, other, Detail::None);
            }
        }
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Fireplace2));
        let food = game.public.players[0].supply.food;
        let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let mut session = Session {
            game,
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock_match_id: next_clock_match_id(),
            clock: fresh_match_clock(&json!({}), 2).unwrap(),
        };
        session
            .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: base_cell }}))
            .unwrap();
        let order = session.view()["decision"].clone();
        assert_eq!(order["type"], "farmland_trigger_order");
        let cards = order["cards"].as_array().unwrap();
        let c026 = cards.iter().position(|card| card == "C026").unwrap();
        let b019 = cards.iter().position(|card| card == "B019").unwrap();
        assert_eq!(cards.len(), 2);
        let id = order["decision_id"].as_u64().unwrap();
        for confirmed in [false, true] {
            let mut trial = session.clone();
            trial
                .resolve_decision(&json!({"decision_id":id,"order":[c026,b019]}))
                .unwrap();
            let offer = trial.view()["decision"].clone();
            assert_eq!(offer["type"], "farmland_bake");
            assert_eq!(offer["source_card"], "C026");
            let bake_id = offer["decision_id"].as_u64().unwrap();
            assert!(trial
                .resolve_decision(&json!({"decision_id":id,"confirmed":confirmed}))
                .is_err());
            assert_eq!(trial.view()["decision"], offer);
            trial
                .resolve_decision(&json!({"decision_id":bake_id,"confirmed":confirmed}))
                .unwrap();
            let plow = trial.view()["decision"].clone();
            assert_eq!(plow["type"], "farmland_plow");
            assert_eq!(plow["source_card"], "B019");
            let plow_id = plow["decision_id"].as_u64().unwrap();
            trial
                .resolve_decision(&json!({"decision_id":plow_id,"cell":null}))
                .unwrap();
            assert_eq!(
                trial.game.public.players[0].supply.grain,
                u32::from(!confirmed)
            );
            assert_eq!(
                trial.game.public.players[0].supply.food,
                food + 2 * u32::from(confirmed)
            );
            assert_eq!(
                trial.game.public.card_accumulations[&0]["B019"][&Good::Food],
                2
            );
            let saved = trial.export_save().unwrap();
            trial.import_save(&saved).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(0),
                &trial.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, trial.game.public);
            assert_eq!(replay.integrity_hash(), trial.game.integrity_hash());
        }
    }

    fn assert_b019_last_site(mut trial: Game) {
        // Only B019 is active here. Normal plowing takes the last legal site.
        use crate::model::Tile;

        let player = &mut trial.public.players[0];
        let cell = crate::sow_hooks::valid_plow_sites_for_player(player)[0];
        for (index, space) in player.farm.iter_mut().enumerate() {
            if index != cell && matches!(space.tile, Tile::Empty) {
                space.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
        }
        assert_eq!(
            crate::sow_hooks::valid_plow_sites_for_player(player),
            [cell]
        );
        let result = trial
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell },
            })
            .unwrap();
        assert!(matches!(result, crate::pending::Transition::Completed));
        let player = &trial.public.players[0];
        assert!(matches!(player.farm[cell].tile, Tile::Field { .. }));
        assert!(crate::sow_hooks::valid_plow_sites_for_player(player).is_empty());
        assert_eq!(trial.public.card_accumulations[&0]["B019"][&Good::Food], 2);
    }

    fn b019_farmland_optional_plows_preserve_order(b090: bool, c020: bool) {
        use crate::cards::{card_set_for_game, CardKind};

        let set = card_set_for_game(2, true);
        let occupation = if b090 { "B090" } else { "A101" };
        let mut featured = vec!["B019", occupation];
        if c020 {
            featured.push("C020");
        }
        let mut hands = vec![
            featured.iter().map(|id| (*id).to_owned()).collect(),
            Vec::new(),
        ];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut remaining = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::MinorImprovement) => {
                        if c020 {
                            5
                        } else {
                            6
                        }
                    }
                    (0, CardKind::Occupation) => 6,
                    _ => 7,
                };
                hand.extend(remaining.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            seed: 19,
            ..Config::default()
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.available_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=8 {
            let (first, detail, second) = match round {
                1 => (
                    Space::Forest,
                    Detail::None,
                    Detail::PlayOccupation {
                        card_id: occupation.into(),
                    },
                ),
                2 => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B019".into(),
                    },
                    Detail::None,
                ),
                _ => (Space::Forest, Detail::None, Detail::None),
            };
            work(&mut game, 0, first, detail);
            work(&mut game, 1, Space::ClayPit, Detail::None);
            let second_space = if round == 1 {
                Space::Lessons
            } else {
                Space::DayLaborer
            };
            work(&mut game, 0, second_space, second);
            let last = if round == 8 {
                Space::MeetingPlace
            } else {
                Space::ReedBank
            };
            work(&mut game, 1, last, Detail::None);
            if round == 2 && !b090 {
                assert_b019_last_site(game.clone());
            }
        }
        assert_eq!(game.public.round, 9);
        work(
            &mut game,
            1,
            if b090 {
                Space::GrainSeeds
            } else {
                Space::ClayPit
            },
            Detail::None,
        );
        let detail = if c020 {
            Detail::PlayMinor {
                card_id: "C020".into(),
            }
        } else {
            Detail::None
        };
        work(&mut game, 0, Space::MeetingPlace, detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        assert!(game.will_harvest_after_work());
        let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let mut session = Session {
            game,
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock_match_id: next_clock_match_id(),
            clock: fresh_match_clock(&json!({}), 2).unwrap(),
        };
        session
            .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: base_cell }}))
            .unwrap();
        let order = session.view()["decision"].clone();
        assert_eq!(order["type"], "farmland_trigger_order");
        let order_id = order["decision_id"].as_u64().unwrap();
        assert!(
            session.export_save().is_err(),
            "the work is still only staged"
        );
        let cards = order["cards"].as_array().unwrap();
        assert_eq!(cards.len(), if b090 && c020 { 3 } else { 2 });
        assert!(cards.contains(&json!("B019")));
        assert_eq!(cards.contains(&json!("B090")), b090);
        assert_eq!(cards.contains(&json!("C020")), c020);
        let mut permutations = Vec::new();
        for first in 0..cards.len() {
            for second in (0..cards.len()).filter(|&i| i != first) {
                let mut sequence = vec![first, second];
                sequence.extend((0..cards.len()).filter(|&i| i != first && i != second));
                permutations.push(sequence);
            }
        }
        for sequence in permutations {
            let mut trial = session.clone();
            assert!(trial
                .resolve_decision(&json!({"decision_id":order_id,"order":[0,0]}))
                .is_err());
            assert_eq!(trial.view()["decision"], order);
            trial
                .resolve_decision(&json!({"decision_id":order_id,"order":sequence}))
                .unwrap();
            let mut previous_id = order_id;
            let mut chosen_cells = vec![json!(base_cell)];
            let mut b019_used = false;
            for (step, &index) in sequence.iter().enumerate() {
                let offer = trial.view()["decision"].clone();
                assert_eq!(offer["type"], "farmland_plow");
                assert_eq!(offer["source_card"], cards[index]);
                assert_eq!(offer["amount"], 1);
                let id = offer["decision_id"].as_u64().unwrap();
                assert_ne!(id, previous_id);
                assert!(trial
                    .resolve_decision(&json!({"decision_id":previous_id,"cell":null}))
                    .is_err());
                assert!(trial
                    .resolve_decision(&json!({"decision_id":id,"cell":base_cell}))
                    .is_err());
                assert_eq!(trial.view()["decision"], offer);
                let sites = offer["valid_sites"].as_array().unwrap();
                assert!(chosen_cells.iter().all(|cell| !sites.contains(cell)));
                // Accept the first (and third, when offered); decline the middle/second.
                let cell = if step == 1 {
                    Value::Null
                } else {
                    sites[0].clone()
                };
                if !cell.is_null() {
                    chosen_cells.push(cell.clone());
                    b019_used |= cards[index] == "B019";
                }
                trial
                    .resolve_decision(&json!({"decision_id":id,"cell":cell}))
                    .unwrap();
                previous_id = id;
            }
            assert_eq!(trial.view()["harvest"]["phase"], "feeding");
            trial
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
                panic!("manual breeding must follow feeding");
            };
            let projected = work.preview(&trial.game, Some(feeding)).unwrap();
            let breeding = BreedingPlan::simple(&projected.players[0]);
            trial.harvest(&json!({"breeding":breeding})).unwrap();
            assert_eq!(trial.game.public.round, 10);
            let farm = &trial.game.public.players[0].farm;
            assert_eq!(
                farm.iter()
                    .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
                    .count(),
                chosen_cells.len()
            );
            assert_eq!(
                trial.game.public.card_accumulations[&0]["B019"][&Good::Food],
                if b019_used { 1 } else { 2 }
            );
            let save = trial.export_save().unwrap();
            trial.import_save(&save).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(0),
                &trial.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, trial.game.public);
            assert_eq!(replay.integrity_hash(), trial.game.integrity_hash());
        }
    }

    #[test]
    fn harvest_decisions_require_human_and_replay() {
        let mut session = Session::new(Config {
            seed: 123,
            ..Config::default()
        })
        .unwrap();
        for _ in 0..80 {
            if let Some(PendingHarvest::Feeding(action)) = session.pending.clone() {
                let before = session.game.state_hash();
                let preview = action.preview(&session.game, None).unwrap();
                assert_eq!(preview.round, 4);
                let mut plan = FeedingPlan::default();
                plan.priorities.reverse();
                session.harvest(&json!({"feeding": plan})).unwrap();
                assert_eq!(session.game.state_hash(), before);
                let (action, plans) = match session.pending.clone().unwrap() {
                    PendingHarvest::Breeding(action, plans) => (action, plans),
                    _ => panic!("breeding choice must follow feeding choice"),
                };
                let after_feeding = action.preview(&session.game, Some(&plans)).unwrap();
                let choice = BreedingPlan::simple(&after_feeding.players[0]);
                session.harvest(&json!({"breeding": choice})).unwrap();
                let replay =
                    Game::replay(session.game.config.clone(), &session.game.log.events).unwrap();
                assert_eq!(replay.state_hash(), session.game.state_hash());
                return;
            }
            let space = session.game.legal_spaces()[0];
            let detail = SimpleDetails
                .produce(&session.game.observation(0).unwrap(), space)
                .unwrap()
                .detail;
            session
                .play(&json!({"space": space, "detail": detail}))
                .unwrap();
        }
        panic!("harvest was never reached");
    }

    #[test]
    fn human_and_cpu_can_take_turns() {
        let mut session = Session::new(Config {
            seed: 5,
            ..Config::default()
        })
        .unwrap();
        for _ in 0..3 {
            if session.game.public.finished {
                break;
            }
            assert_eq!(session.game.public.active_player, 0);
            let space = session.game.legal_spaces()[0];
            play_simple(&mut session, space);
            session.game.validate().unwrap();
        }
    }
    #[test]
    fn complete_four_player_human_vs_cpu_match() {
        let mut session = Session::new(Config {
            seed: 103,
            players: 4,
            additional_action_space_enabled: true,
        })
        .unwrap();
        for turn in 0..120 {
            if session.game.public.finished {
                break;
            }
            assert_eq!(session.game.public.active_player, 0, "turn {turn}");
            let obs = session.game.observation(0).unwrap();
            let legal = session.game.legal_spaces();
            let mut rng = ChaCha8Rng::seed_from_u64(turn);
            let space = EvaluationPolicy.select(&obs, &legal, &mut rng).unwrap();
            play_simple(&mut session, space);
        }
        assert!(session.game.public.finished);
        let replay = Game::replay(session.game.config.clone(), &session.game.log.events).unwrap();
        assert_eq!(replay.state_hash(), session.game.state_hash());
    }

    #[test]
    fn complete_two_player_verified_cards_through_manual_requests() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .reset(&json!({"players": 2, "seed": 22, "preset": "verified"}))
            .unwrap();
        assert_eq!(session.view()["card_enabled"], true);
        for turn in 0..80 {
            if session.game.public.finished {
                break;
            }
            assert_eq!(session.game.public.active_player, 0, "turn {turn}");
            let obs = session.game.observation(0).unwrap();
            let legal = session.game.legal_spaces();
            let mut rng = ChaCha8Rng::seed_from_u64(turn);
            let space = if legal.contains(&Space::Lessons) {
                Space::Lessons
            } else {
                EvaluationPolicy.select(&obs, &legal, &mut rng).unwrap()
            };
            play_simple(&mut session, space);
            session.game.validate().unwrap();
        }
        assert!(session.game.public.finished, "manual card game must finish");
        assert_eq!(session.game.public.round, 14);
        assert!(
            session
                .game
                .public
                .players
                .iter()
                .any(|player| !player.played_cards.is_empty()),
            "the card-enabled UI path must actually play a card"
        );
        let replay = Game::replay_with_cards(
            session.game.config.clone(),
            (*session.game.card_set).clone(),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.state_hash(), session.game.state_hash());
    }

    #[test]
    fn draft_endpoints_fix_clockwise_direction_and_require_explicit_phase_order() {
        let mut session = Session::new(Config::default()).unwrap();
        assert!(
            session
                .start_draft(&json!({
                    "mode":"draft_7_7","players":2,
                    "direction_occupation":"right","direction_minor":"right"
                }))
                .is_err(),
            "7-7 still needs an explicit phase order"
        );
        assert!(
            session
                .start_draft(&json!({
                    "mode":"draft_7_7","players":2,
                    "direction_occupation":"left","direction_minor":"right",
                    "occupation_phase_first":true
                }))
                .is_err(),
            "old reverse direction must not silently pass"
        );
        // Omitted direction now deliberately adopts the user-selected
        // clockwise rule instead of an unconfirmed tournament convention.
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":3,
                "occupation_phase_first":true
            }))
            .unwrap();
        let view = session.draft_view().unwrap();
        assert_eq!(view["direction_occupation"], "right");
        assert_eq!(view["direction_minor"], "right");
        let first = view["start_player"].as_u64().unwrap() as usize;
        assert!(first < 2);
    }

    #[test]
    fn draft_web_plays_full_simultaneous_and_redacts_private_data() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .start_draft(&json!({
                "mode":"draft_10_7_simultaneous","players":2,"seed":9,
                "direction_occupation":"right","direction_minor":"right"
            }))
            .unwrap();
        for _ in 0..40 {
            let view = session.draft_view().unwrap();
            if view["complete"].as_bool().unwrap() {
                break;
            }
            let token = view["request_token"].as_u64().unwrap();
            let occupation = view["offered_occupation"][0].as_str().unwrap().to_owned();
            let minor = view["offered_minor"][0].as_str().unwrap().to_owned();
            session
                .draft_pick(&json!({"token":token,"occupation":occupation,"minor":minor}))
                .unwrap();
        }
        let view = session.draft_view().unwrap();
        assert!(view["complete"].as_bool().unwrap());
        assert_eq!(view["phase"], "complete");
        assert_eq!(
            view["own_final_hands"]["occupations"]
                .as_array()
                .unwrap()
                .len(),
            7
        );
        // The browser view never carries the private seed or a deck field.
        assert!(view.get("seed").is_none());
        assert!(view.get("packets").is_none());
        // Other seats' final hands are not exposed in the viewer payload.
        assert!(view.get("final_hands").is_none());
        session
            .draft()
            .unwrap()
            .state
            .validate_invariants()
            .unwrap();
    }

    #[test]
    fn draft_web_rejected_pick_does_not_advance_cpu_or_state() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":3,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true
            }))
            .unwrap();
        let before = session.draft().unwrap().state.state_hash();
        let token = session.draft().unwrap().state.current_token();
        // Off-packet card: the human commit and the CPU follow-ups must not
        // happen at all.
        assert!(session
            .draft_pick(&json!({"token":token,"occupation":"NOT-OFFERED"}))
            .is_err());
        assert_eq!(session.draft().unwrap().state.state_hash(), before);
        assert!(session
            .draft()
            .unwrap()
            .state
            .commitments
            .iter()
            .all(Option::is_none));
        // A stale token is likewise atomic.
        assert!(session
            .draft_pick(&json!({"token":token + 5,"occupation":"NOT-OFFERED"}))
            .is_err());
        assert_eq!(session.draft().unwrap().state.state_hash(), before);
    }

    #[test]
    fn draft_web_auto_plays_cpu_choice_mode() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .start_draft(&json!({
                "mode":"choose_10_7","players":3,"seed":17,
                "direction_occupation":"right","direction_minor":"right"
            }))
            .unwrap();
        let view = session.draft_view().unwrap();
        let token = view["request_token"].as_u64().unwrap();
        let occ = view["offered_occupation"]
            .as_array()
            .unwrap()
            .iter()
            .take(7)
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        let minor = view["offered_minor"]
            .as_array()
            .unwrap()
            .iter()
            .take(7)
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        session
            .draft_choice(&json!({"token":token,"occupations":occ,"minors":minor}))
            .unwrap();
        assert!(session.draft_view().unwrap()["complete"].as_bool().unwrap());
    }

    fn drive_draft_to_completion(session: &mut Session) {
        for _ in 0..40 {
            let view = session.draft_view().unwrap();
            if view["complete"].as_bool().unwrap() {
                return;
            }
            let token = view["request_token"].as_u64().unwrap();
            if view["phase"] == "choosing" {
                let take7 = |key: &str| {
                    view[key]
                        .as_array()
                        .unwrap()
                        .iter()
                        .take(7)
                        .map(|value| value.as_str().unwrap().to_owned())
                        .collect::<Vec<_>>()
                };
                session
                    .draft_choice(&json!({
                        "token": token,
                        "occupations": take7("offered_occupation"),
                        "minors": take7("offered_minor"),
                    }))
                    .unwrap();
                continue;
            }
            let active = view["active_kind"].as_str();
            let occupation = (active != Some("minor_improvement")
                && !view["offered_occupation"].as_array().unwrap().is_empty())
            .then(|| view["offered_occupation"][0].as_str().unwrap().to_owned());
            let minor = (active != Some("occupation")
                && !view["offered_minor"].as_array().unwrap().is_empty())
            .then(|| view["offered_minor"][0].as_str().unwrap().to_owned());
            session
                .draft_pick(&json!({"token":token,"occupation":occupation,"minor":minor}))
                .unwrap();
        }
        panic!("draft did not complete");
    }

    #[test]
    fn draft_web_starts_a_game_from_the_drafted_hand_and_keeps_history() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":606,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true
            }))
            .unwrap();
        drive_draft_to_completion(&mut session);
        let view = session.draft_view().unwrap();
        assert_eq!(view["complete"], true);
        let expected = view["own_final_hands"]["occupations"]
            .as_array()
            .unwrap()
            .iter()
            .chain(view["own_final_hands"]["minors"].as_array().unwrap().iter())
            .map(|value| value.as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        let history_len = view["history"].as_array().unwrap().len();
        assert!(history_len > 0);

        session.start_draft_game(&json!({})).unwrap();
        let started = session.draft_view().unwrap();
        assert_eq!(started["game_started"], true);
        // The observation history survives into the playing phase.
        assert_eq!(started["history"].as_array().unwrap().len(), history_len);
        assert_eq!(session.view()["draft"]["game_started"], true);

        let mut hand = session.game.cards.hands[0].clone();
        let mut expected = expected;
        hand.sort();
        expected.sort();
        assert_eq!(
            hand, expected,
            "the in-game hand is exactly the drafted 7 + 7"
        );
        assert_eq!(session.view()["hand"].as_array().unwrap().len(), 14);
        // A second start request is rejected.
        assert!(session.start_draft_game(&json!({})).is_err());
    }

    #[test]
    fn draft_web_rejects_incomplete_start_without_touching_the_game() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":1,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true
            }))
            .unwrap();
        let hash = session.game.state_hash();
        assert!(session.start_draft_game(&json!({})).is_err());
        assert_eq!(session.game.state_hash(), hash);
        assert_eq!(session.draft_view().unwrap()["game_started"], false);
    }

    #[test]
    fn web_deals_and_drafts_use_the_same_pool() {
        let mut session = Session::new(Config::default()).unwrap();
        for players in 2..=4 {
            session.reset(&json!({"players":players})).unwrap();
            assert!(!session.game.card_set.enabled());
            session
                .reset(&json!({"players":players,"preset":"implemented"}))
                .unwrap();
            let expected = session.game.card_set.content_hash();
            assert!(session.game.card_set.definition("A040").is_some());
            for mode in ["draft_7_7", "draft_10_7_simultaneous"] {
                session
                    .start_draft(&json!({"players":players,"mode":mode,
                    "direction_occupation":"right","direction_minor":"right",
                    "occupation_phase_first":true}))
                    .unwrap();
                assert_eq!(
                    session.draft.as_ref().unwrap().card_set.content_hash(),
                    expected
                );
            }
        }
    }

    #[test]
    fn draft_web_exposes_selectable_baselines_and_rejects_unknown_ai() {
        let mut session = Session::new(Config::default()).unwrap();
        assert!(session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":1,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true,"draft_ai":"not_a_baseline"
            }))
            .is_err());
        for ai in ["random", "card_value", "synergy"] {
            session
                .start_draft(&json!({
                    "mode":"draft_7_7","players":2,"seed":11,
                    "direction_occupation":"right","direction_minor":"right",
                    "occupation_phase_first":true,"draft_ai":ai
                }))
                .unwrap();
            assert_eq!(session.draft_view().unwrap()["ai"], ai);
            drive_draft_to_completion(&mut session);
            assert!(session.draft_view().unwrap()["complete"].as_bool().unwrap());
        }
    }

    #[test]
    fn draft_web_verified_pool_seeds_a_playable_card_game() {
        let mut session = Session::new(Config::default()).unwrap();
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":707,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true,"pool":"verified_basic"
            }))
            .unwrap();
        drive_draft_to_completion(&mut session);
        session.start_draft_game(&json!({"seed":808})).unwrap();
        assert_eq!(session.view()["card_enabled"], true);
        assert_eq!(
            session.view()["public"]["players"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(session.view()["hand"].as_array().unwrap().len(), 14);
        // Opponent hands stay hidden in the serialized session view.
        assert!(session.view().get("hidden_round_deck").is_none());
    }

    // ---- M9 save / restore (Issue #92) ------------------------------------

    /// Play a few human turns through the same endpoint the UI uses, so the
    /// save is taken from a realistic mid-game state.
    fn play_turns(session: &mut Session, turns: usize) {
        for _ in 0..turns {
            if session.game.public.finished {
                return;
            }
            if session.pending.is_some() {
                let pending = session.pending.clone().expect("pending");
                match pending {
                    PendingHarvest::PaidPlow(_)
                    | PendingHarvest::Furrows { .. }
                    | PendingHarvest::Construction { .. }
                    | PendingHarvest::WaresSalesmanHarvest { .. }
                    | PendingHarvest::PostWorkSequence { .. }
                    | PendingHarvest::MushroomSequence(_)
                    | PendingHarvest::A073Sow { .. }
                    | PendingHarvest::CubeCutter(_)
                    | PendingHarvest::PlowFields { .. } => {
                        panic!("no card-specific Web choice in this fixture")
                    }
                    PendingHarvest::Feeding(_) => session
                        .harvest(&json!({"feeding": FeedingPlan::default()}))
                        .unwrap(),
                    PendingHarvest::Breeding(action, feeding) => {
                        let preview = action.preview(&session.game, Some(&feeding)).unwrap();
                        let choice = BreedingPlan::simple(&preview.players[0]);
                        session.harvest(&json!({"breeding": choice})).unwrap();
                    }
                }
                continue;
            }
            if session.game.public.active_player != 0 {
                session.advance_cpu().unwrap();
                continue;
            }
            let space = session.game.legal_spaces()[0];
            play_simple(session, space);
        }
    }

    fn a149_web_session() -> Session {
        let mut definitions = vec![crate::cards::verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A149")
            .expect("A149 definition")];
        for index in 0..27 {
            definitions.push(crate::cards::CardDefinition {
                use_limit: None,
                id: format!("WEB_A149_OCC_{index}"),
                kind: crate::cards::CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        for index in 0..28 {
            definitions.push(crate::cards::CardDefinition {
                use_limit: None,
                id: format!("WEB_A149_MINOR_{index}"),
                kind: crate::cards::CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let card_set = crate::cards::CardSet { definitions };
        let occupations: Vec<_> = card_set
            .definitions
            .iter()
            .filter(|card| card.kind == crate::cards::CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        let minors: Vec<_> = card_set
            .definitions
            .iter()
            .filter(|card| card.kind == crate::cards::CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .collect();
        let hands = (0..4)
            .map(|seat| {
                let mut hand = occupations[seat * 7..(seat + 1) * 7].to_vec();
                hand.extend_from_slice(&minors[seat * 7..(seat + 1) * 7]);
                hand
            })
            .collect();
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 149_001,
                additional_action_space_enabled: false,
            },
            card_set,
            hands,
            0,
        )
        .expect("valid four-player A149 web fixture");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A149".to_owned(),
            },
        })
        .expect("A149 plays through Lessons");
        game.public.players[0].supply.wood = 5;
        game.public.players[0].supply.reed = 1;

        while game.public.active_player != 0 {
            let actor = game.public.active_player;
            let space = game
                .legal_spaces()
                .into_iter()
                .find(|space| *space != Space::TravelingPlayers)
                .expect("a non-Traveling Players action remains available");
            let detail = SimpleDetails
                .produce(&game.observation(actor).unwrap(), space)
                .expect("CPU fixture detail")
                .detail;
            game.apply(Action { space, detail })
                .expect("advance the fixture to the human seat");
        }
        let players = game.config.players;
        Session {
            game,
            mcts: false,
            budget: 8,
            pending: None,
            draft: None,
            clock_match_id: next_clock_match_id(),
            clock: crate::game_clock::GameClock::from_preset(
                players,
                crate::game_clock::ClockPreset::Unlimited,
                crate::game_clock::TimeoutPolicy::default(),
                now_millis(),
            )
            .unwrap(),
        }
    }

    #[test]
    fn a149_web_surfaces_and_resolves_the_optional_room_sequence() {
        let mut session = a149_web_session();
        let rooms_before = session.game.public.players[0].rooms();
        session
            .play(&json!({"space":"traveling_players","detail":"None"}))
            .expect("human uses Traveling Players");
        let pending = session.game.pending().expect("A149 room choice pauses");
        let default_sites = match &pending.kind {
            PendingKind::BuildRooms { default_sites, .. } => default_sites.clone(),
            other => panic!("expected BuildRooms pending, got {other:?}"),
        };
        assert_eq!(session.view()["decision"]["type"], "build_rooms");
        assert!(session.view()["available"].as_array().unwrap().is_empty());
        assert!(session
            .play(&json!({"space":"forest","detail":"None"}))
            .is_err());
        assert!(session
            .free(&json!({"action":{"DiscardGood":{"good":"food","quantity":1}}}))
            .is_err());

        let pending_hash = session.game.state_hash();
        assert!(session.resolve_decision(&json!({"sites":[99]})).is_err());
        assert_eq!(session.game.state_hash(), pending_hash);
        assert!(
            session.game.has_pending(),
            "an invalid click keeps the choice open"
        );

        assert_eq!(default_sites.len(), 1);
        session
            .resolve_decision(&json!({"sites":default_sites}))
            .expect("the offered sequence resolves and resumes the work action");
        let player = &session.game.public.players[0];
        assert_eq!(player.rooms(), rooms_before + 1);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.reed, 0);
        assert!(!session.game.has_pending());
        assert!(session.view()["decision"].is_null());
    }

    #[test]
    fn a168_web_lesson_purchase_and_decline_replay() {
        let mut session = Session::new(Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        })
        .unwrap();
        session.game = crate::card_events::a168_animal_teacher_scenario_tests::new_game();
        let occupation = |card_id: &str| Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        };
        session
            .stage_human_work(&json!({"space":Space::Lessons,"detail":occupation("A168")}))
            .unwrap();
        assert!(session.view()["decision"].is_null());
        for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
            session
                .game
                .apply_with_decisions(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
        }
        let before = session.game.public.players[0].supply.food;
        session
            .play(&json!({"space":Space::ExtraLessons,"detail":occupation("A168_SCEN_OCC_0")}))
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "a168_animal_purchase");
        let id = decision["decision_id"].as_u64().unwrap();
        let options = decision["options"].as_array().unwrap();
        let sheep = options
            .iter()
            .position(|option| option["animal"] == "sheep" && option["plan"]["pet"] == true)
            .unwrap();
        assert_eq!(options[sheep]["cost"], 0);
        let original_hash = session.game.state_hash();
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"option":options.len()}))
            .is_err());
        assert_eq!(session.game.state_hash(), original_hash);
        assert_eq!(session.view()["decision"], decision);

        for buy in [true, false] {
            let mut trial = session.clone();
            let choice = if buy { json!(sheep) } else { Value::Null };
            trial
                .resolve_decision(&json!({"decision_id":id,"option":choice}))
                .unwrap();
            assert_eq!(
                trial.game.public.players[0].animal_count(Animal::Sheep),
                u32::from(buy)
            );
            assert_eq!(trial.game.public.players[0].supply.food, before - 1);
            let mut restored = session.clone();
            restored.import_save(&trial.export_save().unwrap()).unwrap();
            assert_eq!(restored.game.state_hash(), trial.game.state_hash());
            assert_eq!(
                restored.game.public.players[0].animal_count(Animal::Sheep),
                u32::from(buy)
            );
        }
    }

    #[test]
    fn b063_preoccupation_exchange_web_accepts_declines_and_replays() {
        use crate::card_events::a168_animal_teacher_scenario_tests::game_ready_for_a168_b063_lessons;

        for final_worker in [false, true] {
            let mut initial = Session::new(Config {
                players: 4,
                seed: 168,
                additional_action_space_enabled: false,
            })
            .unwrap();
            initial.game = game_ready_for_a168_b063_lessons(final_worker);
            initial
                .play(&json!({
                    "space":Space::Lessons,
                    "detail":Detail::PlayOccupation { card_id:"A168_SCEN_OCC_0".into() }
                }))
                .unwrap();
            let pre_cost = initial.view()["decision"].clone();
            assert_eq!(pre_cost["type"], "a168_b063_exchange");
            assert_eq!(pre_cost["source_card"], "B063");

            for take_exchange in [false, true] {
                let mut trial = initial.clone();
                trial
                    .resolve_decision(&json!({
                        "decision_id":pre_cost["decision_id"],
                        "confirmed":take_exchange,
                    }))
                    .unwrap();
                let animal = trial.view()["decision"].clone();
                assert_eq!(animal["type"], "a168_animal_purchase");
                assert_eq!(animal["source_card"], "A168");
                let sheep = animal["options"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .position(|option| option["animal"] == "sheep")
                    .unwrap();
                trial
                    .resolve_decision(&json!({
                        "decision_id":animal["decision_id"],
                        "option":sheep,
                    }))
                    .unwrap();

                let settled = if final_worker {
                    let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                        panic!("card choices must lead to feeding");
                    };
                    work.preview(&trial.game, None).unwrap()
                } else {
                    trial.game.public.clone()
                };
                let owner = &settled.players[0];
                assert_eq!(owner.supply.grain, u32::from(!take_exchange));
                assert_eq!(owner.animal_count(Animal::Sheep), 1);
                if final_worker {
                    // The queued cattle sequence replays the sheep purchase
                    // from a staged snapshot that no save file represents, so
                    // the export stays refused until the harvest completes.
                    assert!(trial.export_save().is_err());
                    trial
                        .harvest(&json!({"feeding": FeedingPlan::default()}))
                        .unwrap();
                    let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
                        panic!("feeding must lead to breeding");
                    };
                    let after_feeding = work.preview(&trial.game, Some(feeding)).unwrap();
                    let breeding = BreedingPlan::simple(&after_feeding.players[0]);
                    trial.harvest(&json!({"breeding":breeding})).unwrap();
                    assert_eq!(trial.game.public.round, 5);
                }
                let mut restored = initial.clone();
                restored.import_save(&trial.export_save().unwrap()).unwrap();
                assert_eq!(restored.game.state_hash(), trial.game.state_hash());
            }
        }
    }

    #[test]
    fn a168_and_d092_web_resume_both_lessons_orders() {
        use crate::card_events::a168_animal_teacher_scenario_tests::game_ready_for_a168_d092_lessons;
        let mut session = Session::new(Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        })
        .unwrap();
        session.game = game_ready_for_a168_d092_lessons();
        session
            .play(&json!({
                "space":Space::Lessons,
                "detail":Detail::PlayOccupation { card_id:"A168_SCEN_OCC_0".into() }
            }))
            .unwrap();
        let order = session.view()["decision"].clone();
        let cards = order["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 2);
        for first in ["A168", "D092"] {
            let i = cards.iter().position(|id| id == first).unwrap();
            for accept in [true, false] {
                let mut trial = session.clone();
                trial
                    .resolve_decision(&json!({
                        "decision_id":order["decision_id"],"order":[i,1-i],
                    }))
                    .unwrap();
                for card in [first, if first == "A168" { "D092" } else { "A168" }] {
                    let decision = trial.view()["decision"].clone();
                    assert_eq!(decision["source_card"], card);
                    let id = decision["decision_id"].clone();
                    let answer = if card == "D092" {
                        assert_eq!(decision["type"], "a168_d092_growth");
                        assert_eq!(decision["bonus_point_delta"], -2);
                        json!({"decision_id":id,"confirmed":accept})
                    } else {
                        let sheep = decision["options"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .position(|opt| opt["animal"] == "sheep")
                            .unwrap();
                        json!({"decision_id":id,"option":accept.then_some(sheep)})
                    };
                    trial.resolve_decision(&answer).unwrap();
                }
                let owner = &trial.game.public.players[0];
                assert_eq!(trial.game.public.round, 5);
                assert_eq!(owner.family, 2 + u8::from(accept));
                assert_eq!(owner.newborns, u8::from(accept));
                assert_eq!(owner.bonus_points, if accept { -2 } else { 0 });
                assert_eq!(owner.animal_count(Animal::Sheep), u32::from(accept));
                let newborns = |game: &Game| {
                    game.public
                        .returning_home
                        .placements
                        .iter()
                        .filter(|record| record.owner == 0 && record.is_newborn)
                        .map(|record| record.space)
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    newborns(&trial.game),
                    if accept { vec![Space::Lessons] } else { vec![] }
                );
                let mut restored = session.clone();
                restored.import_save(&trial.export_save().unwrap()).unwrap();
                assert_eq!(restored.game.state_hash(), trial.game.state_hash());
                assert_eq!(restored.game.public.players[0].newborns, u8::from(accept));
                assert_eq!(newborns(&restored.game), newborns(&trial.game));

                // Run the same feeding function as harvest on the saved birth
                // state with enough food to measure the required payment.
                let mut fed = restored.game.clone();
                let feeding = vec![FeedingPlan::default(); fed.public.players.len()];
                fed.public.players[0].supply.food = 6;
                fed.feed_after_fields(&feeding).unwrap();
                assert_eq!(
                    fed.public.players[0].supply.food,
                    if accept { 1 } else { 2 }
                );
            }
        }
    }

    fn seeded_session(seed: u64) -> Session {
        Session::new(Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        })
        .unwrap()
    }

    #[test]
    fn human_clock_runs_on_the_human_turn_and_an_expired_turn_auto_plays() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let mut session = seeded_session(44);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 15_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        // The clock starts when the human's turn begins, not at a later request.
        session.settle_match_clock_at(1_000).unwrap();
        assert!(
            session.human_turn(),
            "a fresh match opens on the human's turn"
        );
        assert_eq!(session.clock.active_player, Some(0));
        assert!(session.clock.events.is_empty());

        // Before the bank runs out nothing is recorded.
        session.enforce_match_clock_at(60_000).unwrap();
        assert!(session.clock.events.is_empty());

        // After expiry the timeout is recorded and a legal move is played.
        let before = session.game.log.events.len();
        session.enforce_match_clock_at(62_000).unwrap();
        assert_eq!(session.clock.events.len(), 1);
        assert!(session.clock.events[0].timed_out);
        assert_eq!(session.clock.players[0].timeouts, 1);
        assert!(
            session.game.log.events.len() > before,
            "a provisional legal move was played for the human"
        );
    }

    fn timed_work_fixture() -> Session {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let mut session = seeded_session(44);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 15_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(1_000).unwrap();
        session
    }

    #[test]
    fn timed_play_rejects_a_stale_work_turn_even_when_the_human_is_active_again() {
        let mut session = timed_work_fixture();
        let old = session.timed_work_revision().unwrap();
        let mut poll_first = session.clone();
        poll_first.enforce_match_clock_at(62_000).unwrap();
        assert!(
            poll_first.human_turn(),
            "the CPU has already returned play to the human"
        );
        let space = poll_first
            .game
            .legal_spaces()
            .into_iter()
            .find(|space| {
                matches!(
                    space,
                    Space::Forest
                        | Space::ClayPit
                        | Space::ReedBank
                        | Space::GrainSeeds
                        | Space::DayLaborer
                )
            })
            .expect("a plain legal human action remains");
        let request = json!({"space":space, "detail":"None", "work_revision":old});
        assert_eq!(
            session
                .play_with_match_clock_at(&request, 62_000)
                .unwrap_err(),
            TIMED_OUT_WORK
        );
        assert_eq!(session.game.log.events, poll_first.game.log.events);
        assert_eq!(session.clock.events, poll_first.clock.events);
        assert_eq!(session.clock.players[0].timeouts, 1);
        assert_eq!(
            poll_first
                .play_with_match_clock_at(&request, 62_000)
                .unwrap_err(),
            STALE_TIMED_WORK
        );
        assert_eq!(session.game.log.events, poll_first.game.log.events);
        let mut fresh = request;
        fresh["work_revision"] = json!(session.timed_work_revision().unwrap());
        session
            .play_with_match_clock_at(&fresh, 62_000)
            .expect("the same action belongs to the new turn");
        assert!(session.game.log.events.len() > poll_first.game.log.events.len());
    }

    #[test]
    fn failing_auto_play_rolls_back_the_clock_and_the_worker_together() {
        let mut session = timed_work_fixture();
        let saved_game = session.game.save_json().unwrap();
        let saved_clock = serde_json::to_value(&session.clock).unwrap();
        let saved_revision = session.timed_work_revision();
        let result = session.commit_expired_turn(61_001, |trial| {
            assert_eq!(trial.clock.players[0].timeouts, 1);
            let space = match trial.game.legal_spaces().into_iter().find(|space| {
                matches!(
                    space,
                    Space::Forest | Space::ClayPit | Space::ReedBank | Space::GrainSeeds
                )
            }) {
                Some(space) => space,
                None => return Err("missing legal fixture move".into()),
            };
            trial.game.apply(Action {
                space,
                detail: crate::engine::Detail::None,
            })?;
            Err("stop after a staged automatic move".into())
        });
        assert_eq!(result.unwrap_err(), "stop after a staged automatic move");
        assert_eq!(session.game.save_json().unwrap(), saved_game);
        assert_eq!(serde_json::to_value(&session.clock).unwrap(), saved_clock);
        assert_eq!(session.timed_work_revision(), saved_revision);
    }

    #[test]
    fn rejects_timed_work_from_an_old_match_after_reset_to_unlimited() {
        let mut session = timed_work_fixture();
        let stale = session.timed_work_revision().unwrap();
        session
            .reset(&json!({"players": 2, "seed": 44, "clock_preset": "unlimited"}))
            .unwrap();
        assert!(session.human_turn());
        let before = session.game.save_json().unwrap();
        let space = session
            .game
            .legal_spaces()
            .into_iter()
            .find(|space| matches!(space, Space::DayLaborer | Space::Forest | Space::ClayPit))
            .unwrap();
        let mut request = json!({"space": space, "detail": "None", "work_revision": stale});
        assert_eq!(
            session
                .play_with_match_clock_at(&request, 62_000)
                .unwrap_err(),
            STALE_TIMED_WORK
        );
        assert_eq!(session.game.save_json().unwrap(), before);
        request.as_object_mut().unwrap().remove("work_revision");
        session.play_with_match_clock_at(&request, 62_000).unwrap();
    }

    #[test]
    fn legal_manual_work_recovers_from_a_repeated_provisional_timeout_failure() {
        let mut session = timed_work_fixture();
        let revision = session.timed_work_revision().unwrap();
        let before_game = session.game.save_json().unwrap();
        let before_clock = serde_json::to_value(&session.clock).unwrap();
        let failing_auto = |_trial: &mut Session| Err("provisional move unavailable".into());
        for _ in 0..2 {
            assert_eq!(
                session
                    .commit_expired_turn(61_001, failing_auto)
                    .unwrap_err(),
                "provisional move unavailable"
            );
        }
        let mut request = json!({
            "space": "not_a_space",
            "detail": "None",
            "work_revision": revision,
        });
        assert!(session
            .play_with_match_clock_using(&request, 62_000, failing_auto)
            .is_err());
        assert_eq!(session.game.save_json().unwrap(), before_game);
        assert_eq!(serde_json::to_value(&session.clock).unwrap(), before_clock);
        request["space"] = json!(Space::DayLaborer);
        session
            .play_with_match_clock_using(&request, 62_000, failing_auto)
            .unwrap();
        assert_eq!(session.clock.players[0].timeouts, 1);
        assert_eq!(
            session
                .clock
                .events
                .iter()
                .filter(|event| event.timed_out)
                .count(),
            1
        );
        assert!(!session.game.log.events.is_empty());
        assert_eq!(
            session
                .play_with_match_clock_using(&request, 62_000, failing_auto)
                .unwrap_err(),
            STALE_TIMED_WORK
        );
        assert_eq!(session.clock.players[0].timeouts, 1);
    }

    #[test]
    fn d132_normal_web_final_harvest_keeps_owner_choice_and_d099() {
        use crate::card_events::d132_unused_space_exemption_scenario_tests::d132_web_final_worker;

        for (owner, d099, accept) in [
            (0, false, true),
            (0, true, true),
            (0, true, false),
            (2, false, false),
        ] {
            let (game, last) = d132_web_final_worker(owner, d099);
            let mut session = Session::new(game.config.clone()).unwrap();
            if owner != 0 {
                let mut probe = game.clone();
                assert!(matches!(
                    probe.apply_with_decisions(last.clone()).unwrap(),
                    Transition::Paused(_)
                ));
                let pending = probe.pending().unwrap();
                assert_eq!(pending.player, owner);
                assert!(pending.is_d132_exemption_offer());
            }
            session.game = game;
            assert!(session.game.will_harvest_after_work());
            assert!(session.try_cpu_candidate(&last));
            session
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
                panic!("normal manual breeding must follow feeding");
            };
            let preview = action.preview(&session.game, Some(feeding)).unwrap();
            let breeding = BreedingPlan::simple(&preview.players[0]);
            session.harvest(&json!({"breeding": breeding})).unwrap();

            if d099 {
                assert!(session.game.public.players[owner].supply.clay > 0);
            }
            let mut saw_d132 = false;
            let mut saw_d099 = false;
            for _ in 0..2 {
                let decision = session.view()["decision"].clone();
                if session.game.public.finished {
                    break;
                }
                let id = decision["decision_id"].as_u64().unwrap();
                match decision["type"].as_str().unwrap() {
                    "d132_exemption" => {
                        saw_d132 = true;
                        let saved = session.export_save().unwrap();
                        session.import_save(&saved).unwrap();
                        assert_eq!(session.view()["decision"], decision);
                        let site = decision["sites"][0].as_u64().unwrap();
                        let food = session.game.public.players[0].supply.food;
                        assert!(session
                            .resolve_decision(&json!({"decision_id": id, "sites": [site, site]}))
                            .is_err());
                        assert_eq!(session.export_save().unwrap(), saved);
                        let sites = if accept { vec![site] } else { vec![] };
                        session
                            .resolve_decision(&json!({"decision_id": id, "sites": sites}))
                            .unwrap();
                        assert_eq!(
                            session.game.public.players[0].supply.food,
                            food - u32::from(accept)
                        );
                    }
                    "final_harvest_bonus" => {
                        saw_d099 = true;
                        let clay = session.game.public.players[owner].supply.clay;
                        let saved = session.export_save().unwrap();
                        session.import_save(&saved).unwrap();
                        assert_eq!(session.view()["decision"], decision);
                        session
                            .resolve_decision(&json!({"decision_id": id, "count": 1}))
                            .unwrap();
                        assert_eq!(session.game.public.players[owner].supply.clay, clay - 1);
                    }
                    _ => panic!("unexpected final harvest decision: {decision}"),
                }
                if session.game.public.finished {
                    break;
                }
            }
            assert_eq!(saw_d132, owner == 0);
            assert_eq!(saw_d099, d099);
            assert!(session.game.public.finished);
            assert_eq!(
                session.game.public.players[owner].unused_space_food_exemptions,
                u32::from(accept)
            );
            let saved = session.export_save().unwrap();
            session.import_save(&saved).unwrap();
            assert_eq!(
                session.game.public.players[owner].unused_space_food_exemptions,
                u32::from(accept)
            );
            if !accept {
                continue;
            }
            let mut tampered = saved.clone();
            tampered["game"]["public"]["players"][0]["unused_space_food_exemptions"] = json!(0);
            assert!(session.import_save(&tampered).is_err());
            assert_eq!(session.export_save().unwrap(), saved);
        }
    }

    #[test]
    fn b082_owner_choices_survive_ordinary_r4_web_breeding_and_replay() {
        use crate::card_events::b082_asset_value_scenario_tests::b082_before_r4_web_final_worker;

        let (game, last) = b082_before_r4_web_final_worker(0);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert_ne!(session.game.public.active_player, 0);
        assert!(session.try_cpu_candidate(&last));
        assert!(matches!(
            session.pending,
            Some(PendingHarvest::Feeding(HarvestWork::Ordinary(_)))
        ));
        session
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
            panic!("normal manual breeding must follow feeding");
        };
        assert!(matches!(action, HarvestWork::Ordinary(_)));
        let preview = action.preview(&session.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&preview.players[0]);
        session.harvest(&json!({"breeding": breeding})).unwrap();

        let decision = &session.view()["decision"];
        assert_eq!(decision["type"], "asset_value_purchase");
        assert_eq!(decision["options"].as_array().unwrap().len(), 4);
        let id = decision["decision_id"].as_u64().unwrap();
        let saved = session.export_save().unwrap();
        let before = session.game.public.players[0].supply.clone();
        for (purchase, food) in [
            (Some(Good::Wood), 1),
            (Some(Good::Clay), 1),
            (Some(Good::Reed), 2),
            (Some(Good::Stone), 2),
            (None, 0),
        ] {
            let mut branch = session.clone();
            branch.import_save(&saved).unwrap();
            assert_eq!(&branch.view()["decision"], decision);
            assert!(branch
                .resolve_decision(&json!({"decision_id": id, "purchase": "food"}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), saved);
            branch
                .resolve_decision(&json!({"decision_id": id, "purchase": purchase}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            let mut expected = before.clone();
            expected.food -= food;
            match purchase {
                Some(Good::Wood) => expected.wood += 1,
                Some(Good::Clay) => expected.clay += 1,
                Some(Good::Reed) => expected.reed += 1,
                Some(Good::Stone) => expected.stone += 1,
                None => {}
                _ => unreachable!(),
            }
            assert_eq!(branch.game.public.players[0].supply, expected);
            let saved = branch.export_save().unwrap();
            let mut restored = session.clone();
            restored.import_save(&saved).unwrap();
            assert_eq!(restored.game.public, branch.game.public);
        }
    }

    #[test]
    fn b082_cpu_owner_declines_after_the_human_r4_final_worker() {
        use crate::card_events::b082_asset_value_scenario_tests::b082_before_r4_web_final_worker;

        let (game, last) = b082_before_r4_web_final_worker(1);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.human_turn());
        assert!(session.game.will_harvest_after_work());
        session
            .play(&json!({"space": last.space, "detail": last.detail}))
            .unwrap();
        session
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
            panic!("normal manual breeding must follow feeding");
        };
        assert!(matches!(action, HarvestWork::Ordinary(_)));
        let preview = action.preview(&session.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&preview.players[0]);
        let start = session.game.log.events.len();
        session.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(session.game.public.round, 5);
        assert!(session.view()["decision"].is_null());
        assert!(session.game.log.events[start..].iter().any(|event| {
            event.player == Some(1)
                && event.kind == "pending_resolution"
                && event
                    .payload
                    .pointer("/PendingResolution/resolution/payload/purchase")
                    == Some(&Value::Null)
        }));
        let saved = session.export_save().unwrap();
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, session.game.public);
    }

    #[test]
    fn recovered_final_worker_is_charged_once_through_manual_harvest() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

        let (mut session, mut input) = (100..116)
            .find_map(|seed| {
                let mut session = seeded_session(seed);
                for _ in 0..20 {
                    if session.game.public.round > 4 || session.decision_pending() {
                        break;
                    }
                    assert!(session.human_turn());
                    let space = session.game.legal_spaces()[0];
                    let detail = SimpleDetails
                        .produce(&session.game.observation(0).unwrap(), space)
                        .unwrap()
                        .detail;
                    let input = json!({"space": space, "detail": detail});
                    if session.game.public.round == 4 && session.game.will_harvest_after_work() {
                        return Some((session, input));
                    }
                    session.play(&input).unwrap();
                }
                None
            })
            .expect("the human's worker must be the last placement before the R4 harvest");
        assert_eq!(session.game.public.active_player, 0);
        assert!(session.game.will_harvest_after_work());
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 15_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(1_000).unwrap();
        input["work_revision"] = json!(session.timed_work_revision().unwrap());
        session
            .play_with_match_clock_using(&input, 62_000, |_| Err("provisional failure".into()))
            .unwrap();
        assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
        assert!(
            session.clock.active_player.is_none(),
            "the staged turn is already paid"
        );
        assert_eq!(session.clock.events.len(), 1);
        assert_eq!(session.clock.players[0].timeouts, 1);
        session
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        session.settle_match_clock().unwrap();
        assert!(session.clock.active_player.is_none());
        assert_eq!(session.clock.events.len(), 1);
        let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
            panic!("manual breeding must follow feeding");
        };
        let preview = action.preview(&session.game, Some(feeding)).unwrap();
        let choice = BreedingPlan::simple(&preview.players[0]);
        session.harvest(&json!({"breeding": choice})).unwrap();
        assert_eq!(session.game.public.round, 5);
        assert_eq!(session.clock.events.len(), 1);
        assert_eq!(session.clock.players[0].timeouts, 1);
        assert!(session.human_turn());
        assert_eq!(session.clock.active_player, Some(0));
    }

    #[test]
    fn timeout_recovery_starts_a_new_clock_after_e003_reuses_the_placement_count() {
        use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

        fn place(game: &mut Game, space: Space) {
            let detail = SimpleDetails
                .produce(&game.observation(game.public.active_player).unwrap(), space)
                .unwrap()
                .detail;
            game.apply(Action { space, detail }).unwrap();
        }

        let flail = crate::cards::verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E003")
            .expect("printed E003 definition");
        let mut definitions = vec![flail];
        let mut hands = vec![vec!["E003".to_owned()], vec![]];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for (kind, count) in [
                (CardKind::Occupation, 7),
                (CardKind::MinorImprovement, if seat == 0 { 6 } else { 7 }),
            ] {
                for index in 0..count {
                    let id = format!("CLOCK_E003_{seat}_{kind:?}_{index}");
                    hand.push(id.clone());
                    definitions.push(CardDefinition {
                        id,
                        kind,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        post_play: PostPlayDestination::PlayedArea,
                        use_limit: None,
                    });
                }
            }
        }
        let config = Config {
            players: 2,
            seed: 44,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            CardSet { definitions },
            hands,
            0,
        )
        .unwrap();
        for space in [
            Space::Farmland,
            Space::Forest,
            Space::GrainSeeds,
            Space::ClayPit,
        ] {
            place(&mut game, space);
        }
        while !game.available_spaces().contains(&Space::GrainUtilization) {
            assert!(
                game.public.round < 4,
                "first-stage Grain Utilization must open"
            );
            for space in [
                Space::DayLaborer,
                Space::Forest,
                Space::ReedBank,
                Space::ClayPit,
            ] {
                place(&mut game, space);
            }
        }
        place(&mut game, Space::GrainUtilization);
        place(&mut game, Space::Forest);
        assert_eq!(game.public.active_player, 0);
        let round = game.public.round;
        let placed = game.public.workers_placed[0];
        let mut session = Session::new(config).unwrap();
        session.game = game;
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 15_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(1_000).unwrap();
        let expired_work = session.expired_work_charge_id();
        let request = json!({
            "space": Space::MeetingPlace,
            "detail": {"PlayMinor":{"card_id":"E003"}},
            "work_revision": session.timed_work_revision().unwrap(),
        });
        session
            .play_with_match_clock_using(&request, 62_000, |_| Err("provisional failure".into()))
            .unwrap();
        assert_eq!(session.game.public.round, round);
        assert_eq!(session.game.public.workers_placed[0], placed);
        assert!(!session.game.public.used_by_player[0].contains(&Space::GrainUtilization));
        assert!(session.human_turn());
        assert_eq!(session.clock.players[0].timeouts, 1);
        assert_eq!(session.clock.events.len(), 1);
        assert_eq!(
            session.clock.events[0].client_turn_id.as_deref(),
            Some(expired_work.as_str())
        );
        assert_ne!(session.expired_work_charge_id(), expired_work);
        assert_eq!(session.clock.active_player, Some(0));
        assert_eq!(
            session
                .play_with_match_clock_using(&request, 62_000, |_| Ok(()))
                .unwrap_err(),
            STALE_TIMED_WORK
        );
    }

    #[test]
    fn timed_save_restores_clock_without_charging_downtime() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let mut session = seeded_session(45);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 15_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock().unwrap();
        assert_eq!(session.clock.active_player, Some(0));
        let save = session.export_save().unwrap();
        // The saved clock is a paused snapshot; the live segment is banked.
        assert_eq!(save["clock"]["paused"], json!(true));
        let remaining = save["clock"]["players"][0]["remaining_ms"]
            .as_u64()
            .unwrap();
        let saved_mode = save["clock"]["mode"].clone();
        let mut restored = seeded_session(46);
        restored.import_save(&json!({ "save": save })).unwrap();
        assert_eq!(restored.clock.players[0].remaining_ms, remaining);
        assert_eq!(restored.clock.players[0].timeouts, 0);
        assert_eq!(
            serde_json::to_value(restored.clock.mode).unwrap(),
            saved_mode
        );
        // Restore resumes the clock instead of leaving it paused forever,
        // and the downtime between save and load is not charged.
        assert!(!restored.clock.paused);
        assert_eq!(
            restored.clock.turn_started_ms,
            Some(restored.clock.last_timestamp_ms)
        );
        // A re-exported timed save still carries the clock.
        let resaved = restored.export_save().unwrap();
        assert_eq!(resaved["clock"]["paused"], json!(true));
    }

    #[test]
    fn unlimited_match_exposes_no_clock_key() {
        let session = seeded_session(47);
        assert!(session.view().get("clock").is_none());
        let save = session.export_save().unwrap();
        assert!(save.get("clock").is_none());
        let mut restored = seeded_session(48);
        restored.import_save(&json!({ "save": save })).unwrap();
        assert!(restored.view().get("clock").is_none());
    }

    #[test]
    fn an_expired_turn_with_a_pending_decision_is_not_auto_played() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let mut session = a149_web_session();
        session
            .play(&json!({"space":"traveling_players","detail":"None"}))
            .expect("human uses Traveling Players");
        assert!(session.game.has_pending());
        // Swap in a timed clock whose bank runs out immediately.
        session.clock = GameClock::new(
            4,
            ClockMode::FischerIncrement {
                initial_ms: 1_000,
                increment_ms: 0,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(0).unwrap();
        let hash_before = session.game.state_hash();
        session.enforce_match_clock_at(10_000).unwrap();
        // The choice cannot be played on the player's behalf, so the turn
        // stays overdue and nothing is committed.
        assert!(session.game.has_pending());
        assert_eq!(session.game.state_hash(), hash_before);
        assert_eq!(session.clock.players[0].timeouts, 0);
        assert!(session.clock.events.is_empty());
    }

    #[test]
    fn reset_parses_clock_presets() {
        use crate::game_clock::ClockMode;
        let mut session = seeded_session(49);
        session
            .reset(&json!({"players": 2, "clock_preset": "fast"}))
            .unwrap();
        assert!(matches!(
            session.clock.mode,
            ClockMode::FischerIncrement {
                initial_ms: 300_000,
                ..
            }
        ));
        // An empty string behaves like an absent key (unlimited).
        session
            .reset(&json!({"players": 2, "clock_preset": ""}))
            .unwrap();
        assert!(matches!(session.clock.mode, ClockMode::Unlimited));
        session.reset(&json!({"players": 2})).unwrap();
        assert!(matches!(session.clock.mode, ClockMode::Unlimited));
        assert!(session
            .reset(&json!({"players": 2, "clock_preset": "bogus"}))
            .is_err());
    }

    #[test]
    fn forfeit_timeout_is_recorded_exactly_once() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let mut session = seeded_session(50);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 1_000,
                increment_ms: 0,
                max_ms: None,
            },
            TimeoutPolicy::Forfeit,
            0,
        )
        .unwrap();
        session.settle_match_clock_at(0).unwrap();
        session.enforce_match_clock_at(5_000).unwrap();
        assert_eq!(session.clock.players[0].timeouts, 1);
        assert!(session.clock.players[0].expired);
        // Repeated requests must not re-commit the expired turn.
        session.settle_match_clock_at(6_000).unwrap();
        session.enforce_match_clock_at(7_000).unwrap();
        session.settle_match_clock_at(8_000).unwrap();
        session.enforce_match_clock_at(9_000).unwrap();
        assert_eq!(session.clock.players[0].timeouts, 1);
    }

    #[test]
    fn cpu_thinking_time_is_not_charged_to_the_human() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let mut session = seeded_session(42);
        session.clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 15_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap();
        if session.game.public.active_player != 0 {
            session.advance_cpu().unwrap();
        }
        session.settle_match_clock().unwrap();
        let before = session.clock.players[0].remaining_ms;
        let space = session.game.legal_spaces()[0];
        play_simple(&mut session, space);
        let after = session.clock.players[0].remaining_ms;
        // The human's own think time in a test is milliseconds; the CPU move
        // that follows it must not drain the human clock on top of that.
        assert!(
            after + 5_000 >= before,
            "CPU thinking time was charged to the human: before={before} after={after}"
        );
    }

    #[test]
    fn a_save_with_a_tampered_clock_is_rejected() {
        use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
        let timed = |players| {
            GameClock::new(
                players,
                ClockMode::FischerIncrement {
                    initial_ms: 60_000,
                    increment_ms: 10_000,
                    max_ms: None,
                },
                TimeoutPolicy::ProvisionalAutoLegalMove,
                0,
            )
            .unwrap()
        };
        let mut session = seeded_session(51);
        session.clock = timed(2);
        session.settle_match_clock_at(0).unwrap();
        let save = session.export_save().unwrap();

        // Empty player list must not reach the clock arithmetic.
        let mut empty_players = save.clone();
        empty_players["clock"]["players"] = json!([]);
        let mut target = seeded_session(52);
        let hash_before = target.game.state_hash();
        assert!(target
            .import_save(&json!({ "save": empty_players }))
            .is_err());
        assert_eq!(target.game.state_hash(), hash_before);

        // A clock for a different player count must not be accepted either.
        let mut wrong_count = save.clone();
        wrong_count["clock"] = serde_json::to_value(timed(4)).unwrap();
        let mut target = seeded_session(53);
        let hash_before = target.game.state_hash();
        assert!(target.import_save(&json!({ "save": wrong_count })).is_err());
        assert_eq!(target.game.state_hash(), hash_before);
    }

    #[test]
    fn a_saved_match_restores_into_a_fresh_session() {
        let mut session = seeded_session(42);
        play_turns(&mut session, 12);
        assert!(!session.game.public.finished, "the test saves mid-game");
        let save = session.export_save().unwrap();
        let hash = session.game.state_hash();
        let view = session.view();

        // A new process starts from `Session::new`; nothing of the old session
        // is reused, so the restore must carry every part of the state.
        let mut restarted = seeded_session(7);
        restarted.import_save(&json!({ "save": save })).unwrap();
        assert_eq!(restarted.game.state_hash(), hash);
        assert_eq!(restarted.view(), view);
        assert_eq!(restarted.game.public.round, session.game.public.round);
        assert_eq!(restarted.game.cards.hands[0], session.game.cards.hands[0]);
        assert_eq!(
            restarted.game.public.players[0].supply,
            session.game.public.players[0].supply
        );
        restarted.game.validate().unwrap();
    }

    #[test]
    fn a_save_posted_verbatim_keeps_the_64_bit_seeds() {
        // The browser posts the file text unchanged. Parsing it into JavaScript
        // numbers first would round `round_seed`/`action_seed` (they exceed
        // 2^53), and the engine would then reject the file as an initial-state
        // mismatch. This test pins the server-side contract.
        let mut session = seeded_session(42);
        play_turns(&mut session, 6);
        let save = session.export_save().unwrap();
        let text = serde_json::to_string(&save).unwrap();
        let round_seed = save["game"]["log"]["round_seed"].as_u64().unwrap();
        assert!(
            round_seed > (1u64 << 53),
            "the seed must exceed 2^53: {round_seed}"
        );

        let posted: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            posted["game"]["log"]["round_seed"].as_u64(),
            Some(round_seed)
        );

        let hash = session.game.state_hash();
        let mut restarted = seeded_session(3);
        // Top-level save object, not `{"save": ...}`.
        restarted.import_save(&posted).unwrap();
        assert_eq!(restarted.game.state_hash(), hash);
        assert_eq!(restarted.game.log.round_seed, session.game.log.round_seed);
        assert_eq!(restarted.game.log.action_seed, session.game.log.action_seed);
    }

    #[test]
    fn a_restored_match_finishes_and_replays() {
        let mut session = seeded_session(43);
        play_turns(&mut session, 20);
        let save = session.export_save().unwrap();
        let mut restarted = seeded_session(1);
        restarted.import_save(&json!({ "save": save })).unwrap();
        for _ in 0..400 {
            if restarted.game.public.finished {
                break;
            }
            play_turns(&mut restarted, 1);
        }
        assert!(
            restarted.game.public.finished,
            "the restored match must finish"
        );
        let replay = Game::replay_with_cards(
            restarted.game.config.clone(),
            (*restarted.game.card_set).clone(),
            &restarted.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.state_hash(), restarted.game.state_hash());
    }

    /// Play one decision without resolving a queued harvest, so a test can
    /// observe the pending state itself.
    fn play_one_step(session: &mut Session) -> bool {
        if session.pending.is_some() {
            return true;
        }
        if session.game.public.finished {
            return false;
        }
        if session.game.public.active_player != 0 {
            session.advance_cpu().unwrap();
            return session.pending.is_some();
        }
        let space = session.game.legal_spaces()[0];
        let detail = SimpleDetails
            .produce(&session.game.observation(0).unwrap(), space)
            .expect("test policy detail")
            .detail;
        session
            .play(&json!({"space": space, "detail": detail}))
            .unwrap();
        session.pending.is_some()
    }

    #[test]
    fn a_save_is_refused_while_a_harvest_decision_is_pending() {
        let mut session = seeded_session(44);
        for _ in 0..400 {
            if play_one_step(&mut session) {
                break;
            }
        }
        assert!(session.pending.is_some(), "a harvest must be pending");
        let error = session.export_save().unwrap_err();
        assert!(error.contains("収穫"), "unexpected error: {error}");
    }

    #[test]
    fn a_save_is_refused_while_a_draft_is_in_progress() {
        let mut session = seeded_session(45);
        session
            .start_draft(&json!({
                "mode": "draft_7_7",
                "players": 2,
                "seed": 5,
                "direction_occupation": "right",
                "direction_minor": "right",
                "occupation_phase_first": true,
                "pool": "test_fixture",
                "draft_ai": "random"
            }))
            .unwrap();
        let error = session.export_save().unwrap_err();
        assert!(error.contains("ドラフト"), "unexpected error: {error}");
    }

    #[test]
    fn a_draft_in_progress_still_cannot_be_saved() {
        let mut session = seeded_session(55);
        session
            .start_draft(&json!({
                "mode":"draft_7_7", "players":2, "seed":606,
                "direction_occupation":"right", "direction_minor":"right",
                "occupation_phase_first":true
            }))
            .unwrap();
        let error = session.export_save().unwrap_err();
        assert!(error.contains("ドラフト"), "unexpected error: {error}");
        // A completed draft whose game has not started is not a game save either.
        drive_draft_to_completion(&mut session);
        let error = session.export_save().unwrap_err();
        assert!(error.contains("ドラフト"), "unexpected error: {error}");
    }

    fn hidden_info_markers() -> Vec<String> {
        vec![
            "\"seed\"".to_string(),
            "\"packets\"".to_string(),
            "\"discarded\"".to_string(),
            "\"commitments\"".to_string(),
            "\"kind_of\"".to_string(),
            "\"draft_ai\"".to_string(),
        ]
    }

    #[test]
    fn a_new_draft_game_uses_a_fresh_clock_even_with_the_same_deal() {
        use crate::game_clock::ClockMode;

        let mut session = timed_work_fixture();
        let draft = json!({
            "mode": "deal_7",
            "players": 2,
            "seed": 606,
            "direction_occupation": "right",
            "direction_minor": "right",
            "pool": "test_fixture",
        });
        let start = json!({"seed": 72, "clock_preset": "fast"});
        session.start_draft(&draft).unwrap();
        drive_draft_to_completion(&mut session);
        session.start_draft_game(&start).unwrap();
        assert!(session.human_turn());
        let same_deal = session.game.log.initial_hands.clone();
        let same_game = session.game.log.initial_state_hash.clone();
        let old_revision = session.timed_work_revision().unwrap();
        let started = session.clock.turn_started_ms.unwrap();
        session
            .commit_expired_work_clock(started + 300_001)
            .unwrap();
        assert_eq!(session.clock.players[0].timeouts, 1);

        session.start_draft(&draft).unwrap();
        drive_draft_to_completion(&mut session);
        session.start_draft_game(&start).unwrap();
        assert_eq!(session.game.log.initial_hands, same_deal);
        assert_eq!(session.game.log.initial_state_hash, same_game);
        assert_ne!(
            session.timed_work_revision().as_deref(),
            Some(old_revision.as_str())
        );
        assert_eq!(session.clock.players[0].timeouts, 0);
        assert!(session.clock.events.is_empty());
        assert_eq!(session.clock.players[0].remaining_ms, 300_000);
        assert_eq!(session.clock.active_player, Some(0));

        let mut four_players = draft;
        four_players["players"] = json!(4);
        session.start_draft(&four_players).unwrap();
        drive_draft_to_completion(&mut session);
        assert!(session
            .start_draft_game(&json!({"clock_preset":"invalid"}))
            .is_err());
        session.start_draft_game(&start).unwrap();
        assert_eq!(session.game.public.players.len(), 4);
        assert_eq!(session.clock.players.len(), 4);
        assert!(session.clock.events.is_empty());
        let before = session.game.state_hash();
        let draft_view = session.draft_view().unwrap();
        let save = session.export_save().unwrap();
        let mut restored = seeded_session(80);
        restored.import_save(&save).unwrap();
        assert_eq!(restored.game.state_hash(), before);
        assert_eq!(restored.clock.players.len(), 4);
        assert_eq!(restored.clock.mode, session.clock.mode);
        assert_eq!(restored.draft_view().unwrap(), draft_view);

        restored.start_draft(&four_players).unwrap();
        drive_draft_to_completion(&mut restored);
        restored.start_draft_game(&json!({"seed": 72})).unwrap();
        assert_eq!(restored.clock.mode, ClockMode::Unlimited);
        assert!(restored.timed_work_revision().is_none());
        assert!(restored.clock.events.is_empty());
    }

    #[test]
    fn a_draft_game_save_restores_observation_history_and_replays() {
        let mut session = seeded_session(55);
        session
            .start_draft(&json!({
                "mode":"draft_7_7", "players":2, "seed":606,
                "direction_occupation":"right", "direction_minor":"right",
                "occupation_phase_first":true
            }))
            .unwrap();
        drive_draft_to_completion(&mut session);
        session.start_draft_game(&json!({})).unwrap();
        play_turns(&mut session, 6);

        let before = session.draft_view().unwrap();
        assert!(before["history"]
            .as_array()
            .is_some_and(|history| !history.is_empty()));
        let before_view = serde_json::to_string(&before).unwrap();
        for marker in hidden_info_markers() {
            assert!(
                !before_view.contains(&marker),
                "observation leaks hidden key {marker}: {before_view}"
            );
        }
        let hash = session.game.state_hash();

        let save = session.export_save().unwrap();
        assert!(save.get("draft").is_some(), "draft sidecar must be saved");

        // A fresh process must restore the game and the observation history.
        let mut restored = seeded_session(9);
        restored
            .import_save(&json!({ "save": save.clone() }))
            .unwrap();
        assert_eq!(restored.game.state_hash(), hash);
        assert_eq!(restored.draft_view().unwrap(), before);
        let restored_view = serde_json::to_string(&restored.draft_view().unwrap()).unwrap();
        for marker in hidden_info_markers() {
            assert!(
                !restored_view.contains(&marker),
                "restored observation leaks hidden key {marker}: {restored_view}"
            );
        }
        // The opponent's full final hand must not appear in the viewer's observation.
        let opponent_hand = &restored.game.cards.hands[1];
        let opponent_hand_json = serde_json::to_string(opponent_hand).unwrap();
        assert!(!restored_view.contains(&opponent_hand_json));

        // Replay from the recorded setup reproduces the restored state exactly.
        let replay = crate::model::Game::replay_with_setup_and_start_player(
            restored.game.config.clone(),
            (*restored.game.card_set).clone(),
            restored.game.log.initial_hands.clone(),
            restored.game.log.initial_start_player_override,
            &restored.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.state_hash(), hash);

        // A tampered draft sidecar is rejected and leaves the running session alone.
        let mut tampered = save.clone();
        tampered["draft"]["state"]["seed"] = json!(123456u64);
        let err = seeded_session(9)
            .import_save(&json!({ "save": tampered }))
            .unwrap_err();
        assert!(err.contains("ドラフト"), "unexpected error: {err}");
    }

    #[test]
    fn save_upload_limit_is_specific_to_the_load_endpoint() {
        assert_eq!(request_body_limit("/api/load"), MAX_LOAD_BODY);
        assert_eq!(request_body_limit("/api/save"), MAX_BODY);
        assert_eq!(request_body_limit("/api/play"), MAX_BODY);
    }

    #[test]
    fn four_player_endgame_save_fits_the_bounded_load_limit() {
        let mut session = Session::new(Config {
            players: 4,
            seed: 66,
            additional_action_space_enabled: false,
        })
        .unwrap();
        for _ in 0..1500 {
            if session.game.public.finished {
                break;
            }
            play_turns(&mut session, 1);
        }
        assert!(
            session.game.public.finished,
            "four player match did not finish"
        );
        let save = session.export_save().unwrap();
        let text = serde_json::to_string_pretty(&save).unwrap();
        assert!(
            text.len() <= request_body_limit("/api/load"),
            "four-player endgame save is {} bytes",
            text.len()
        );
        let mut reloaded = seeded_session(9);
        reloaded.import_save(&save).unwrap();
        assert_eq!(reloaded.game.state_hash(), session.game.state_hash());
    }

    #[test]
    fn a_corrupted_save_is_rejected_without_touching_the_session() {
        let mut session = seeded_session(46);
        play_turns(&mut session, 8);
        let hash = session.game.state_hash();
        for broken in [
            json!({"save": "not an object"}),
            json!({"save": {}}),
            json!({"save": {"format": "other", "schema_version": 1}}),
            json!({"save": {"format": "agricola-web-save", "schema_version": 99}}),
            json!({"save": {"format": "agricola-web-save", "schema_version": 1}}),
            json!({}),
        ] {
            assert!(session.import_save(&broken).is_err(), "{broken}");
            assert_eq!(session.game.state_hash(), hash, "{broken}");
        }
    }

    #[test]
    fn a_tampered_save_is_rejected_by_the_engine_validation() {
        let mut session = seeded_session(47);
        play_turns(&mut session, 10);
        let save = session.export_save().unwrap();
        let mut tampered = save.clone();
        // Give the human free food without any logged action: the event chain
        // no longer reproduces the stored state.
        let food = tampered["game"]["public"]["players"][0]["supply"]["food"]
            .as_i64()
            .unwrap_or(0);
        tampered["game"]["public"]["players"][0]["supply"]["food"] = json!(food + 5);
        let hash = session.game.state_hash();
        let error = session.import_save(&json!({"save": tampered})).unwrap_err();
        assert!(
            error.contains("保存データが不正") || error.contains("replay"),
            "unexpected error: {error}"
        );
        assert_eq!(
            session.game.state_hash(),
            hash,
            "a rejected save changes nothing"
        );
    }

    #[test]
    fn a023_web_offer_includes_major_and_minor_choices_and_maps_the_minor_index() {
        use std::collections::BTreeMap;

        let cost = BTreeMap::from([(crate::model::Good::Stone, 1)]);
        let offer = ConstructionOffer::StoneCompany {
            majors: vec![crate::pending::ImprovementOption {
                index: 0,
                improvement_id: "Well".to_owned(),
                cost: cost.clone(),
                costs_stone: true,
            }],
            minors: vec![crate::pending::MinorImprovementOption {
                card_id: "A023_TEST_STONE_MINOR".to_owned(),
                cost,
            }],
        };
        let decision = offer.decision(23);
        assert_eq!(decision["type"], "a023_improvement_action");
        assert_eq!(decision["options"].as_array().unwrap().len(), 2);
        assert_eq!(decision["options"][0]["kind"], "major");
        assert_eq!(decision["options"][1]["kind"], "minor");
        assert_eq!(
            offer.resolve(
                &json!({"decision_id":23,"kind":"minor","id":"A023_TEST_STONE_MINOR"}),
                23,
            ),
            Ok(PendingResolution::ImprovementAction {
                improvement_index: 1
            })
        );
        assert!(offer
            .resolve(
                &json!({"decision_id":23,"kind":"minor","id":"NOT_OFFERED"}),
                23,
            )
            .is_err());
    }

    #[test]
    fn a_save_name_is_a_safe_file_name() {
        let session = seeded_session(48);
        let name = session.save_name();
        assert!(name.starts_with("agricola-2p-seed48-round1"), "{name}");
        assert!(!name.contains('/') && !name.contains('\\'), "{name}");
    }
}

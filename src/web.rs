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
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

mod decisions;
mod draft_save;
mod mushroom;
mod paid_plow;
use decisions::{
    b087_answer, b087_offer, c060_answer, c060_before_bake_offer, c138_answer, c138_offer,
    e082_answer, e082_choice, e082_offer, e146_answer, e146_offer,
};
use draft_save::DraftCheckpointStore;
use mushroom::{MushroomSequence, MushroomWork};
use paid_plow::{plow_sites, PaidPlowOffer};

/// A061's quote uses the same played-card parameters and baking gate as
/// authoritative feeding, evaluated on the after-field-phase player.
fn web_feeding_hints(player: &crate::model::Player, card_set: &CardSet) -> Value {
    let mut view = serde_json::to_value(crate::hints::feeding_hints(player)).unwrap_or(Value::Null);
    if crate::harvest::a061_winnowing_fan_terms(player, card_set).is_some() {
        view["a061_bake_available"] = json!(true);
    }
    if player.played_cards.iter().any(|id| id == "A118") && !player.c108_next_harvest_skip.armed {
        let max_buys = player.supply.food.min(crate::harvest::A118_MAX_WOOD_BUYS);
        view["a118_wood_buys"] = json!(max_buys);
    }
    if !player.c108_next_harvest_skip.armed {
        if player.played_cards.iter().any(|id| id == "C034") && player.supply.reed >= 1 {
            view["c034_reed_exchange_available"] = json!(true);
        }
        if player.played_cards.iter().any(|id| id == "C055") {
            let mut options = Vec::new();
            if player.supply.get(Good::Wood) >= 1 {
                options.push((Good::Wood, 2_u32));
            }
            if player.supply.get(Good::Clay) >= 1 {
                options.push((Good::Clay, 2_u32));
            }
            if player.supply.get(Good::Stone) >= 1 {
                options.push((Good::Stone, 3_u32));
            }
            if !options.is_empty() {
                view["c055_convert_options"] = json!(options);
            }
        }
        // C049 ビール屋台 (Beer Stall): at each harvest's feeding phase the owner
        // may exchange 1 grain for 5 food per empty stable outside fences. The
        // real executor clamps a larger request at both the stable count and the
        // grain on hand, so the feeding form offers the same ceiling instead of a
        // number the engine would silently reduce. Absent when nothing can be
        // converted, matching the other optional-exchange hints.
        if player.played_cards.iter().any(|id| id == "C049") {
            let max_buys =
                crate::harvest::c049_unfenced_empty_stables(player).min(player.supply.grain);
            if max_buys > 0 {
                view["c049_buys_max"] = json!(max_buys);
            }
        }
    }
    if crate::harvest::c139_feeding_units_available(player, card_set).is_some() {
        let mut quote = player.clone();
        crate::harvest::apply_automatic_feeding_gains(&mut quote, &card_set.definitions);
        view["c139_reed_units_available"] = json!(quote.supply.reed);
    }
    // E091's geometry is available before feeding; final affordability and
    // actual use of Joinery are validated by the feeding executor.
    if player.played_cards.iter().any(|id| id == "E091")
        && !player.c108_next_harvest_skip.armed
        && player.improvements.contains(&Improvement::Joinery)
    {
        let mut quote = player.clone();
        quote.supply.food = quote.field_tile_food_cost_per_tile;
        let sites = crate::sow_hooks::valid_plow_sites_for_player(&quote);
        if !sites.is_empty() {
            view["e091_plow_sites"] = json!(sites);
            view["e091_plow_food_cost"] = json!(1 + player.field_tile_food_cost_per_tile);
        }
    }
    // D084 飼料ペレット (Feed Pellets): each feeding phase the owner may
    // turn 1 vegetable into 1 animal of an already-owned type that can be
    // placed. Only the legal animal types are offered.
    if !player.c108_next_harvest_skip.armed
        && player.played_cards.iter().any(|id| id == "D084")
        && player.supply.vegetable >= 1
    {
        let animals = crate::harvest::d084_placeable_animals(player);
        if !animals.is_empty() {
            view["d084_animals"] = json!(animals);
        }
    }
    // C105 かご運び (Basket Carrier): once per harvest, 2 food buys
    // 1 wood + 1 reed + 1 grain. Offered only while the owner can pay.
    if player.played_cards.iter().any(|id| id == "C105")
        && !player.c108_next_harvest_skip.armed
        && player.supply.food >= 2
    {
        view["c105_basket_carrier_purchase_available"] = json!(true);
    }
    view
}

// D113 counts field tokens, not grain in supply (C105, E112 and other
// bonuses are not field receipts). Quote the standing pre-field tokens and
// actual card-field harvest events; the browser adjusts its field choices
// before submitting the existing authoritative FeedingPlan.
fn d113_field_quote(owner: &crate::model::Player, card_set: &CardSet) -> Option<Value> {
    if owner.c108_next_harvest_skip.armed
        || card_set.definition("D113").is_none()
        || !owner.played_cards.iter().any(|id| id == "D113")
    {
        return None;
    }
    let fields: Vec<Value> = owner
        .farm
        .iter()
        .enumerate()
        .filter_map(|(cell, entry)| match &entry.tile {
            crate::model::Tile::Field {
                crop: Some(crate::model::Crop::Grain),
                remaining,
            } if *remaining > 0 => Some(json!({"cell":cell,"remaining":remaining})),
            _ => None,
        })
        .collect();
    let mut projected = owner.clone();
    let mut card_grain = 0;
    let mut card_last_grain = 0;
    for event in crate::card_field::harvest_card_fields(&mut projected) {
        if event.good == Good::Grain {
            card_grain += event.amount;
            if event.removed_last_good {
                card_last_grain += event.amount;
            }
        }
    }
    if fields.is_empty() && card_grain == 0 {
        return None;
    }
    Some(json!({"fields":fields,"card_grain":card_grain,"card_last_grain":card_last_grain}))
}

/// A166 草干し (Haydryer): the optional before-harvest cattle purchase and
/// the concrete placement plans the owner can choose in the feeding form.
fn web_a166_cattle_buy_options(owner: &crate::model::Player, card_set: &CardSet) -> Option<Value> {
    use crate::engine::{AnimalPlan, CardAnimalMove};
    let (base_food, discount_per_pasture) = owner.played_cards.iter().find_map(|id| {
        card_set.definition(id).and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::HarvestStartBuyAnimalPerPasture {
                    animal,
                    base_food,
                    discount_per_pasture,
                } if *animal == crate::model::Animal::Cattle => {
                    Some((*base_food, *discount_per_pasture))
                }
                _ => None,
            })
        })
    })?;
    let cost =
        base_food.saturating_sub(discount_per_pasture.saturating_mul(owner.pastures.len() as u32));
    if owner.supply.food < cost {
        return None;
    }
    let empty = AnimalPlan::discard_all(crate::model::Animal::Cattle, 0);
    let mut options: Vec<Value> = Vec::new();
    let mut offer = |label: String, plan: AnimalPlan| {
        if crate::engine::place_animals(&mut owner.clone(), &plan, 1, &card_set.definitions).is_ok()
        {
            options.push(json!({ "label": label, "plan": plan }));
        }
    };
    let mut pet = empty.clone();
    pet.pet = true;
    offer("家で飼う".to_owned(), pet);
    for pasture in &owner.pastures {
        let mut plan = empty.clone();
        plan.to_pastures.push((pasture.id, 1));
        offer(format!("牧場{}で飼う", pasture.id + 1), plan);
    }
    for (index, cell) in owner.farm.iter().enumerate() {
        if cell.stable {
            let mut plan = empty.clone();
            plan.to_stables.push(index);
            offer(format!("厩{}で飼う", index + 1), plan);
        }
    }
    for holding in &owner.card_animal_holdings {
        let mut plan = empty.clone();
        plan.to_cards.push(CardAnimalMove {
            card_id: holding.card_id.clone(),
            quantity: 1,
        });
        offer(format!("{}の上に置く", holding.card_id), plan);
    }
    let mut cooked = empty;
    cooked.cook = 1;
    offer("食料にする".to_owned(), cooked);
    offer(
        "返す".to_owned(),
        AnimalPlan::discard_all(crate::model::Animal::Cattle, 1),
    );
    if options.is_empty() {
        return None;
    }
    Some(json!({ "cost": cost, "options": options }))
}

/// Quote the existing breeding plan's optional E090 payment against the
/// actual post-feeding player. No change to the authoritative game state.
fn web_breeding_hints(player: &crate::model::Player) -> Value {
    let hints = crate::hints::breeding_hints(player);
    let e090_available = hints.eligible.len() >= 2
        && player.played_cards.iter().any(|id| id == "E090")
        && player.supply.food >= 1
        && {
            let mut plan = BreedingPlan::simple(player);
            plan.e090_plows = 1;
            plan.apply(&mut player.clone()).is_ok()
        };
    let mut view = serde_json::to_value(hints).unwrap_or(Value::Null);
    if e090_available {
        view["e090_plow_available"] = json!(true);
    }
    view
}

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
    // C041/C054 harvest SpendResource offers already answered in the Web
    // session, keyed by card id and the harvest round, plus the selected
    // option waiting for the feeding plan submission (C054).
    harvest_spend_done: Vec<(String, u8)>,
    harvest_spend_choices: Vec<(String, usize)>,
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
        source_card: String,
    },
    CubeCutter(CubeCutterHarvest),
    Feeding(HarvestWork),
    Breeding(HarvestWork, Vec<FeedingPlan>),
    /// C124 石材輸入業者 (Stone Importer) shape: the breeding-phase optional
    /// purchase offered before the breeding plan is confirmed. Mirrors
    /// `Breeding`, while carrying the pending yes/no answer that the engine's
    /// `HarvestDecisionWindow`(breeding_buy) offer resolves once the plan
    /// submission runs the harvest.
    BreedingBuy {
        work: HarvestWork,
        feeding: Vec<FeedingPlan>,
        card_id: String,
        cost: u32,
        gain_good: Good,
        gain_amount: u32,
        answer: Option<bool>,
        id: u64,
    },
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
    OccupationPurchase {
        prior: Box<Game>,
        action: Action,
        card_id: String,
        decision_id: u64,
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
    B165GrainFields {
        work: Box<HarvestWork>,
        fields: Vec<usize>,
    },
}

/// Staged real engine state: only the final breeding confirmation adopts it.
#[derive(Clone)]
struct CubeCutterHarvest {
    staged: Box<Game>,
    work: HarvestWork,
    id: Option<u64>,
    feeding: Option<Vec<FeedingPlan>>,
    b165_fields: Vec<usize>,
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
                if matches!(window.offer.card_id.as_str(), "C098" | "B101" | "C029")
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
    fn plays_minor_card(&self, card_id: &str) -> bool {
        match &self.action().detail {
            Detail::PlayMinor { card_id: played }
            | Detail::PlayMinorChoice {
                card_id: played, ..
            }
            | Detail::PlayMinorCostOption {
                card_id: played, ..
            } => played == card_id,
            _ => false,
        }
    }

    fn action(&self) -> &Action {
        match self {
            Self::PaidPlow { prior, .. } => prior.action(),
            Self::Mushroom(work) => &work.action,
            Self::B165GrainFields { work, .. } => work.action(),
            Self::Ordinary(action)
            | Self::NightSchool(action)
            | Self::A073Sow { action, .. }
            | Self::WaresSalesman { action, .. }
            | Self::Furrows { action, .. }
            | Self::PostWorkSequence { action, .. }
            | Self::Construction { action, .. } => action,
        }
    }

    fn into_base(self) -> Self {
        match self {
            Self::B165GrainFields { work, .. } => *work,
            other => other,
        }
    }

    fn b165_fields(&self) -> &[usize] {
        match self {
            Self::B165GrainFields { fields, .. } => fields,
            _ => &[],
        }
    }

    fn apply_b165_fields(&self, plan: &mut FeedingPlan) {
        if plan.b165_grain_fields.is_empty() && !self.b165_fields().is_empty() {
            plan.b165_grain_fields = self.b165_fields().to_vec();
        }
    }

    fn preview(&self, game: &Game, feeding: Option<&[FeedingPlan]>) -> Result<PublicState, String> {
        let mut projected = self.final_work_projection(game)?;
        let fields = self.b165_fields();
        if fields.is_empty() {
            return projected.project_harvest_after_final_work(feeding);
        }
        if let Some(feeding) = feeding {
            let mut plans = feeding.to_vec();
            if let Some(plan) = plans.first_mut() {
                if plan.b165_grain_fields.is_empty() {
                    plan.b165_grain_fields = fields.to_vec();
                }
            }
            return projected.project_harvest_after_final_work(Some(&plans));
        }
        projected.prepare_pre_harvest()?;
        let mut plans = vec![FeedingPlan::default(); game.config.players];
        if let Some(plan) = plans.first_mut() {
            plan.b165_grain_fields = fields.to_vec();
        }
        projected.apply_before_harvest_plans(&plans)?;
        projected.harvest_fields_for_preview_with_plan(&plans)?;
        Ok(projected.public)
    }

    /// Quote only the actual C070 source field's harvest, not vegetables in
    /// stock or on another field. The cloned card-field receipt must match
    /// the real unconverted field projection, including the last crop.
    /// The ordinary feeding form is quoted before its optional post-field
    /// plan is submitted, so A059's trigger also comes from the true
    /// projected board rather than standing crops after harvest.
    fn feeding_preview_with_receipts(
        &self,
        game: &Game,
    ) -> Result<(PublicState, u32, u32), String> {
        let mut projected = self.final_work_projection(game)?;
        projected.prepare_pre_harvest()?;
        let vegetable_receipt = crate::cards::vegetable_yield(&projected.public.players[0]);
        let owner = &projected.public.players[0];
        let quote = if game.card_set.definition("C070").is_some()
            && owner.played_cards.iter().any(|id| id == "C070")
            && !owner.c108_next_harvest_skip.armed
        {
            let mut clone = owner.clone();
            let receipt: u32 = crate::card_field::harvest_card_fields(&mut clone)
                .iter()
                .filter(|event| {
                    event.card_id == "C070"
                        && event.crop == crate::card_field::CardFieldCrop::Vegetable
                })
                .map(|event| event.amount)
                .sum();
            Some((clone, receipt))
        } else {
            None
        };
        let preview = if self.b165_fields().is_empty() {
            projected.project_harvest_after_preparation(None)?
        } else {
            let mut plans = vec![FeedingPlan::default(); game.config.players];
            if let Some(plan) = plans.first_mut() {
                plan.b165_grain_fields = self.b165_fields().to_vec();
            }
            projected.apply_before_harvest_plans(&plans)?;
            projected.harvest_fields_for_preview_with_plan(&plans)?;
            projected.public.clone()
        };
        let count = quote.map_or(0, |(expected, receipt)| {
            let field = |player: &crate::model::Player| {
                player
                    .card_fields
                    .iter()
                    .find(|field| field.spec.card_id == "C070")
                    .cloned()
            };
            if field(&expected) == field(&preview.players[0]) {
                receipt
            } else {
                0
            }
        });
        Ok((preview, count, vegetable_receipt))
    }

    /// The owner's state immediately before the harvest field phase (after
    /// final-work projection and pre-harvest preparation), used to quote
    /// harvest-start card offers such as A166 against the state the real
    /// pipeline validates them on.
    fn pre_field_owner(&self, game: &Game) -> Option<crate::model::Player> {
        let mut projected = self.final_work_projection(game).ok()?;
        projected.prepare_pre_harvest().ok()?;
        projected.public.players.first().cloned()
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
                    projected.preview_resume_card_before_harvest(answer.clone(), action.space)?,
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
                    | Self::Mushroom(_)
                    | Self::B165GrainFields { .. } => {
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
                    || projected.pending().is_some_and(is_renovation_work_choice)
                    || action.space == Space::Farmland
                    || crate::on_play_real_actions::shelter_work_play(&game.card_set, action)
                    || projected.pending().is_some_and(Game::e097_work_offer)
                    || crate::paper_knife::worker_play_space(Some(action.space))
                    || projected.pending().is_some_and(|p| {
                        c016_fences(p, 0)
                            || livestock_double_options(p).is_some()
                            || e130_discounted_pending(p, 0)
                            || p.a159_joiner_offer().is_some()
                            || p.a150_stagehand_offer().is_some()
                            || p.is_a150_stagehand_child()
                            || p.c167_cattle_buyer_offer().is_some()
                            || p.d149_casual_worker_offer().is_some()
                            || c167_d083_prefix_default(&projected, p).is_some()
                            || p.a132_publican_offer().is_some()
                            || p.a156_buyer_offer().is_some()
                            || p.a154_paymaster_offer().is_some()
                            || p.a128_riparian_builder_offer().is_some()
                            || is_a158_web_offer(p)
                            || nail_basket_fences(p, 0)
                            || cpu_nail_basket_default(p).is_some()
                            || b015_pasture_pending(p, 0)
                            || before_bake_bread_exchange_pending(p, 0)
                            || cpu_before_bake_bread_exchange_default(p).is_some()
                            || c112_exchange_pending(p, 0)
                            || cpu_c112_exchange_default(p).is_some()
                            || c015_fences(p, 0)
                            || build_stable_offer(p, p.id).is_some()
                            || after_bake_bread_exchange_pending(p, 0)
                            || cpu_after_bake_bread_exchange_default(p).is_some()
                            || a048_exchange_pending(p, 0)
                            || cpu_a048_exchange_default(p).is_some()
                            || c042_extra_accumulation_offer(&projected, p.id).is_some()
                            || place_on_other_and_extra_worker_offer(&projected, p.id).is_some()
                            || d096_improvement_offer(p, p.id).is_some()
                            || d027_swap_view(p, p.id).is_some()
                            || after_worker_optional_offer(p, p.id).is_some()
                            || c072_improvement_offer(p, p.id).is_some()
                            || c057_crudite_offer(p, p.id).is_some()
                            || e053_final_work_offer(p, action.space)
                            || e103_final_work_offer(p, action.space)
                            || b152_junior_artist_offer(p, p.id).is_some()
                            || b150_move_offer_view(p, p.id).is_some()
                            || a096_entry(p).is_some()
                            || p.is_a092_adopt_newborn_offer()
                            || matches!(
                                &p.kind,
                                PendingKind::ChooseGain { source_card, .. }
                                    if matches!(source_card.as_str(), "A086" | "E022")
                            )
                            || matches!(
                                &p.kind,
                                PendingKind::PlowFields { source_card, .. }
                                    if matches!(source_card.as_str(), "A091" | "B091" | "D001" | "D090" | "E019" | "E128" | "E004")
                            )
                            || matches!(&p.kind, PendingKind::NightLoot { source_card, .. } if source_card == "E005")
                            || a137_take_other_accumulation_offer(p, p.id).is_some()
                            || a147_animal_purchase_offer(&projected, p.id).is_some()
                            || a027_oven_offer(p, p.id).is_some()
                            || b003_moonshine_view(p, p.id).is_some()
                            || b009_choice_view(p, p.id).is_some()
                            || b027_workshop_view(p, p.id).is_some()
                            || d092_growth_offer(p, p.id).is_some()
                            || p.is_c003_offer()
                            || c147_animal_options(&projected, p).is_some()
                            || p.is_c147_d164_cattle_order()
                            || a167_d074_order(p)
                            || cpu_c147_work_default(&projected, p).is_some()
                            || matches!(&p.kind, PendingKind::C152PuppeteerInterrupt { .. })
                            || matches!(
                                &p.kind,
                                PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
                            )
                            || matches!(
                                &p.kind,
                                PendingKind::AfterCraftImprovementPlayOccupation { .. }
                            )
                            || renovate_offer_view(&projected, p, p.id).is_some()
                            || c146_offer(p, p.id).is_some()
                            || c153_offer(p, p.id).is_some()
                            || d161_offer(p, p.id).is_some()
                            || matches!(&p.kind, PendingKind::PlaceTriggeredReservedStable { .. })
                            || p.is_c138_day_laborer_offer()
                            || p.is_b087_build_or_renovate_offer()
                            || e146_offer(p, p.id).is_some()
                            || p.is_e082_exchange_offer()
                            || is_e106_offer(p)
                            || is_b167_offer(p)
                            || is_e148_reserve_stables(p)
                            || p.is_d093_return_placed_person_home_offer()
                            || crate::paper_knife::web_sequence_offer(&projected, p).is_some()
                            || crate::baking_capability::typed_bake_grant_is_genuine(&projected, p)
                            || crate::baking_capability::registered_legacy_bake_pending(
                                &projected, p,
                            )
                            || crate::baking_capability::oven_cottar_pending(p)
                            || crate::baking_capability::site_manager_registered_parent(
                                &projected, p,
                            )
                            || crate::baking_capability::registered_b130_sibling_pending(
                                &projected, p,
                            )
                            || (decisions::c060_payload(p).is_some()
                                && p.context.get("c025_before_bake").is_some())
                            || matches!(
                                &p.kind,
                                PendingKind::ChooseTriggerOrder {
                                    site: crate::registry::EventKind::AfterBakeBread,
                                    ..
                                }
                            )
                            || crate::cards::per_card_generated::c080::web_sequence_pending(
                                &projected, p,
                            )
                            || cpu_renovation_prefix_default(&projected, p).is_some()
                            || p.cpu_renovation_owner_choice_default().is_some()
                            // A111 壁装飾人 / A115 森林官: queue_or_apply が
                            // 最終ワーカーで staging する 2 種の決択は、resume
                            // （preview_resume_post_work_sequence）と offer
                            // （post_work_sequence_offer）が対応済みのため、
                            // 射影側の許可リストも staging 側と同じ条件で通す。
                            || (p.player == 0
                                && matches!(
                                    &p.kind,
                                    PendingKind::SowOneField { .. }
                                        | PendingKind::A111RoomBuildRoundFood { .. }
                                ))
                    }))
                {
                    return Err("収穫前の追加効果を再現できません。".into());
                }
                for answer in answers {
                    if !matches!(step, Transition::Paused(_))
                        || !post_work_sequence_accepts_answer(&projected, action.space, answer)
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
            Self::B165GrainFields { work, .. } => work.final_work_projection(game),
        }
    }
}

type StockProtectorOrder<'a> = (&'a [(String, usize, String)], u64);

fn e096_entry(pending: &PendingDecision) -> Option<usize> {
    use crate::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
    if pending.player != 0 {
        return None;
    }
    let PendingKind::RoundSpace { round: 1, entries } = &pending.kind else {
        return None;
    };
    entries.iter().position(|entry| {
        entry.card_id == "E096"
            && matches!(&entry.payload, RoundSpacePayload::Marker)
            && matches!(&entry.action, Some(RoundSpaceAction::ChooseAction { options })
                if options.as_slice() == [RoundSpaceGrantedAction::FreeOccupation])
    })
}

fn b097_entry(pending: &PendingDecision) -> Option<usize> {
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        return None;
    };
    if pending.player != 0 {
        return None;
    }
    entries.iter().position(|entry| entry.card_id == "B097")
}

// Quote the existing registered baking sources, and retain only those for
// which a one-grain full action or reservation dry run is actually legal.
fn c140_baking_source_hints(game: &Game, mut legal: impl FnMut(Detail) -> bool) -> Vec<Value> {
    let player = &game.public.players[0];
    if !crate::alt_action_access::c140_registered_substitute_available(
        game.card_set.card_set(),
        player,
    ) {
        return Vec::new();
    }
    crate::baking_capability::owned_baking_sources(&game.card_set.definitions, player)
        .into_iter()
        .filter_map(|source| {
            let profile = source.profile()?;
            let detail = Detail::BakeWithSources {
                baking: vec![crate::baking_capability::BakingSourceAllocation { source, grain: 1 }],
            };
            legal(detail).then(|| {
                json!({
                    "source": source, "max_grain": profile.max_grain,
                    "food_per_grain": profile.food_per_grain,
                })
            })
        })
        .collect()
}

fn c140_work_baking_hints(game: &Game, space: Space) -> Vec<Value> {
    c140_baking_source_hints(game, |detail| {
        let validates = |detail| game.validate_action(&Action { space, detail }).is_ok();
        match space {
            Space::MeetingPlace | Space::MajorImprovement => validates(detail),
            Space::HouseRedevelopment => {
                validates(detail.clone())
                    || validates(Detail::WithConstructionPayment {
                        detail: Box::new(detail.clone()),
                        payment: crate::engine::ConstructionPayment::Renovation,
                    })
                    || game
                        .worker_renovation_quotes(space)
                        .into_iter()
                        .any(|quote| {
                            [false, true].into_iter().any(|with_wood| {
                                validates(Detail::WithConstructionPayment {
                                    detail: Box::new(detail.clone()),
                                    payment: crate::engine::ConstructionPayment::RenovationTo {
                                        target: quote.target,
                                        with_wood,
                                    },
                                })
                            })
                        })
            }
            _ => false,
        }
    })
}

fn c140_round_space_baking_hints(game: &Game, entry: usize) -> Vec<Value> {
    c140_baking_source_hints(game, |detail| {
        game.clone()
            .resolve_pending_and_resume(PendingResolution::RoundSpace {
                entry,
                detail: Some(detail),
            })
            .is_ok()
    })
}

// B097 Scholar: dry-run each hand branch against the actual reservation
// (occupation branch pays the 1-food fee through the B097 gate in
// execute_round_space_delivery) and offer only resolutions that succeed.
fn b097_options(game: &Game, entry: usize) -> Vec<(String, Detail)> {
    use crate::cards::CardKind;
    let mut options = Vec::new();
    for id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(id) else {
            continue;
        };
        let detail = match card.kind {
            CardKind::Occupation => Detail::PlayOccupation {
                card_id: id.clone(),
            },
            CardKind::MinorImprovement => Detail::PlayMinor {
                card_id: id.clone(),
            },
            _ => continue,
        };
        let answer = PendingResolution::RoundSpace {
            entry,
            detail: Some(detail.clone()),
        };
        if game.clone().resolve_pending_and_resume(answer).is_ok() {
            options.push((id.clone(), detail));
        }
    }
    options
}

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
                    match (id.as_str(), option) {
                        ("E052", 0) => "E052（葦1＋木1）".to_owned(),
                        ("E052", 1) => "E052（葦1＋粘土1）".to_owned(),
                        _ => format!("{id}（選択肢{}）", option + 1),
                    },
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

// A090 鋤職人 (Plow Driver): the stone-house round-start paid plow uses the
// same owner-choice reservation shape as D091. The human owner picks a legal
// cell or declines; the printed 1 food is paid only on acceptance.
fn a090_entry(pending: &crate::pending::PendingDecision, current: u8) -> Option<(usize, u32)> {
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
            Some(RoundSpaceAction::Plow { food_cost })
                if entry.card_id == "A090"
                    && matches!(entry.payload, RoundSpacePayload::FieldTile) =>
            {
                Some((index, food_cost))
            }
            _ => None,
        })
}

fn a090_offer(game: &Game) -> Option<(u64, usize, u32, Vec<usize>)> {
    let pending = game.pending().filter(|pending| pending.player == 0)?;
    let (index, food_cost) = a090_entry(pending, game.public.round)?;
    let player = &game.public.players[0];
    let cells = if player.supply.food < food_cost {
        Vec::new()
    } else {
        (0..crate::model::FARM_CELLS)
            .filter(|&cell| {
                let mut preview = player.clone();
                preview.supply.pay(Good::Food, food_cost).is_ok()
                    && crate::engine::plow_at(&mut preview, cell, true).is_ok()
            })
            .collect()
    };
    Some((pending.id, index, food_cost, cells))
}

/// The exact same paid-plow reservation must drive both presentation and
/// answer routing. Keep the existing D091-first UI precedence when A090
/// and D091 are grouped in one RoundSpace pending decision.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PaidRoundPlowSource {
    D091,
    A090,
}

struct PaidRoundPlowOffer {
    source: PaidRoundPlowSource,
    id: u64,
    entry: usize,
    cost: u32,
    cells: Vec<usize>,
}

fn paid_round_plow_offer(game: &Game) -> Option<PaidRoundPlowOffer> {
    let (source, (id, entry, cost, cells)) = d091_offer(game)
        .map(|offer| (PaidRoundPlowSource::D091, offer))
        .or_else(|| a090_offer(game).map(|offer| (PaidRoundPlowSource::A090, offer)))?;
    Some(PaidRoundPlowOffer {
        source,
        id,
        entry,
        cost,
        cells,
    })
}

// A096 受注生産職人 (Task Artisan): the granted Minor Improvement action
// from the printed on-play and quarry-reveal effects. The engine queues a
// round-space reservation; the owner picks a playable Minor Improvement from
// hand or declines it.
fn a096_entry(pending: &PendingDecision) -> Option<usize> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        return None;
    };
    entries.iter().position(|entry| entry.card_id == "A096")
}

fn round_space_minor_entry(pending: &PendingDecision, card_id: &str) -> Option<usize> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        return None;
    };
    entries.iter().position(|entry| entry.card_id == card_id)
}

fn b093_entry(pending: &PendingDecision) -> Option<usize> {
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        return None;
    };
    if pending.player != 0 {
        return None;
    }
    entries
        .iter()
        .position(|entry| entry.card_id == "B093" && entry.action.is_some())
}

fn b108_bake_view(game: &Game, _decision: &PendingDecision, id: u64) -> Value {
    let owner = &game.public.players[0];
    let sources = crate::baking_capability::owned_baking_sources(&game.card_set.definitions, owner);
    json!({
        "type": "registered_bake_grant",
        "player": 0,
        "source_card": "B108",
        "decision_id": id,
        "sibling": false,
        "major_oven": false,
        "can_accept": !sources.is_empty(),
        "sources": sources.into_iter().filter_map(|source| source.profile().map(|profile| json!({
            "source": source,
            "max_grain": profile.max_grain,
            "food_per_grain": profile.food_per_grain,
        }))).collect::<Vec<_>>(),
    })
}

fn a096_options(game: &Game, entry: usize) -> Vec<(String, Detail)> {
    use crate::cards::CardKind;
    let mut options = Vec::new();
    for id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(id) else {
            continue;
        };
        if card.kind != CardKind::MinorImprovement {
            continue;
        }
        let detail = Detail::PlayMinor {
            card_id: id.clone(),
        };
        let answer = PendingResolution::RoundSpace {
            entry,
            detail: Some(detail.clone()),
        };
        if game.clone().resolve_pending_and_resume(answer).is_ok() {
            options.push((id.clone(), detail));
        }
    }
    options
}

fn a096_view(game: &Game, entry: usize, id: u64) -> Value {
    let options: Vec<_> = a096_options(game, entry)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    json!({
        "type": "a096_minor",
        "decision_id": id,
        "source_card": "A096",
        "options": options,
    })
}

fn a092_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_a092_adopt_newborn_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    Some(json!({
        "type": "a092_adopt_newborn",
        "decision_id": id,
        "source_card": "A092",
        "player": 0,
        "food_cost": payload["food_cost"],
    }))
}

fn a092_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if a092_offer(pending, id).is_none() {
        return Err("現在の養父母の選択ではありません。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("食料を払って新生児を働かせるか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"confirmed": confirmed}),
    })
}

fn b085_center_stable_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_b085_center_stable_offer() {
        return None;
    }
    Some(json!({
        "type": "b085_center_stable",
        "decision_id": id,
        "source_card": "B085",
        "player": 0,
    }))
}

fn b085_center_stable_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if b085_center_stable_offer(pending, id).is_none() {
        return Err("現在の作手の選択ではありません。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("中心の厩を建てるか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"confirmed": confirmed}),
    })
}

fn a076_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A076"
        || payload.get("type").and_then(Value::as_str) != Some("a076_work_phase_start_exchange")
    {
        return None;
    }
    Some(json!({
        "type": "a076_work_phase_start_exchange",
        "decision_id": id,
        "source_card": "A076",
        "player": 0,
        "give": payload["give"],
        "give_amount": payload["give_amount"],
        "receive": payload["receive"],
    }))
}

fn a076_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if a076_offer(pending, id).is_none() {
        return Err("現在のわら粘土の選択ではありません。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("交換を適用するか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"confirmed": confirmed}),
    })
}

fn c103_round_start_exchange_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "C103"
        || payload.get("type").and_then(Value::as_str) != Some("c103_round_start_exchange")
    {
        return None;
    }
    Some(json!({
        "type": "c103_round_start_exchange",
        "decision_id": id,
        "source_card": "C103",
        "player": 0,
        "options": payload.get("options").cloned().unwrap_or(json!([])),
    }))
}

fn c103_round_start_exchange_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if c103_round_start_exchange_offer(pending, id).is_none() {
        return Err("現在の青果商の交換ではありません。".into());
    }
    if input.get("decline").and_then(Value::as_bool) == Some(true) {
        return Ok(PendingResolution::Custom {
            payload: json!({"choice": "decline"}),
        });
    }
    let option_index = input
        .get("option_index")
        .and_then(Value::as_u64)
        .ok_or("交換を選ぶか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"choice": "accept", "option_index": option_index}),
    })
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

/// D069 小温室's optional round-start purchase: returns the human pending
/// decision id, the matching queued entry, its food cost, and whether food is
/// available to confirm it.
/// B014 鷹の塔's round-12 free stone-house room reservation. Only offered
/// while the owner lives in a stone house; otherwise the engine's printed
/// discard branch applies.
fn b014_offer(game: &Game) -> Option<(u64, usize)> {
    use crate::model::{House, RoundSpaceAction, RoundSpacePayload};
    let pending = game.pending().filter(|pending| pending.player == 0)?;
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        return None;
    };
    if *round != game.public.round || game.public.players.first()?.house != House::Stone {
        return None;
    }
    entries.iter().enumerate().find_map(|(index, entry)| {
        (entry.card_id == "B014"
            && matches!(entry.payload, RoundSpacePayload::Room)
            && matches!(
                entry.action,
                Some(RoundSpaceAction::BuildRoom {
                    required_house: Some(House::Stone)
                })
            ))
        .then_some((pending.id, index))
    })
}

/// B014 鷹の塔's printed "discard otherwise" branch: the round-12 marker is
/// offered to the human as a supported decision when the owner does not live
/// in a stone house. The only answer is to discard it.
fn b014_discard_offer(game: &Game) -> Option<(u64, usize)> {
    use crate::model::{House, RoundSpaceAction, RoundSpacePayload};
    let pending = game.pending().filter(|pending| pending.player == 0)?;
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        return None;
    };
    if *round != game.public.round || game.public.players.first()?.house == House::Stone {
        return None;
    }
    entries.iter().enumerate().find_map(|(index, entry)| {
        (entry.card_id == "B014"
            && matches!(entry.payload, RoundSpacePayload::Room)
            && matches!(
                entry.action,
                Some(RoundSpaceAction::BuildRoom {
                    required_house: Some(House::Stone)
                })
            ))
        .then_some((pending.id, index))
    })
}

fn b014_room_cells(game: &Game, entry: usize) -> Vec<usize> {
    (0..crate::model::FARM_CELLS)
        .filter(|&cell| {
            game.clone()
                .resolve_pending_and_resume(PendingResolution::RoundSpace {
                    entry,
                    detail: Some(Detail::Build {
                        rooms: vec![cell],
                        stables: vec![],
                    }),
                })
                .is_ok()
        })
        .collect()
}

fn d069_offer(game: &Game) -> Option<(u64, usize, u32, bool)> {
    use crate::model::{RoundSpaceAction, RoundSpacePayload};
    let pending = game.pending().filter(|pending| pending.player == 0)?;
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        return None;
    };
    if *round != game.public.round {
        return None;
    }
    let (entry, food_cost) = entries.iter().enumerate().find_map(|(index, entry)| {
        if entry.card_id != "D069" {
            return None;
        }
        if !matches!(
            entry.payload,
            RoundSpacePayload::Good {
                good: crate::model::Good::Vegetable,
                amount: 1,
            }
        ) {
            return None;
        }
        match &entry.action {
            Some(RoundSpaceAction::BuyPayload { food_cost }) => Some((index, *food_cost)),
            _ => None,
        }
    })?;
    let can_buy = game.public.players[0].supply.food >= food_cost;
    Some((pending.id, entry, food_cost, can_buy))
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

/// Issue #3947: generic view for returning-home offers that have no
/// dedicated web view yet. The op payload is exposed verbatim (tagged
/// serde from `ReturningHomeOp`) so the client can render accept/decline,
/// a choice index, an archway target space, or a copied-space detail.
/// Mandatory ops (Gain/GainIf/GrantToOthers/ExtraAction/WorkerlessSpaceUse/
/// GainPointsPerNewbornFromSpace) never pause, so they never reach here,
/// but the variants are still named so the wiring check sees coverage.
fn returning_home_decision_view(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> Option<Value> {
    use crate::returning_home::ReturningHomeOp;
    if pending.player != 0 || !crate::returning_home::is_returning_home_decision(pending) {
        return None;
    }
    let effect = crate::returning_home::returning_home_effect(pending)?;
    let op = serde_json::to_value(&effect.op).ok()?;
    let options = match &effect.op {
        ReturningHomeOp::Choice { options, .. } => serde_json::to_value(options).ok()?,
        ReturningHomeOp::NightSchoolOccupation { choices, .. } => {
            serde_json::to_value(choices).ok()?
        }
        ReturningHomeOp::RelocateArchwayWorker { candidate_spaces }
        | ReturningHomeOp::RelocateFarmlandWorkerOrFood { candidate_spaces } => {
            serde_json::to_value(candidate_spaces).ok()?
        }
        ReturningHomeOp::ApiarySowOneField { options } => serde_json::to_value(options).ok()?,
        // Issue #3907: the copied space itself is the single option. The
        // op payload carries no `options` field (only `space`), so expose
        // `[space]` here instead of a null placeholder.
        ReturningHomeOp::CopyRoundSpace { space } => json!([space]),
        ReturningHomeOp::OptionalPayment { .. } | ReturningHomeOp::PaidFarmlandUse { .. } => {
            op["options"].clone()
        }
        ReturningHomeOp::Gain { .. }
        | ReturningHomeOp::GainIf { .. }
        | ReturningHomeOp::GrantToOthers { .. }
        | ReturningHomeOp::ExtraAction { .. }
        | ReturningHomeOp::WorkerlessSpaceUse { .. }
        | ReturningHomeOp::GainPointsPerNewbornFromSpace { .. } => serde_json::json!([]),
    };
    let mut view = json!({
        "type": "returning_home_decision",
        "player": 0,
        "decision_id": pending.id,
        "source_card": effect.card_id,
        "op": op,
        "options": options,
    });
    // Issue #3907: accepting a copy offer supplies the ordinary action
    // `Detail` for the copied space. The normal play editor reads its
    // per-space hints from the top-level `detail_hints` map, which is
    // only populated on the human's work turn, so attach the hints for
    // the copied space to this decision view instead.
    if let ReturningHomeOp::CopyRoundSpace { space } = &effect.op {
        view["detail_hints"] = copy_round_space_detail_hints(game, *space);
    }
    Some(view)
}

/// Detail hints for the space an A151 copy offer would use, computed as
/// if the deciding player (player 0 in the Web view) were the active
/// player: `detail_hints` keys its payer off `active_player`, which is
/// not necessarily the offer owner during the returning-home phase.
fn copy_round_space_detail_hints(game: &crate::model::Game, space: crate::model::Space) -> Value {
    let mut projected = game.clone();
    projected.public.active_player = 0;
    let hints = projected.detail_hints(space);
    let mut value = serde_json::to_value(&hints).unwrap_or(Value::Null);
    let player = &projected.public.players[0];
    let set = &projected.card_set;
    let quote = match space {
        Space::HouseRedevelopment | Space::FarmRedevelopment => {
            crate::engine::renovation_quote(player, set)
        }
        Space::FarmExpansion => crate::engine::room_quote(player, 0, set),
        _ => None,
    };
    if let Some(quote) = quote {
        value["payment"] = json!(quote);
    }
    if matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment) {
        value["renovation_payments"] = json!(projected.worker_renovation_quotes(space));
    }
    value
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
            if matches!(completion.action.space, Space::Farmland | Space::Cultivation))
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

fn farmland_plow_resolution(input: &Value, offer: &Value) -> Result<PendingResolution, String> {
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
    Ok(PendingResolution::PlowFields { site_indices })
}

fn e005_night_loot_view(pending: &crate::pending::PendingDecision, id: u64) -> Option<Value> {
    let crate::pending::PendingKind::NightLoot {
        source_card,
        available_goods,
        count,
        ..
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0 || source_card != "E005" {
        return None;
    }
    Some(json!({
        "type": "e005_night_loot",
        "player": 0,
        "decision_id": id,
        "source_card": source_card,
        "available_goods": available_goods,
        "count": count,
    }))
}

fn e005_night_loot_resolution(input: &Value, offer: &Value) -> Result<PendingResolution, String> {
    let goods: Vec<Good> = serde_json::from_value(
        input
            .get("goods")
            .cloned()
            .ok_or("取る建築資材を選んでください。")?,
    )
    .map_err(|_| "建築資材の選択が正しくありません。")?;
    let offered: Vec<Good> = serde_json::from_value(offer["available_goods"].clone())
        .map_err(|_| "提示された建築資材がありません。")?;
    if goods.iter().any(|good| !offered.contains(good)) {
        return Err("提示された建築資材を選んでください。".into());
    }
    Ok(PendingResolution::NightLoot { goods })
}

fn preview_resume_post_work_sequence(
    game: &mut Game,
    space: Space,
    choice: PendingResolution,
) -> Result<Transition, String> {
    if game.pending().is_some_and(|p| {
        space == Space::Fencing && c167_d083_prefix_default(game, p).as_ref() == Some(&choice)
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if let PendingResolution::AfterTurnBuildWorkshop { option } = choice {
        return game.preview_resume_workshop(option, space);
    }
    if game
        .pending()
        .is_some_and(|p| matches!(&p.kind, PendingKind::C152PuppeteerInterrupt { .. }))
    {
        return game.preview_resume_c152_interrupt(choice, space);
    }
    if game.pending().is_some_and(|p| {
        matches!(
            &p.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
        )
    }) {
        return game.preview_resume_after_worker_occupation(choice, space);
    }
    if game.pending().is_some_and(|p| {
        matches!(
            &p.kind,
            PendingKind::AfterCraftImprovementPlayOccupation { .. }
        )
    }) {
        return game.preview_resume_a131_after_craft(choice, space);
    }
    if game.pending().is_some_and(|p| {
        c146_offer(p, p.id).is_some()
            || c153_offer(p, p.id).is_some()
            || d161_offer(p, p.id).is_some()
            || renovate_offer_view(game, p, p.id).is_some()
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(|p| {
        matches!(
            &p.kind,
            PendingKind::SowOneField { .. } | PendingKind::A111RoomBuildRoundFood { .. }
        )
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| matches!(&p.kind, PendingKind::PlaceTriggeredReservedStable { .. }))
    {
        return game.preview_resume_e148_reserved_stable(choice, space);
    }
    if game.pending().is_some_and(|p| p.is_e167_dairy_offer()) {
        return game.preview_resume_e167_dairy(choice, space);
    }
    if game.pending().is_some_and(|p| {
        (is_e106_offer(p) || is_b167_offer(p) || is_e148_reserve_stables(p))
            && matches!(&p.continuation, crate::pending::Continuation::PostWork { completion, .. }
                if completion.action.space == space)
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| e146_offer(p, p.id).is_some())
    {
        return game.preview_resume_e146_printed_cost(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.is_c138_day_laborer_offer())
    {
        return game.preview_resume_c138_choice(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.is_b087_build_or_renovate_offer())
    {
        return game.preview_resume_b087_choice(choice, space);
    }
    if game.pending().is_some_and(|p| {
        a096_entry(p).is_some()
            || p.is_a092_adopt_newborn_offer()
            || matches!(&p.kind, PendingKind::PlowFields { source_card, .. } if matches!(source_card.as_str(), "A091" | "B091" | "D001" | "D090" | "E019" | "E128" | "E004"))
            || matches!(&p.kind, PendingKind::NightLoot { source_card, .. } if source_card == "E005")
            || matches!(&p.kind, PendingKind::ChooseGain { source_card, .. } if matches!(source_card.as_str(), "A086" | "E022"))
            || matches!(&p.kind, PendingKind::BakeBread { source_card, .. } if source_card == "B108")
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(|p| {
        p.is_e082_exchange_offer()
            || matches!(&p.kind, PendingKind::SpendResource { source_card, .. } if source_card == "E054")
            || (matches!(&p.kind, PendingKind::ChooseGain { source_card, .. }
                    if matches!(source_card.as_str(), "E122" | "E163"))
                && !crate::baking_capability::oven_cottar_pending(p)
                && !(matches!(&p.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122")
                    && crate::on_play_real_actions::shelter_preceding_cottar(game, p)))
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.is_d093_return_placed_person_home_offer())
    {
        return game.preview_resume_d093_return(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| livestock_double_options(p).is_some())
    {
        return game.preview_resume_livestock_double(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| c015_fences(p, 0) || p.player == 0 && p.is_c015_market_placement())
    {
        return game.preview_resume_c015_fences(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| nail_basket_fences(p, p.player))
    {
        return game.preview_resume_nail_basket(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.c167_cattle_buyer_offer().is_some())
    {
        return game.preview_resume_c167_cattle_buyer(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.d149_casual_worker_offer().is_some())
    {
        return game.preview_resume_d149_casual_worker(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.a159_joiner_offer().is_some())
    {
        return game.preview_resume_a159_joiner(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.a150_stagehand_offer().is_some())
    {
        return game.preview_resume_a150_stagehand(choice, space);
    }
    if game.pending().is_some_and(|p| a150_fences_pending(p, 0)) {
        return game.preview_resume_a150_fences(choice, space);
    }
    if game.pending().is_some_and(|p| {
        p.is_a150_stagehand_child() && matches!(&p.kind, PendingKind::BuildRooms { .. })
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.a156_buyer_offer().is_some())
    {
        return game.preview_resume_a156_buyer(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.a132_publican_offer().is_some())
    {
        return game.preview_resume_a132_publican(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.a154_paymaster_offer().is_some())
    {
        return game.preview_resume_a154_paymaster(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| p.a128_riparian_builder_offer().is_some())
    {
        return game.preview_resume_a128_riparian_builder(choice, space);
    }
    if game.pending().is_some_and(is_a158_web_offer) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(|p| c016_fences(p, 0)) {
        return game.preview_resume_c016_fences(choice, space);
    }
    if game.pending().is_some_and(|p| b015_pasture_pending(p, 0)) {
        return game.preview_resume_b015_pasture(choice, space);
    }
    if game.pending().is_some_and(|p| {
        before_bake_bread_exchange_pending(p, 0)
            || cpu_before_bake_bread_exchange_default(p).is_some()
    }) {
        return game.preview_resume_before_bake_bread_optional_exchange(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| d096_improvement_offer(p, p.id).is_some())
    {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| c112_exchange_pending(p, 0) || cpu_c112_exchange_default(p).is_some())
    {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| d027_swap_view(p, p.id).is_some())
    {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(|p| {
        after_bake_bread_exchange_pending(p, 0)
            || cpu_after_bake_bread_exchange_default(p).is_some()
    }) {
        return game.preview_resume_after_bake_bread_optional_exchange(choice, space);
    }
    if game.pending().is_some_and(|p| {
        (decisions::c060_payload(p).is_some() && p.context.get("c025_before_bake").is_some())
            || (cpu_c060_before_bake_default(p).is_some()
                && p.context.get("c025_before_bake").is_some())
            || matches!(
                &p.kind,
                PendingKind::ChooseTriggerOrder {
                    site: crate::registry::EventKind::AfterBakeBread,
                    ..
                }
            )
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| a048_exchange_pending(p, 0) || cpu_a048_exchange_default(p).is_some())
    {
        return game.preview_resume_a048_exchange(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| mushroom::cpu_wood_choice_default(p).is_some())
    {
        return game.preview_resume_mushroom_exchange(choice, space);
    }
    if game.pending().is_some_and(|p| b026_fences(p, p.player)) {
        return game.preview_resume_b026_fences(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| e130_discounted_pending(p, 0))
    {
        return game.preview_resume_e130_discounted(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| c042_extra_accumulation_offer(game, p.id).is_some())
    {
        return game.preview_resume_c042(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| place_on_other_and_extra_worker_offer(game, p.id).is_some())
    {
        return game.preview_resume_after_worker_optional(choice, space);
    }
    if game.pending().is_some_and(|p| {
        after_worker_optional_offer(p, p.id).is_some()
            || a137_take_other_accumulation_offer(p, p.id).is_some()
            || p.is_c003_offer()
            // C022 籠椅子: the confirmed first-person move resolves through the
            // same pre-harvest room-event resume as the other optional
            // post-work offers, so the last placement of a harvest round
            // still feeds afterwards.
            || p.is_c022_offer()
            || c072_improvement_offer(p, p.id).is_some()
            || c057_crudite_offer(p, p.id).is_some()
            || e053_final_work_offer(p, space)
            || e103_final_work_offer(p, space)
            || b152_junior_artist_offer(p, p.id).is_some()
            || b150_move_offer_view(p, p.id).is_some()
    }) || game
        .pending()
        .is_some_and(|p| a147_animal_purchase_offer(game, p.id).is_some())
    {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game
        .pending()
        .is_some_and(|p| a027_oven_offer(p, p.id).is_some() || d092_growth_offer(p, p.id).is_some())
    {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(|p| {
        b003_moonshine_view(p, p.id).is_some() || b009_choice_view(p, p.id).is_some()
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if space == Space::FarmExpansion && game.pending().is_some_and(a167_d074_order) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(|p| {
        c147_animal_options(game, p).is_some()
            || p.is_c147_d164_cattle_order()
            || cpu_c147_work_default(game, p).is_some()
    }) {
        return game.preview_resume_c147_animal(choice, space);
    }
    if game
        .pending()
        .and_then(|p| shelter_offer(game, p, 0))
        .is_some()
    {
        return game.preview_resume_shelter(choice);
    }
    if game
        .pending()
        .is_some_and(|p| build_stable_offer(p, p.id).is_some())
    {
        return game.preview_resume_build_stable(choice, space);
    }
    if game.pending().is_some_and(Game::e097_work_offer) {
        return game.preview_resume_e097_work(choice, space);
    }
    if game.pending().is_some_and(|pending| {
        crate::paper_knife::web_sequence_offer(game, pending).is_some()
            || crate::paper_knife::fishing_sibling_default(pending).is_some()
    }) {
        return game.preview_resume_paper_knife(choice, space);
    }
    if game.pending().is_some_and(|pending| {
        crate::baking_capability::typed_bake_grant_is_genuine(game, pending)
            || crate::baking_capability::registered_legacy_bake_pending(game, pending)
            || crate::baking_capability::oven_cottar_pending(pending)
            || crate::baking_capability::site_manager_registered_parent(game, pending)
            || crate::baking_capability::registered_b130_sibling_pending(game, pending)
    }) {
        return game.preview_resume_typed_bake_grant(choice, space);
    }
    if game.pending().is_some_and(|pending| {
        crate::cards::per_card_generated::c080::web_sequence_pending(game, pending)
    }) {
        return game.preview_resume_c080_sequence(choice, space);
    }
    if game.pending().is_some_and(|pending| {
        cpu_renovation_prefix_default(game, pending).is_some()
            || pending.cpu_renovation_owner_choice_default().is_some()
    }) {
        return game.preview_resume_card_before_harvest(choice, space);
    }
    if game.pending().is_some_and(is_renovation_work_choice) {
        return game.preview_resume_renovation_exchange(choice, space);
    }
    if matches!(space, Space::Farmland | Space::Cultivation) {
        return game.preview_resume_plows_after_space(choice, space);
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

fn cpu_typed_bake_default(game: &Game, pending: &PendingDecision) -> Option<PendingResolution> {
    (pending.player != 0
        && (crate::baking_capability::typed_bake_grant_is_genuine(game, pending)
            || crate::baking_capability::registered_legacy_bake_pending(game, pending)
            || crate::baking_capability::oven_cottar_pending(pending)
            || crate::baking_capability::site_manager_registered_parent(game, pending)
            || crate::baking_capability::registered_b130_sibling_pending(game, pending)))
    .then(|| pending.headless_default_resolution())
    .flatten()
}

// A CPU C147 answer is exactly the native mandatory market-placement default.
fn cpu_c147_work_default(game: &Game, pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player == 0 {
        return None;
    }
    if pending.is_c147_d164_cattle_order() {
        let owner = game.public.players.get(pending.player)?;
        if ["C147", "D164"].iter().all(|id| {
            owner
                .played_cards
                .iter()
                .any(|played| played.as_str() == *id)
        }) {
            return pending.headless_default_resolution();
        }
        return None;
    }
    let PendingKind::ChooseAnimalPlacement {
        source_card,
        animal,
        amount: 1,
    } = &pending.kind
    else {
        return None;
    };
    let crate::pending::Continuation::PostWork { completion, .. } = &pending.continuation else {
        return None;
    };
    let owner = game.public.players.get(pending.player)?;
    if source_card != "C147"
        || *animal != Animal::Cattle
        || completion.action.space != Space::CattleMarket
        || !owner.played_cards.iter().any(|id| id == source_card)
    {
        return None;
    }
    let answer = pending.headless_default_resolution()?;
    let PendingResolution::ChooseAnimalPlacement { plan } = &answer else {
        return None;
    };
    if *plan != crate::card_events::auto_animal_plan(owner, *animal, 1) {
        return None;
    }
    Some(answer)
}

fn cpu_c080_default(game: &Game, pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player == 0
        || !crate::cards::per_card_generated::c080::web_sequence_pending(game, pending)
    {
        return None;
    }
    pending.headless_default_resolution()
}

// A CPU A030/C061 answer is the engine's decline default: the optional
// after-bake exchange is never taken automatically for a CPU seat.
fn cpu_after_bake_bread_exchange_default(pending: &PendingDecision) -> Option<PendingResolution> {
    (pending.player != 0
        && matches!(
            &pending.kind,
            PendingKind::AfterBakeBreadOptionalExchange { .. }
        ))
    .then(|| pending.headless_default_resolution())
    .flatten()
}

// A CPU A048 answer uses the engine's headless default (decline at 5..=6 wood,
// mandatory exchange if a decision ever carried 7+ wood).
fn cpu_a048_exchange_default(pending: &PendingDecision) -> Option<PendingResolution> {
    (pending.player != 0
        && matches!(
            &pending.kind,
            PendingKind::AfterWoodDepositThresholdExchange { .. }
        ))
    .then(|| pending.headless_default_resolution())
    .flatten()
}

// Grain Utilization can still offer B026 after the CPU declines the exchange.
fn cpu_bake_sequence_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && b026_fences(pending, pending.player) {
        return pending.headless_default_resolution();
    }
    cpu_after_bake_bread_exchange_default(pending)
}

fn cpu_c060_before_bake_default(pending: &PendingDecision) -> Option<PendingResolution> {
    (pending.player != 0
        && matches!(
            &pending.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "C060"
                    && payload.get("type").and_then(Value::as_str)
                        == Some("c060_before_bake_build")
        ))
    .then(|| pending.headless_default_resolution())
    .flatten()
}

// CPU D066 follows the engine's recorded default (including grain required for a legal bake).
fn cpu_before_bake_bread_exchange_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && before_bake_bread_exchange_pending(pending, pending.player) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn post_work_sequence_accepts_answer(
    game: &Game,
    space: Space,
    answer: &PendingResolution,
) -> bool {
    // A recorded prefix belongs to the action that opened its pause. Do not
    // let a deterministic answer from another action satisfy this sequence.
    if game.pending().is_some_and(|pending| {
        matches!(
            &pending.continuation,
            crate::pending::Continuation::PostWork { completion, .. }
                if completion.action.space != space
        )
    }) {
        return false;
    }
    game.pending().is_some_and(
        |p| matches!(&p.kind, PendingKind::BakeBread { source_card, .. } if source_card == "B108"),
    ) || post_work_sequence_offer(game, 0).is_some()
        || game.pending().is_some_and(|pending| {
            crate::paper_knife::fishing_sibling_default(pending).as_ref() == Some(answer)
                || cpu_paper_knife_work_default(game, pending).as_ref() == Some(answer)
                || cpu_typed_bake_default(game, pending).as_ref() == Some(answer)
                || (pending.player != 0
                    && Game::e097_work_offer(pending)
                    && pending.headless_default_resolution().as_ref() == Some(answer))
                || cpu_c147_work_default(game, pending).as_ref() == Some(answer)
                || cpu_c080_default(game, pending).as_ref() == Some(answer)
                || cpu_before_bake_bread_exchange_default(pending).as_ref() == Some(answer)
                || cpu_c060_before_bake_default(pending).as_ref() == Some(answer)
                || cpu_c112_exchange_default(pending).as_ref() == Some(answer)
                || (pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::AfterCraftImprovementPlayOccupation { .. }
                    )
                    && pending.headless_default_resolution().as_ref() == Some(answer))
                || cpu_bake_sequence_default(pending).as_ref() == Some(answer)
                || cpu_a048_exchange_default(pending).as_ref() == Some(answer)
                || cpu_nail_basket_default(pending).as_ref() == Some(answer)
                || optional_tail_cpu_default(pending).as_ref() == Some(answer)
                || c167_d083_prefix_default(game, pending).as_ref() == Some(answer)
                || a159_cpu_default(pending).as_ref() == Some(answer)
                || a150_cpu_default(pending).as_ref() == Some(answer)
                || a132_cpu_default(pending).as_ref() == Some(answer)
                || a154_cpu_default(pending).as_ref() == Some(answer)
                || mushroom::cpu_wood_choice_default(pending).as_ref() == Some(answer)
                || cpu_c138_work_default(game, pending).as_ref() == Some(answer)
                || e167_cpu_default(pending).as_ref() == Some(answer)
                || e106_cpu_default(pending).as_ref() == Some(answer)
                || b167_cpu_default(pending).as_ref() == Some(answer)
                || e148_cpu_default(pending).as_ref() == Some(answer)
                || cpu_renovation_prefix_default(game, pending).as_ref() == Some(answer)
                || pending.cpu_renovation_owner_choice_default().as_ref() == Some(answer)
                || (pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
                    )
                    && pending.headless_default_resolution().as_ref() == Some(answer))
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

fn detail_may_renovate(detail: &Detail) -> bool {
    match detail {
        Detail::Renovate { .. }
        | Detail::RenovateDetailed { .. }
        | Detail::RenovateAndPlayMinor { .. } => true,
        Detail::WithConstructionPayment { detail, .. }
        | Detail::WithCostSubstitution { detail, .. } => detail_may_renovate(detail),
        _ => false,
    }
}

fn action_may_renovate(action: &Action) -> bool {
    matches!(
        action.space,
        Space::HouseRedevelopment | Space::FarmRedevelopment | Space::PioneeringSpirit
    ) || detail_may_renovate(&action.detail)
}

fn human_renovation_owner_choice_available(game: &Game) -> bool {
    let Some(human) = game.public.players.first() else {
        return false;
    };
    let has_c146 = human.played_cards.iter().any(|id| id == "C146")
        && game
            .public
            .card_storage(0, "C146")
            .is_some_and(|storage| !storage.pairs.is_empty());
    let has_c153 =
        human.played_cards.iter().any(|id| id == "C153") && human.supply.get(Good::Wood) >= 2;
    // D161 is offered after any renovation (the owner's own included) whenever
    // the owner can pay at least the cheapest price (1 food).
    let has_d161 =
        human.played_cards.iter().any(|id| id == "D161") && human.supply.get(Good::Food) >= 1;
    has_c146 || has_c153 || has_d161
}

fn cpu_renovation_prefix_default(
    game: &Game,
    pending: &PendingDecision,
) -> Option<PendingResolution> {
    // Keep the established C146 staging gate, extended to an affordable
    // human C153. CPU-only renovations without either human owner choice do
    // not take this special staging path.
    if !human_renovation_owner_choice_available(game) {
        return None;
    }
    let matches_renovation_step = matches!(
        &pending.continuation,
        crate::pending::Continuation::PostWork {
            resume,
            completion,
            ..
        } if matches!(
            resume.step,
            crate::pending::ChainStep::AfterClayConstruction
                | crate::pending::ChainStep::AfterCardPlay
                | crate::pending::ChainStep::AfterWorker
        ) && action_may_renovate(&completion.action)
    );
    if pending.player == 0 || !matches_renovation_step {
        return None;
    }
    if matches!(
        &pending.kind,
        PendingKind::ChooseTriggerOrder { .. }
            | PendingKind::RenovationExchange { .. }
            | PendingKind::AfterRenovationBuildStable { .. }
    ) {
        return pending.headless_default_resolution();
    }
    pending.cpu_renovation_owner_choice_default()
}

fn is_renovation_work_choice(pending: &PendingDecision) -> bool {
    // B087 stores its Day Laborer PostWork parent inside FreeRenovation. Keep
    // that nested owner choice in the same Web sequence without broadening
    // the ordinary PostWork/D151 continuation contract.
    if pending.is_b087_nested_renovation_work_choice() {
        return true;
    }
    matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. } if matches!(completion.action.space, Space::HouseRedevelopment | Space::FarmRedevelopment))
        && match &pending.kind {
            PendingKind::ChooseTriggerOrder { triggers, .. } => {
                triggers.iter().any(|(card, _, _)| card == "A037")
            }
            PendingKind::RenovationExchange { .. }
            | PendingKind::AfterRenovationBuildStable { .. } => true,
            _ => false,
        }
}

fn renovation_exchange_offer(decision: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::RenovationExchange {
        source_card,
        give,
        give_amount,
        receive,
        receive_amount,
        bonus_points,
    } = &decision.kind
    else {
        return None;
    };
    Some(
        json!({"type":"a037_renovation_exchange","decision_id":id,"source_card":source_card,"give":give,"give_amount":give_amount,"receive":receive,"receive_amount":receive_amount,"bonus_points":bonus_points}),
    )
}

fn b152_junior_artist_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_junior_artist_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    Some(json!({
        "type": "b152_junior_artist",
        "decision_id": id,
        "source_card": "B152",
        "space": payload.get("space"),
        "targets": payload.get("targets"),
        "cost_good": payload.get("cost_good"),
        "cost_amount": payload.get("cost_amount"),
    }))
}

fn b150_move_offer_view(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_b150_move_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    Some(json!({
        "type": "b150_move_to_other",
        "decision_id": id,
        "source_card": "B150",
        "space": payload.get("space"),
        "other_space": payload.get("other_space"),
        "cost_good": payload.get("cost_good"),
        "cost_amount": payload.get("cost_amount"),
        "improvements": payload.get("improvements").cloned().unwrap_or(json!([])),
        "minors": payload.get("minors").cloned().unwrap_or(json!([])),
        "room_cells": payload.get("room_cells").cloned().unwrap_or(json!([])),
        "stable_cells": payload.get("stable_cells").cloned().unwrap_or(json!([])),
    }))
}

fn registered_bake_sequence_offer(
    game: &Game,
    decision: &PendingDecision,
    id: u64,
) -> Option<Value> {
    if decision.player != 0 {
        return None;
    }
    if crate::baking_capability::site_manager_registered_parent(game, decision) {
        if let PendingKind::SiteManagerPurchase { options } = &decision.kind {
            return Some(ConstructionOffer::SiteManager(options.clone()).decision(id));
        }
    }
    if crate::baking_capability::registered_legacy_bake_pending(game, decision) {
        if let PendingKind::BakeBread { source_card, .. } = &decision.kind {
            return Some(json!({"type":"farmland_bake", "decision_id":id, "player":0,
                "source_card":source_card}));
        }
    }
    let destination = crate::baking_capability::registered_b130_sibling_destination(game, decision);
    if destination == Some(Space::Fencing) {
        return Some(
            json!({"type":"b130_fences","player":0,"source_card":"B130","decision_id":id,
            "cancellable":true,"hints":Game::fence_hints_for_payer(&game.public.players[0])}),
        );
    }
    let sibling = destination == Some(Space::GrainUtilization);
    if sibling || crate::baking_capability::typed_bake_grant_is_genuine(game, decision) {
        let source_card = match &decision.kind {
            PendingKind::GrantedAction { source_card, .. } => source_card,
            PendingKind::Custom { source_card, .. } if sibling => source_card,
            _ => return None,
        };
        let owner = &game.public.players[0];
        let optional = match &decision.kind {
            PendingKind::GrantedAction { optional, .. } => *optional,
            _ => true,
        };
        let can_accept = if source_card == "C025" {
            match &decision.kind {
                PendingKind::GrantedAction { trigger_space, .. } => {
                    let space_applied = matches!(
                        &decision.continuation,
                        crate::pending::Continuation::PostWork { resume, .. }
                            if resume.space_applied
                    );
                    crate::baking_capability::c025_can_open_bake_grant_in_game(
                        game,
                        decision.player,
                        *trigger_space,
                        space_applied,
                    )
                }
                _ => false,
            }
        } else {
            crate::baking_capability::can_open_typed_bake_grant(game.card_set.card_set(), owner)
        };
        let sources =
            crate::baking_capability::owned_baking_sources(&game.card_set.definitions, owner);
        return Some(json!({
            "type":"registered_bake_grant", "player":0, "source_card":source_card, "decision_id":id,
            "sibling":sibling,
            "optional":optional,
            "major_oven":decision.context.get("major_oven_on_purchase").is_some()
                || decision.context.get("site_manager_oven_purchase").is_some(),
            "can_accept":can_accept,
            "sources": sources.into_iter().filter_map(|source| source.profile().map(|profile| json!({
                "source":source,"max_grain":profile.max_grain,"food_per_grain":profile.food_per_grain,
            }))).collect::<Vec<_>>(),
        }));
    }
    if crate::baking_capability::oven_cottar_pending(decision) {
        if let PendingKind::ChooseGain { options, .. } = &decision.kind {
            return Some(json!({"type":"oven_cottar","source_card":"E122","player":0,
                "decision_id":id,"options":options}));
        }
    }
    None
}

fn e097_web_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    (pending.player == 0 && Game::e097_work_offer(pending)).then(|| {
        json!({"type":"e097_beneficiary_play", "decision_id":id,
            "choices":game.e097_work_quotes(pending)})
    })
}

fn e097_web_answer(input: &Value, offer: &Value) -> Result<PendingResolution, String> {
    check_construction_id(
        input,
        offer["decision_id"]
            .as_u64()
            .ok_or("invalid E097 decision")?,
    )?;
    if !input.as_object().is_some_and(|fields| fields.len() == 3) {
        return Err("invalid E097 answer".into());
    }
    let occupation = input.get("occupation").ok_or("missing E097 occupation")?;
    let minor = input.get("minor").ok_or("missing E097 minor")?;
    let choice = offer["choices"]
        .as_array()
        .and_then(|choices| {
            choices
                .iter()
                .find(|choice| &choice["occupation"] == occupation)
        })
        .ok_or("not an offered E097 occupation choice")?;
    if !minor.is_null() {
        let card_id = minor.as_str().ok_or("invalid E097 minor selection")?;
        if !choice["minors"]
            .as_array()
            .is_some_and(|minors| minors.iter().any(|id| id.as_str() == Some(card_id)))
        {
            return Err("not an offered E097 minor choice".into());
        }
    }
    Ok(PendingResolution::Custom {
        payload: json!({
            "type":"e097_beneficiary_play", "occupation":occupation,
            "minor":if minor.is_null() { Value::Null } else { json!({"card_id":minor}) },
        }),
    })
}

pub(crate) fn major_or_minor_improvement_view(
    decision: &PendingDecision,
    id: u64,
) -> Option<Value> {
    if decision.player != 0 {
        return None;
    }
    let PendingKind::MajorOrMinorImprovementAction {
        source_card,
        options,
        declinable,
        ..
    } = &decision.kind
    else {
        return None;
    };
    Some(json!({
        "type": "major_or_minor_improvement",
        "decision_id": id,
        "source_card": source_card,
        "options": options,
        "declinable": declinable,
    }))
}

pub(crate) fn major_or_minor_improvement_answer(
    input: &Value,
    pending: &PendingDecision,
) -> Result<PendingResolution, String> {
    check_construction_id(input, pending.id)?;
    let PendingKind::MajorOrMinorImprovementAction {
        options,
        declinable,
        ..
    } = &pending.kind
    else {
        return Err("現在の進歩選択ではありません。".into());
    };
    let option = match input.get("option") {
        Some(Value::Null) if *declinable => None,
        Some(value) => {
            let index = value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or("進歩を選ぶか、辞退してください。")?;
            if options.get(index).is_none() {
                return Err("その進歩は選択できません。".into());
            }
            Some(index)
        }
        None => return Err("進歩を選ぶか、辞退してください。".into()),
    };
    Ok(PendingResolution::MajorOrMinorImprovementAction { option })
}

pub(crate) fn e130_discounted_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(
            &pending.kind,
            PendingKind::DiscountedImprovementAction { source_card, .. }
                if source_card == "E130"
        )
}

pub(crate) fn e130_discounted_view(
    game: &Game,
    pending: &PendingDecision,
    id: u64,
    cancellable: bool,
) -> Option<Value> {
    let PendingKind::DiscountedImprovementAction {
        source_card,
        options,
        trigger_space,
        discount,
        declinable,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0
        || !game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == source_card)
    {
        return None;
    }
    Some(json!({
        "type": "e130_discounted_improvement",
        "player": 0,
        "source_card": source_card,
        "decision_id": id,
        "cancellable": cancellable,
        "trigger_space": serde_json::to_value(trigger_space).ok()?,
        "discount": discount,
        "options": options,
        "declinable": declinable,
    }))
}

pub(crate) fn e130_discounted_answer(
    input: &Value,
    pending: &PendingDecision,
    decision_id: u64,
) -> Result<PendingResolution, String> {
    // Live answers carry the engine decision id; staged final-worker answers
    // carry the session stage id (same contract as `a048_answer`).
    check_construction_id(input, decision_id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2) {
        return Err("進歩を選ぶか、辞退してください。".into());
    }
    let PendingKind::DiscountedImprovementAction {
        options,
        declinable,
        ..
    } = &pending.kind
    else {
        return Err("現在の進歩選択ではありません。".into());
    };
    let option = match input.get("option") {
        Some(Value::Null) if *declinable => None,
        Some(value) => {
            let index = value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or("進歩を選ぶか、辞退してください。")?;
            if options.get(index).is_none() {
                return Err("その進歩は選択できません。".into());
            }
            Some(index)
        }
        None => return Err("進歩を選ぶか、辞退してください。".into()),
    };
    Ok(PendingResolution::MajorOrMinorImprovementAction { option })
}

fn d096_improvement_offer(decision: &PendingDecision, id: u64) -> Option<Value> {
    if decision.player == 0 && decision.is_d096_improvement_offer() {
        major_or_minor_improvement_view(decision, id)
    } else {
        None
    }
}

fn b003_moonshine_view(decision: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        return None;
    };
    if decision.player != 0 || source_card != "B003" || payload["type"] != "b003_moonshine" {
        return None;
    }
    Some(json!({
        "type": "b003_moonshine",
        "player": 0,
        "source_card": "B003",
        "decision_id": id,
        "occupation": payload["occupation"],
        "food_cost": payload["food_cost"],
        "can_pay": payload["can_pay"],
    }))
}

fn b003_moonshine_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|fields| fields.len() == 2) {
        return Err("支払うか左隣に渡すかを選んでください。".into());
    }
    let choice = match input.get("choice").and_then(Value::as_str) {
        Some("pay") => "pay",
        Some("pass") => "pass",
        _ => return Err("支払うか左隣に渡すかを選んでください。".into()),
    };
    Ok(PendingResolution::Custom {
        payload: json!({"type": "b003_moonshine", "choice": choice}),
    })
}

fn b009_choice_view(decision: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        return None;
    };
    if decision.player != 0 || source_card != "B009" || payload["type"] != "b009_choice" {
        return None;
    }
    Some(json!({
        "type": "b009_choice",
        "player": 0,
        "source_card": "B009",
        "decision_id": id,
        "gain_good": payload["gain_good"],
        "gain_amount": payload["gain_amount"],
        "pay_good": payload["pay_good"],
        "pay_amount": payload["pay_amount"],
        "animal": payload["animal"],
        "can_exchange": payload["can_exchange"],
    }))
}

fn b009_choice_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|fields| fields.len() == 2) {
        return Err("葦を得るか牛と交換するかを選んでください。".into());
    }
    let choice = match input.get("choice").and_then(Value::as_str) {
        Some("gain") => "gain",
        Some("exchange") => "exchange",
        _ => return Err("葦を得るか牛と交換するかを選んでください。".into()),
    };
    Ok(PendingResolution::Custom {
        payload: json!({"type": "b009_choice", "choice": choice}),
    })
}

fn b027_workshop_view(decision: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::AfterTurnBuildWorkshop {
        source_card,
        options,
    } = &decision.kind
    else {
        return None;
    };
    if decision.player != 0 || source_card != "B027" {
        return None;
    }
    Some(
        json!({"type":"b027_workshop","decision_id":id,"source_card":source_card,"options":options}),
    )
}

fn b027_workshop_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let option = serde_json::from_value(
        input
            .get("option")
            .cloned()
            .ok_or("工房を選んでください。")?,
    )
    .map_err(|_| "工房の選択が不正です。")?;
    Ok(PendingResolution::AfterTurnBuildWorkshop { option })
}

fn d027_swap_view(decision: &PendingDecision, id: u64) -> Option<Value> {
    if decision.player != 0 {
        return None;
    }
    let PendingKind::AfterTurnRetrainingSwapOffer {
        source_card,
        options,
    } = &decision.kind
    else {
        return None;
    };
    if options.is_empty() {
        return None;
    }
    let options: Vec<Value> = options
        .iter()
        .enumerate()
        .map(|(index, swap)| {
            use crate::anytime_free_action_ops::RetrainingSwap;
            let (source, target) = match swap {
                RetrainingSwap::JoineryToPottery => (
                    crate::model::Improvement::Joinery,
                    crate::model::Improvement::Pottery,
                ),
                RetrainingSwap::PotteryToBasketry => (
                    crate::model::Improvement::Pottery,
                    crate::model::Improvement::Basketry,
                ),
            };
            json!({"index": index, "source": source, "target": target})
        })
        .collect();
    Some(json!({
        "type": "d027_retraining_swap",
        "decision_id": id,
        "source_card": source_card,
        "options": options,
    }))
}

fn d027_swap_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if pending.player != 0 || !input.as_object().is_some_and(|input| input.len() == 2) {
        return Err("提示された交換または辞退を選んでください。".into());
    }
    let PendingKind::AfterTurnRetrainingSwapOffer { options, .. } = &pending.kind else {
        return Err("現在の再教育の交換ではありません。".into());
    };
    let option = match input.get("option") {
        None => return Err("交換するか辞退してください。".into()),
        Some(Value::Null) => None,
        Some(value) => {
            let index = value
                .as_u64()
                .and_then(|number| usize::try_from(number).ok())
                .filter(|index| *index < options.len())
                .ok_or("提示された交換を選んでください。")?;
            Some(index)
        }
    };
    Ok(PendingResolution::AfterTurnRetrainingSwapOffer { option })
}

fn occupation_play_options(
    game: &Game,
    pending: &PendingDecision,
    card_id: &str,
    card: &crate::cards::CardDefinition,
) -> Vec<(Detail, Value)> {
    // Preserve each pending's original choice indices, including C085's
    // explicit no-payment option in the after-worker offer.
    let puppeteer = matches!(&pending.kind, PendingKind::C152PuppeteerInterrupt { .. });
    let mut options = vec![(
        Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
        json!({"text":if matches!(card_id,"B113"|"B141"|"C085") {"追加の支払いをせず職業を出す"} else {"職業を出す"}}),
    )];
    let mut add = |index, hint| {
        options.push((
            Detail::PlayOccupationChoice {
                card_id: card_id.to_owned(),
                option: index,
            },
            hint,
        ))
    };
    match card_id {
        "B113" => {
            add(0, json!({"text":"食料1を払って麦1"}));
            add(1, json!({"text":"食料3を払って野菜1"}));
        }
        "B141" => {
            for (i, tier) in crate::cards::B141_TIERS.iter().enumerate() {
                add(
                    i,
                    json!({"text":format!("レンガ{}を払って麦{}",tier.clay_cost(),tier.grain_gain())}),
                );
            }
        }
        "C085" => {
            add(0, json!({"text":"麦1・食料2を払って住居枠を得る"}));
            if !puppeteer {
                add(1, json!({"text":"住居枠を得ずに出す"}));
            }
        }
        _ => {}
    }
    for effect in &card.effects {
        match effect {
            crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                max_round,
                goods,
            } if game.public.round <= *max_round => {
                for (index, good) in goods.iter().enumerate() {
                    add(index, json!({"double":good}));
                }
            }
            crate::cards::CardEffect::OnPlayChoiceGain { options } if card_id == "E125" => {
                for (index, choice) in options.iter().enumerate() {
                    add(index, json!({"good":choice.good,"amount":choice.amount}));
                }
            }
            _ => {}
        }
    }
    options
}

// B131 装備品揃え (Equipper): after a wood accumulation space the owner may
// play 1 minor improvement from hand at normal cost. The granted action is
// answered by picking one hand minor or declining.
fn b131_choice_count(card: &crate::cards::CardDefinition) -> Option<usize> {
    use crate::cards::CardEffect;
    let mut count: Option<usize> = None;
    for effect in &card.effects {
        let n = match effect {
            CardEffect::OnPlayChoiceGain { options } => options.len(),
            CardEffect::OnPlayPayAlternativeCost { options } => options.len(),
            CardEffect::OnPlayBuyAnimalWithFood { options } => options.len() + 1,
            CardEffect::OnPlayExchangeUpTo { max_amount, .. } => *max_amount as usize + 1,
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                if *max_exchanges >= 2 {
                    13
                } else if *max_exchanges == 1 {
                    4
                } else {
                    1
                }
            }
            CardEffect::OnPlayReturnStablesForGood { max_stables, .. } => *max_stables as usize + 1,
            _ => continue,
        };
        count = Some(count.map_or(n, |current: usize| current.max(n)));
    }
    count
}

fn b131_minor_options(game: &Game) -> Vec<(String, crate::engine::Detail, Option<usize>)> {
    use crate::cards::{CardEffect, CardKind};
    let mut options = Vec::new();
    for id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(id) else {
            continue;
        };
        if card.kind != CardKind::MinorImprovement {
            continue;
        }
        let alternating = card.effects.iter().find_map(|effect| match effect {
            CardEffect::OnPlayPlaceAlternatingPayloads { first, second, .. } => {
                Some([*first, *second])
            }
            _ => None,
        });
        if let Some(payloads) = alternating {
            for (option, first_payload) in payloads.into_iter().enumerate() {
                let detail = crate::engine::Detail::PlayMinorRoundSpaceOrder {
                    card_id: id.clone(),
                    first_payload,
                };
                if game
                    .clone()
                    .resolve_pending_and_resume(PendingResolution::GrantedAction {
                        detail: Some(detail.clone()),
                    })
                    .is_ok()
                {
                    options.push((id.clone(), detail, Some(option)));
                }
            }
        } else if let Some(count) = b131_choice_count(card) {
            for option in 0..count {
                let detail = crate::engine::Detail::PlayMinorChoice {
                    card_id: id.clone(),
                    option,
                };
                if game
                    .clone()
                    .resolve_pending_and_resume(PendingResolution::GrantedAction {
                        detail: Some(detail.clone()),
                    })
                    .is_ok()
                {
                    options.push((id.clone(), detail, Some(option)));
                }
            }
        } else {
            let detail = crate::engine::Detail::PlayMinor {
                card_id: id.clone(),
            };
            if game
                .clone()
                .resolve_pending_and_resume(PendingResolution::GrantedAction {
                    detail: Some(detail.clone()),
                })
                .is_ok()
            {
                options.push((id.clone(), detail, None));
            }
        }
    }
    options
}

fn b131_minor_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::GrantedAction {
        source_card,
        action,
        ..
    } = &pending.kind
    else {
        return None;
    };
    if *action != crate::turn_flow_ops::GrantedActionKind::PlayMinorImprovement
        || source_card != "B131"
    {
        return None;
    }
    let options: Vec<Value> = b131_minor_options(game)
        .into_iter()
        .enumerate()
        .map(|(index, (card_id, _, option))| {
            json!({
                "index": index,
                "card_id": card_id,
                "option": option,
            })
        })
        .collect();
    Some(json!({
        "type": "b131_minor_improvement",
        "player": 0,
        "source_card": source_card,
        "decision_id": id,
        "options": options,
    }))
}

fn b131_minor_answer(game: &Game, input: &Value, id: u64) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let value = input
        .get("option")
        .ok_or("小さい進歩を出すか、辞退してください。")?;
    if value.is_null() {
        return Ok(PendingResolution::GrantedAction { detail: None });
    }
    let index = value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("選べない小進歩です。")?;
    let (_, detail, _) = b131_minor_options(game)
        .into_iter()
        .nth(index)
        .ok_or("その小進歩は今出せません。")?;
    Ok(PendingResolution::GrantedAction {
        detail: Some(detail),
    })
}

// The engine's existing C152 resolution is authoritative. Offer only choices
// that actually succeed after the food gift, including any occupation cost or
// prerequisite and the native rollback on unsupported nested choices.
fn a131_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::AfterCraftImprovementPlayOccupation {
        source_card,
        plays_remaining,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0 || source_card != "A131" {
        return None;
    }
    let mut choices = Vec::new();
    for card_id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::Occupation {
            continue;
        }
        let mut options = vec![(
            Detail::PlayOccupation {
                card_id: card_id.clone(),
            },
            json!({"text":"職業を出す"}),
        )];
        let mut add = |index, hint| {
            options.push((
                Detail::PlayOccupationChoice {
                    card_id: card_id.clone(),
                    option: index,
                },
                hint,
            ));
        };
        match card_id.as_str() {
            "B113" => {
                add(0, json!({"text":"食料1を払って麦1"}));
                add(1, json!({"text":"食料3を払って野菜1"}));
            }
            "B141" => {
                for (i, tier) in crate::cards::B141_TIERS.iter().enumerate() {
                    add(
                        i,
                        json!({"text":format!("レンガ{}を払って麦{}", tier.clay_cost(), tier.grain_gain())}),
                    );
                }
            }
            "C085" => add(0, json!({"text":"麦1・食料2を払って住居枠を得る"})),
            _ => {}
        }
        for effect in &card.effects {
            match effect {
                crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                    max_round,
                    goods,
                } if game.public.round <= *max_round => {
                    for (index, good) in goods.iter().enumerate() {
                        add(index, json!({"double":good}));
                    }
                }
                crate::cards::CardEffect::OnPlayChoiceGain { options } if card_id == "E125" => {
                    for (index, choice) in options.iter().enumerate() {
                        add(index, json!({"good":choice.good,"amount":choice.amount}));
                    }
                }
                _ => {}
            }
        }
        for (detail, hint) in options {
            let answer = PendingResolution::AfterCraftImprovementPlayOccupation {
                detail: Some(detail.clone()),
            };
            let mut probe = game.clone();
            if probe.resolve_pending_and_resume(answer).is_ok() {
                choices.push(json!({"detail":detail,"card_id":card_id,"hint":hint}));
            }
        }
    }
    Some(
        json!({"type":"a131_free_occupation","decision_id":id,"source_card":source_card,"plays_remaining":plays_remaining,"options":choices}),
    )
}
fn a131_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2) {
        return Err("提示された職業または辞退を選んでください。".into());
    }
    let offer = a131_offer(game, pending, id).ok_or("現在の工芸指南の選択ではありません。")?;
    let index: Option<usize> = serde_json::from_value(
        input
            .get("choice_index")
            .cloned()
            .ok_or("職業を選ぶか、辞退してください。")?,
    )
    .map_err(|_| "提示された職業を選んでください。")?;
    let detail = match index {
        None => None,
        Some(index) => Some(
            serde_json::from_value(
                offer["options"]
                    .as_array()
                    .and_then(|v| v.get(index))
                    .ok_or("提示された職業ではありません。")?["detail"]
                    .clone(),
            )
            .map_err(|_| "職業の選択が不正です。")?,
        ),
    };
    Ok(PendingResolution::AfterCraftImprovementPlayOccupation { detail })
}

fn c152_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::C152PuppeteerInterrupt { actor_seat, .. } = &pending.kind else {
        return None;
    };
    if pending.player != 0 {
        return None;
    }
    let mut choices = Vec::new();
    for card_id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::Occupation {
            continue;
        }
        let options = occupation_play_options(game, pending, card_id, card);
        for (detail, hint) in options {
            let answer = PendingResolution::C152PuppeteerInterrupt {
                detail: Some(detail.clone()),
            };
            let mut probe = game.clone();
            if probe.resolve_pending_and_resume(answer).is_ok() {
                choices.push(json!({"detail":detail,"card_id":card_id,"hint":hint}));
            }
        }
    }
    Some(json!({"type":"c152_puppeteer_interrupt","decision_id":id,
        "actor":actor_seat,"cost_food":1,"options":choices}))
}
fn c152_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2) {
        return Err("提示された職業または辞退を選んでください。".into());
    }
    let offer = c152_offer(game, pending, id).ok_or("現在の人形使いの選択ではありません。")?;
    let index: Option<usize> = serde_json::from_value(
        input
            .get("choice_index")
            .cloned()
            .ok_or("職業を選ぶか、辞退してください。")?,
    )
    .map_err(|_| "提示された職業を選んでください。")?;
    let detail = match index {
        None => None,
        Some(index) => Some(
            serde_json::from_value(
                offer["options"]
                    .as_array()
                    .and_then(|v| v.get(index))
                    .ok_or("提示された職業ではありません。")?["detail"]
                    .clone(),
            )
            .map_err(|_| "職業の選択が不正です。")?,
        ),
    };
    Ok(PendingResolution::C152PuppeteerInterrupt { detail })
}

// B028/C028/D028/E131 share this pending kind; resolution dispatches on
// source_card in the engine. Offer only occupations whose dry-run resolution
// on a clone succeeds, so unaffordable/unplayable choices never appear.
fn after_worker_occupation_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    let PendingKind::AfterWorkerPlaceWoodPlayOccupation {
        source_card,
        trigger_space,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0
        || !game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == source_card)
    {
        return None;
    }
    let space_name = serde_json::to_value(trigger_space).ok()?;
    let mut choices = Vec::new();
    for card_id in &game.cards.hands[0] {
        let Some(card) = game.card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::Occupation {
            continue;
        }
        for (detail, hint) in occupation_play_options(game, pending, card_id, card) {
            let answer = PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
                detail: Some(detail.clone()),
            };
            let mut probe = game.clone();
            if probe.resolve_pending_and_resume(answer).is_ok() {
                choices.push(json!({"detail":detail,"card_id":card_id,"hint":hint}));
            }
        }
    }
    Some(json!({"type":"after_worker_occupation","decision_id":id,
        "source_card":source_card,"trigger_space":space_name,"options":choices}))
}

fn after_worker_occupation_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2) {
        return Err("提示された職業または辞退を選んでください。".into());
    }
    let offer = after_worker_occupation_offer(game, pending, id)
        .ok_or("現在の追加職業の選択ではありません。")?;
    let index: Option<usize> = serde_json::from_value(
        input
            .get("choice_index")
            .cloned()
            .ok_or("職業を選ぶか、辞退してください。")?,
    )
    .map_err(|_| "提示された職業を選んでください。")?;
    let detail = match index {
        None => None,
        Some(index) => Some(
            serde_json::from_value(
                offer["options"]
                    .as_array()
                    .and_then(|v| v.get(index))
                    .ok_or("提示された職業ではありません。")?["detail"]
                    .clone(),
            )
            .map_err(|_| "職業の選択が不正です。")?,
        ),
    };
    Ok(PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail })
}

/// A154 主計官 (Paymaster): canonical Web view for the owner's optional
/// 1-grain-for-1-bonus-point offer after another player's food accumulation
/// space use. Only the human owner (seat 0) is shown this decision.
fn a154_paymaster_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (_, offer) = pending.a154_paymaster_offer()?;
    let space: crate::model::Space = serde_json::from_value(offer.get("space")?.clone()).ok()?;
    if !matches!(
        space,
        crate::model::Space::Fishing | crate::model::Space::TravelingPlayers
    ) {
        return None;
    }
    Some(json!({
        "type": "a154_paymaster",
        "decision_id": id,
        "source_card": "A154",
        "player": 0,
        "actor": offer.get("actor"),
        "space": space,
        "grain": 1,
        "points": 1,
    }))
}

fn a154_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    a154_paymaster_offer(pending, id).ok_or("現在の主計官の選択ではありません。")?;
    if !input.as_object().is_some_and(|value| value.len() == 2) {
        return Err("受諾または辞退を選んでください。".into());
    }
    let accept = input["accept"]
        .as_bool()
        .ok_or("受諾または辞退を選んでください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"accept": accept}),
    })
}

fn a154_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.a154_paymaster_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// D149 臨時労働者 (Casual Worker): canonical Web view of the owner's
/// exclusive choice after another player's Quarry (石切り場) use. Only the
/// human owner (seat 0) is shown this decision. The stable branch advertises
/// the cells that are legal RIGHT NOW (`free_stable_site_candidates` with the
/// printed card's unrestricted scope); the answer is re-validated when it is
/// resolved, so the list is a hint and never a stored grant.
fn d149_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (_, offer) = pending.d149_casual_worker_offer()?;
    let actor = offer.get("actor")?.as_u64()?;
    let space: Space = serde_json::from_value(offer.get("space")?.clone()).ok()?;
    if !matches!(space, Space::WesternQuarry | Space::EasternQuarry) {
        return None;
    }
    let player = game.public.players.get(pending.player)?;
    let cells = crate::other_player_interrupt_t3_ops::d149_stable_sites(player);
    let mut options = vec![json!({"choice": "food", "food": 1})];
    if !cells.is_empty() {
        options.push(json!({"choice": "stable", "cells": cells}));
    }
    Some(json!({
        "type": "d149_casual_worker",
        "decision_id": id,
        "player": 0,
        "source_card": "D149",
        "actor": actor,
        "space": space,
        "options": options,
    }))
}

fn d149_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = d149_offer(game, pending, id).ok_or("現在の臨時労働者の選択ではありません。")?;
    let options = offer["options"]
        .as_array()
        .ok_or("臨時労働者の選択肢がありません")?;
    let object = input
        .as_object()
        .ok_or("食料1を得るか厩を建てるか辞退してください")?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "decision_id" | "choice" | "cell"))
    {
        return Err("臨時労働者の選択肢を確認してください".into());
    }
    if object.contains_key("cell") && object.get("choice").and_then(Value::as_str) != Some("stable")
    {
        return Err("厩を建てる場合だけマスを指定してください".into());
    }
    let choice = object.get("choice").and_then(Value::as_str);
    match choice {
        // `choice: null` is the explicit decline the browser sends; a bare
        // decision only is accepted too, matching the other owner offers.
        None if object.len() <= 2 && !object.contains_key("cell") => {
            Ok(PendingResolution::Custom {
                payload: json!({"accept": false}),
            })
        }
        Some("food") if object.len() == 2 => Ok(PendingResolution::Custom {
            payload: json!({"accept": true, "choice": "food"}),
        }),
        Some("stable") if object.len() == 3 => {
            let cell = object
                .get("cell")
                .and_then(Value::as_u64)
                .and_then(|cell| usize::try_from(cell).ok())
                .ok_or("厩を建てるマスを選んでください")?;
            let legal = options
                .iter()
                .find(|option| option["choice"] == "stable")
                .and_then(|option| option["cells"].as_array())
                .is_some_and(|cells| {
                    cells
                        .iter()
                        .any(|value| value.as_u64() == Some(cell as u64))
                });
            if !legal {
                return Err("いま厩を建てられるマスではありません".into());
            }
            Ok(PendingResolution::Custom {
                payload: json!({"accept": true, "choice": "stable", "cell": cell}),
            })
        }
        _ => Err("食料1を得るか厩を建てるか辞退してください".into()),
    }
}

fn d149_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.d149_casual_worker_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn a156_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    a156_buyer_offer(pending, id).ok_or("現在の買い付け人の選択ではありません。")?;
    if !input.as_object().is_some_and(|value| value.len() == 2) {
        return Err("受諾または辞退を選んでください。".into());
    }
    let accept = input
        .get("a156_accept")
        .or_else(|| input.get("accept"))
        .and_then(Value::as_bool)
        .ok_or("受諾または辞退を選んでください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"accept": accept}),
    })
}

fn a156_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.a156_buyer_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// Deterministic CPU answer for one cross-player optional-tail offer, used
/// to record CPU-owned prefix offers before the first human tail decision.
fn optional_tail_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player == 0 || !pending.is_optional_tail_offer() {
        return None;
    }
    a159_cpu_default(pending)
        .or_else(|| a156_cpu_default(pending))
        .or_else(|| a154_cpu_default(pending))
        .or_else(|| a128_cpu_default(pending))
        .or({
            if matches!(&pending.kind, PendingKind::C152PuppeteerInterrupt { .. }) {
                Some(PendingResolution::C152PuppeteerInterrupt { detail: None })
            } else {
                None
            }
        })
        .or_else(|| pending.headless_default_resolution())
}

fn a156_buyer_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A156" || payload.get("type").and_then(Value::as_str) != Some("a156_buyer") {
        return None;
    }
    let space: crate::model::Space = serde_json::from_value(payload.get("space")?.clone()).ok()?;
    Some(json!({
        "type": "a156_buyer",
        "decision_id": id,
        "source_card": "A156",
        "player": 0,
        "actor": payload.get("actor"),
        "space": space,
    }))
}

/// A158 台所の芸術家 (Culinary Artist): the owner's optional printed
/// 1 wheat / sheep / vegetable -> 4 / 5 / 7 food exchange when another player
/// uses Traveling Players. Only affordable options are advertised; the view
/// records the exact give/receive rates so preview and settlement agree.
fn is_a158_web_offer(pending: &PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "A158"
                && payload.get("type").and_then(Value::as_str) == Some("a158_culinary_artist")
    )
}

fn a158_culinary_artist_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !is_a158_web_offer(pending) {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    let options = payload.get("options")?.as_array()?;
    let mut choices = Vec::new();
    for option in options {
        let key = option.as_str()?;
        let exchange = crate::other_player_interrupt_t3_ops::A158ExchangeChoice::from_key(key)?;
        let (give, good) = match exchange {
            crate::other_player_interrupt_t3_ops::A158ExchangeChoice::Wheat => ("grain", "wheat"),
            crate::other_player_interrupt_t3_ops::A158ExchangeChoice::Sheep => ("sheep", "sheep"),
            crate::other_player_interrupt_t3_ops::A158ExchangeChoice::Vegetable => {
                ("vegetable", "vegetable")
            }
        };
        choices.push(json!({
            "choice": key,
            "give": give,
            "good": good,
            "give_amount": 1,
            "food": exchange.food_reward(),
        }));
    }
    Some(json!({
        "type": "a158_culinary_artist",
        "decision_id": id,
        "source_card": "A158",
        "player": 0,
        "actor": payload.get("actor"),
        "space": payload.get("space"),
        "options": choices,
    }))
}

fn a158_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = a158_culinary_artist_offer(pending, id)
        .ok_or("現在の台所の芸術家の選択ではありません。")?;
    let choice = input
        .get("a158_choice")
        .ok_or("交換する品物を選ぶか辞退してください。")?;
    let payload = if choice.is_null() {
        json!({ "choice": null })
    } else {
        let key = choice
            .as_str()
            .ok_or("交換する品物を選ぶか辞退してください。")?;
        let offered = offer["options"]
            .as_array()
            .is_some_and(|options| options.iter().any(|option| option["choice"] == key));
        if !offered {
            return Err("提示された交換ではありません。".into());
        }
        json!({ "choice": key })
    };
    Ok(PendingResolution::Custom { payload })
}

fn a158_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && is_a158_web_offer(pending) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn build_stable_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::BuildStable {
        source_card,
        valid_sites,
        wood_cost,
        trigger_space,
    } = &pending.kind
    else {
        return None;
    };
    if source_card == "A001" {
        return None;
    }
    let kind = if source_card == "D016" {
        "build_stable_before_space"
    } else {
        "build_stable"
    };
    Some(json!({
        "type": kind,
        "decision_id": id,
        "source_card": source_card,
        "valid_sites": valid_sites,
        "wood_cost": wood_cost,
        "trigger_space": trigger_space,
    }))
}

fn e148_place_triggered_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::PlaceTriggeredReservedStable {
        source_card,
        trigger_space,
        valid_sites,
    } = &pending.kind
    else {
        return None;
    };
    Some(json!({
        "type": "e148_place_triggered_reserved_stable",
        "decision_id": id,
        "player": 0,
        "source_card": source_card,
        "trigger_space": trigger_space,
        "valid_sites": valid_sites,
    }))
}

fn e148_place_triggered_answer(
    input: &Value,
    id: u64,
    valid_sites: &[usize],
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|input| input.len() == 2) {
        return Err("提示された厩の建設場所を選んでください。".into());
    }
    let site_index = input
        .get("site_index")
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < valid_sites.len())
        .ok_or("提示された厩の建設場所を選んでください。")?;
    Ok(PendingResolution::PlaceTriggeredReservedStable { site_index })
}

fn build_stable_answer(
    input: &Value,
    pending: &PendingDecision,
) -> Result<PendingResolution, String> {
    let PendingKind::BuildStable { valid_sites, .. } = &pending.kind else {
        return Err("現在の厩建設の選択ではありません。".into());
    };
    if build_stable_offer(pending, pending.id).is_none() || input.get("wood_cost").is_some() {
        return Err("現在の厩建設の選択ではありません。".into());
    }
    let site_index: Option<usize> = match input.get("build_stable_site") {
        Some(Value::Null) => None,
        Some(value) => value
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|index| *index < valid_sites.len())
            .map(Some)
            .ok_or("提示された建設場所を選んでください。")?,
        None => return Err("提示された建設場所を選んでください。".into()),
    };
    Ok(PendingResolution::BuildStable { site_index })
}

/// Card-triggered optional renovation: `PendingKind::Renovate` (the printed
/// payment needs no further choice) and `PendingKind::RenovationPayment` (the
/// owner must choose which payment to spend). B128 配管工, A013 改築事業所,
/// B001 裕福な生活 and the other `OnPlayRenovate` /
/// `AfterWorkerSpaceGrantRenovation` cards hand out this pending; before this
/// view the Web game stopped with `{"type":"unsupported"}` and the turn could
/// not continue.
///
/// `RenovationPayment` is the canonical three-way payment choice
/// (Issue #3921): the printed charge, the B145 薪木集め wood-for-reed
/// substitution (`PendingResolution::RenovateWithWood`), or declining. The
/// engine only builds it when a substitution payment is legal, so
/// `ordinary: false` means "the printed charge is unaffordable, but the wood
/// replacement is" — dropping that offer silently loses a legal renovation,
/// which is why both variants quote their own payment here instead of
/// leaving the choice to a headless default.
///
/// D002 住居計画 keeps its staged `dwelling_plan_renovation` construction
/// offer, which also moves the traveling card, so this view never shadows it.
fn renovate_offer_view(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (source_card, cost, target_house, ordinary) = match &pending.kind {
        PendingKind::Renovate {
            source_card,
            cost,
            target_house,
        } => (source_card, *cost, *target_house, true),
        PendingKind::RenovationPayment {
            source_card,
            cost,
            target_house,
            ordinary,
        } => (source_card, *cost, *target_house, *ordinary),
        _ => return None,
    };
    if crate::on_play_real_actions::is_dwelling_plan_pending(game, pending, 0) {
        return None;
    }
    // Only the interactive payment variant owns a real choice; `Renovate`
    // promises the printed charge is the only payment.
    let payment_choice = matches!(&pending.kind, PendingKind::RenovationPayment { .. });
    let ordinary_quote = if ordinary {
        renovation_payment_quote(game, pending.player, cost, target_house, None)
    } else {
        None
    };
    // B145's substitution charge, quoted exactly as the answer settles it.
    // A wood quote that spends the same goods as the printed charge is not a
    // choice, so it is never offered twice.
    let wood_quote = if payment_choice {
        renovation_payment_quote(
            game,
            pending.player,
            cost,
            target_house,
            Some(game.card_set.card_set()),
        )
        .filter(|(_, wood)| Some(wood) != ordinary_quote.as_ref().map(|(_, quote)| quote))
    } else {
        None
    };
    let target = ordinary_quote
        .as_ref()
        .map(|(target, _)| *target)
        .or_else(|| wood_quote.as_ref().map(|(target, _)| *target))?;
    let ordinary = ordinary && ordinary_quote.is_some();
    let mut view = json!({
        "type": "renovate_offer",
        "player": 0,
        "decision_id": id,
        "source_card": source_card,
        "cost": cost,
        "target_house": target,
        "ordinary": ordinary,
        "payment": ordinary_quote
            .as_ref()
            .map_or_else(|| json!([]), |(_, quote)| quote["payment"].clone()),
        "pile_payment": ordinary_quote
            .as_ref()
            .map_or_else(|| json!([]), |(_, quote)| quote["pile_payment"].clone()),
    });
    if payment_choice {
        view["payment_choice"] = json!(true);
        view["wood"] = wood_quote.map_or(Value::Null, |(_, quote)| quote);
    }
    Some(view)
}

/// Quote one renovation payment the way the answer settles it: the printed
/// charge (`selected: None`) or B145's wood-for-reed charge (`selected:
/// Some(card_set)`), including the E123 pile goods the charge spends first.
/// Returns the resulting house and the goods actually spent.
fn renovation_payment_quote(
    game: &Game,
    player: usize,
    cost: crate::cards::RenovateCost,
    target_house: Option<crate::model::House>,
    selected: Option<&crate::cards::CardSet>,
) -> Option<(crate::model::House, Value)> {
    let owner = game.public.players.get(player)?;
    let mut stacks = game.public.card_stacks.clone();
    let (target, after) = crate::engine::renovation_payment_with_e123_stack(
        owner,
        cost,
        target_house,
        selected,
        Some(&mut stacks),
    )?;
    let payment: Vec<_> = crate::returning_home::ALL_GOODS
        .into_iter()
        .filter_map(|good| {
            let amount = owner.supply.get(good).saturating_sub(after.get(good));
            (amount > 0).then(|| json!({"good": good, "amount": amount}))
        })
        .collect();
    let remaining =
        crate::card_stack::get_stack(&stacks, player, "E123").map_or(0, |s| s.items.len());
    let pile: Vec<_> = crate::card_stack::get_stack(&game.public.card_stacks, player, "E123")
        .into_iter()
        .flat_map(|s| s.items.iter().skip(remaining))
        .filter_map(|token| match token {
            crate::card_stack::CardStackToken::Good(good) => Some(*good),
            _ => None,
        })
        .collect();
    Some((target, json!({ "payment": payment, "pile_payment": pile })))
}

/// Whether B145 薪木集め's printed substitution ("pay 1 wood instead of 1
/// reed") can pay this renovation right now. Only that rule makes
/// `PendingResolution::RenovateWithWood` legal for a `RenovationPayment`.
fn renovation_wood_payment_available(
    game: &Game,
    player: usize,
    cost: crate::cards::RenovateCost,
    target_house: Option<crate::model::House>,
) -> bool {
    renovation_payment_quote(
        game,
        player,
        cost,
        target_house,
        Some(game.card_set.card_set()),
    )
    .is_some()
}

/// Answer for the renovate offer. `RenovationPayment` accepts the canonical
/// payment choice (`renovation_payment`: `ordinary` / `wood` / `decline`) and
/// keeps the legacy `renovate_confirmed` boolean, which can no longer confirm
/// a renovation whose printed charge is unaffordable. `Renovate` accepts only
/// the boolean because the printed payment is its only payment.
fn renovate_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
) -> Result<PendingResolution, String> {
    if !input.as_object().is_some_and(|fields| fields.len() == 2) {
        return Err("改築の回答に余分な項目があります。".into());
    }
    if let Some(choice) = input.get("renovation_payment") {
        let choice = choice
            .as_str()
            .ok_or("改築の支払い方法を選んでください。")?;
        let PendingKind::RenovationPayment {
            cost,
            target_house,
            ordinary,
            ..
        } = &pending.kind
        else {
            return Err("この改築は支払い方法を選べません。".into());
        };
        let wood_available =
            renovation_wood_payment_available(game, pending.player, *cost, *target_house);
        return match choice {
            "ordinary" if *ordinary => Ok(PendingResolution::Renovate { confirmed: true }),
            "wood" if wood_available => Ok(PendingResolution::RenovateWithWood),
            "decline" => Ok(PendingResolution::Renovate { confirmed: false }),
            _ => Err("提示された改築の支払い方法を選んでください。".into()),
        };
    }
    let confirmed = input["renovate_confirmed"]
        .as_bool()
        .ok_or("改築するか辞退するかを指定してください。")?;
    if confirmed
        && matches!(
            &pending.kind,
            PendingKind::RenovationPayment {
                ordinary: false,
                ..
            }
        )
    {
        return Err("通常の支払いでは改築できません。木材での代用か辞退を選んでください。".into());
    }
    Ok(PendingResolution::Renovate { confirmed })
}

fn c146_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    match &pending.kind {
        PendingKind::PlaceResourcePairsOnCard {
            source_card,
            candidate_pairs,
            count,
        } => Some(json!({
            "type":"c146_place_pairs","player":0,"decision_id":id,
            "source_card":source_card,"candidate_pairs":candidate_pairs,"count":count
        })),
        PendingKind::ClaimPlacedResourcePair {
            source_card,
            available_pairs,
        } => Some(json!({
            "type":"c146_claim_pair","player":0,"decision_id":id,
            "source_card":source_card,"available_pairs":available_pairs
        })),
        _ => None,
    }
}

fn c146_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if pending.player != 0 {
        return Err("C146 decision belongs to another player".into());
    }
    match &pending.kind {
        PendingKind::PlaceResourcePairsOnCard { .. } => {
            let pairs = serde_json::from_value(input.get("pairs").cloned().ok_or("missing pairs")?)
                .map_err(|_| "invalid C146 pairs")?;
            Ok(PendingResolution::PlaceResourcePairsOnCard { pairs })
        }
        PendingKind::ClaimPlacedResourcePair { .. } => {
            let pair = serde_json::from_value(input.get("pair").cloned().ok_or("missing pair")?)
                .map_err(|_| "invalid C146 pair")?;
            Ok(PendingResolution::ClaimPlacedResourcePair { pair })
        }
        _ => Err("expected a C146 decision".into()),
    }
}

fn c153_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (source_card, offer) = pending.c153_pattern_maker_offer()?;
    Some(json!({
        "type":"c153_pattern_maker_exchange","player":0,"decision_id":id,
        "source_card":source_card,"actor_seat":offer["actor_seat"],
        "from_house":offer["from_house"],"to_house":offer["to_house"],
        "wood_cost":2,"grain":1,"food":1,"bonus_points":1,
    }))
}

fn c153_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    c153_offer(pending, id).ok_or("C153 decision belongs to another player")?;
    if !input.as_object().is_some_and(|fields| fields.len() == 2) {
        return Err("C153の交換または辞退を選んでください。".into());
    }
    let confirmed = input["confirmed"]
        .as_bool()
        .ok_or("C153の交換または辞退を選んでください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"confirmed": confirmed}),
    })
}

fn d161_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (source_card, offer) = pending.d161_cabbage_buyer_offer()?;
    Some(json!({
        "type":"d161_cabbage_buyer","player":0,"decision_id":id,
        "source_card":source_card,"actor_seat":offer["actor_seat"],
        "from_house":offer["from_house"],"to_house":offer["to_house"],
        "improvement_size":offer["improvement_size"],
        "improvement_receipt":offer["improvement_receipt"],
        "price":offer["price"],"vegetable":1,
    }))
}

fn d161_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    d161_offer(pending, id).ok_or("現在のキャベツ買いの選択ではありません。")?;
    let accept = input
        .as_object()
        .filter(|fields| fields.len() == 2)
        .and_then(|fields| fields.get("accept"))
        .and_then(Value::as_bool)
        .ok_or("野菜を買うか、辞退を選んでください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"accept": accept}),
    })
}

fn is_e148_reserve_stables(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::ReserveStablesOnActionSpaces { source_card, .. } if source_card == "E148")
}

fn e148_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && is_e148_reserve_stables(pending) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn e087_end_offer(game: &Game, pending: &PendingDecision) -> Option<Value> {
    use crate::cards::per_card_generated::e087;
    if pending.player != 0 {
        return None;
    }
    if e087::is_order_offer(pending) {
        return Some(
            json!({"type":"e087_d130_order","player":0,"source_card":"E087",
            "decision_id":pending.id,"cards":["D130","E087"]}),
        );
    }
    if !e087::is_offer(pending) {
        return None;
    }
    Some(
        json!({"type":"work_phase_end_renovate","player":0,"source_card":"E087",
        "decision_id":pending.id,"options":e087::payment_options(game, pending.player)}),
    )
}

fn e087_end_answer(
    game: &Game,
    pending: &PendingDecision,
    input: &Value,
) -> Result<PendingResolution, String> {
    use crate::cards::per_card_generated::e087;
    use crate::work_phase_end_triggers::E087RenovationChoice;
    check_construction_id(input, pending.id)?;
    if pending.player != 0 {
        return Err("現在の労働終了の選択ではありません。".into());
    }
    if e087::is_order_offer(pending) {
        if !input.as_object().is_some_and(|object| object.len() == 2) {
            return Err("先に解決するカードを選んでください。".into());
        }
        let first = input["e087_first"]
            .as_str()
            .ok_or("先に解決するカードを選んでください。")?;
        if !matches!(first, "D130" | "E087") {
            return Err("提示された効果を選んでください。".into());
        }
        return Ok(PendingResolution::Custom {
            payload: json!({"first":first,"manual":true}),
        });
    }
    if !e087::is_offer(pending) {
        return Err("現在の改築名人の選択ではありません。".into());
    }
    let choice: E087RenovationChoice = serde_json::from_value(input["e087_choice"].clone())
        .map_err(|_| "改築の軽減資材か辞退を選んでください。")?;
    let target_house = if choice == E087RenovationChoice::Decline {
        if !input.as_object().is_some_and(|object| object.len() == 2) {
            return Err("辞退に改築先を指定できません。".into());
        }
        None
    } else {
        if !input.as_object().is_some_and(|object| object.len() == 3)
            || !e087::payment_options(game, pending.player)
                .iter()
                .any(|option| {
                    option["choice"] == input["e087_choice"]
                        && option["target_house"] == input["target_house"]
                })
        {
            return Err("提示された改築先と軽減資材の組を選んでください。".into());
        }
        Some(
            serde_json::from_value(input["target_house"].clone())
                .map_err(|_| "改築先が不正です。")?,
        )
    };
    Ok(PendingResolution::E087Renovation {
        choice,
        target_house,
        manual: true,
    })
}

fn e087_cpu_end_answer(pending: &PendingDecision) -> Option<PendingResolution> {
    use crate::cards::per_card_generated::e087;
    use crate::work_phase_end_triggers::E087RenovationChoice;
    if pending.player == 0 {
        return None;
    }
    if e087::is_order_offer(pending) {
        return Some(PendingResolution::Custom {
            payload: json!({"first":"D130","manual":true}),
        });
    }
    e087::is_offer(pending).then_some(PendingResolution::E087Renovation {
        choice: E087RenovationChoice::Decline,
        target_house: None,
        manual: true,
    })
}

fn e026_sow_view(game: &Game, pending: &PendingDecision) -> Option<Value> {
    if pending.player != 0 || !crate::e026_sundial::is_offer(pending) {
        return None;
    }
    let PendingKind::WorkPhaseEndSowOffer {
        max_plantings,
        allow_bake,
        ..
    } = &pending.kind
    else {
        return None;
    };
    let owner = &game.public.players[pending.player];
    let planting_cells: Vec<usize> = owner
        .farm
        .iter()
        .enumerate()
        .filter_map(|(cell, farm_cell)| {
            matches!(
                farm_cell.tile,
                crate::model::Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
            .then_some(cell)
        })
        .collect();
    let baking_sources: Vec<Value> = if *allow_bake {
        crate::baking_capability::owned_baking_sources(&game.card_set.definitions, owner)
            .into_iter()
            .filter_map(|source| {
                source.profile().map(|profile| {
                    json!({
                        "source": source,
                        "max_grain": profile.max_grain,
                        "food_per_grain": profile.food_per_grain,
                    })
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(json!({
        "type": "e026_sow",
        "player": 0,
        "source_card": "E026",
        "decision_id": pending.id,
        "max_plantings": max_plantings,
        "allow_bake": allow_bake,
        "planting_cells": planting_cells,
        "baking_sources": baking_sources,
    }))
}

fn e026_sow_answer(pending: &PendingDecision, input: &Value) -> Result<PendingResolution, String> {
    if pending.player != 0 || !crate::e026_sundial::is_offer(pending) {
        return Err("現在の日時計の選択ではありません。".into());
    }
    if input["decision_id"].as_u64() != Some(pending.id) {
        return Err("現在の日時計の選択ではありません。".into());
    }
    let PendingKind::WorkPhaseEndSowOffer {
        max_plantings,
        allow_bake,
        ..
    } = &pending.kind
    else {
        return Err("現在の日時計の選択ではありません。".into());
    };
    let plantings: Vec<crate::engine::Plant> = match input.get("plantings") {
        Some(value) if !value.is_null() => serde_json::from_value(value.clone())
            .map_err(|_| "種まきの指定が不正です。".to_string())?,
        _ => Vec::new(),
    };
    if plantings.len() > *max_plantings as usize {
        return Err("種まきは2枚までです。".into());
    }
    let baking: Vec<crate::engine::BakeAllocation> = match input.get("baking") {
        Some(value) if !value.is_null() => serde_json::from_value(value.clone())
            .map_err(|_| "パン焼きの指定が不正です。".to_string())?,
        _ => Vec::new(),
    };
    let baking_sources: Vec<crate::baking_capability::BakingSourceAllocation> =
        match input.get("baking_sources") {
            Some(value) if !value.is_null() => serde_json::from_value(value.clone())
                .map_err(|_| "パン焼きの指定が不正です。".to_string())?,
            _ => Vec::new(),
        };
    if (!baking.is_empty() || !baking_sources.is_empty()) && !*allow_bake {
        return Err("この日時計ではパン焼きを指定できません。".into());
    }
    if plantings.is_empty() && baking.is_empty() && baking_sources.is_empty() {
        return Ok(PendingResolution::WorkPhaseEndSow {
            detail: None,
            manual: true,
        });
    }
    let detail = if baking_sources.is_empty() {
        crate::engine::Detail::SowDetailed { plantings, baking }
    } else {
        if !plantings.is_empty() || !baking.is_empty() {
            return Err("小改善の窯でパン焼きするときは植え付けを同時に指定できません。".into());
        }
        crate::engine::Detail::BakeWithSources {
            baking: baking_sources,
        }
    };
    Ok(PendingResolution::WorkPhaseEndSow {
        detail: Some(detail),
        manual: true,
    })
}

fn e026_cpu_answer(pending: &PendingDecision) -> Option<PendingResolution> {
    (pending.player != 0 && crate::e026_sundial::is_offer(pending)).then_some(
        PendingResolution::WorkPhaseEndSow {
            detail: None,
            manual: true,
        },
    )
}

fn e148_reserve_stables_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !is_e148_reserve_stables(pending) {
        return None;
    }
    let PendingKind::ReserveStablesOnActionSpaces {
        source_card,
        candidate_spaces,
        max_stables,
    } = &pending.kind
    else {
        return None;
    };
    Some(json!({
        "type": "e148_reserve_stables",
        "decision_id": id,
        "player": 0,
        "source_card": source_card,
        "candidate_spaces": candidate_spaces,
        "max_stables": max_stables,
    }))
}

fn e148_reserve_stables_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    let not_offer = "現在の怠け者の予約選択ではありません。";
    if e148_reserve_stables_offer(pending, id).is_none()
        || input.get("decision_id").and_then(Value::as_u64) != Some(id)
        || !input.as_object().is_some_and(|obj| obj.len() == 2)
    {
        return Err(not_offer.into());
    }
    let value = input.get("e148_reserve_stables").ok_or(not_offer)?;
    let PendingKind::ReserveStablesOnActionSpaces {
        candidate_spaces,
        max_stables,
        ..
    } = &pending.kind
    else {
        return Err(not_offer.into());
    };
    let Some(selected) = value.as_array() else {
        return Err("予約するアクションスペースを指定してください。".into());
    };
    if selected.len() > *max_stables {
        return Err("選べるアクションスペースの数を超えています。".into());
    }
    let mut spaces: Vec<Space> = Vec::with_capacity(selected.len());
    for selected_index in selected {
        let Some(raw_index) = selected_index.as_u64() else {
            return Err("予約するアクションスペースを指定してください。".into());
        };
        let Ok(index) = usize::try_from(raw_index) else {
            return Err("予約するアクションスペースを指定してください。".into());
        };
        let Some(space) = candidate_spaces.get(index).copied() else {
            return Err("提示されたアクションスペースを選んでください。".into());
        };
        if spaces.contains(&space) {
            return Err("同じアクションスペースは1回だけ予約できます。".into());
        }
        spaces.push(space);
    }
    Ok(PendingResolution::ReserveStablesOnActionSpaces { spaces })
}

fn e167_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_e167_dairy_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    let mut choices = payload["good_options"].as_array()?.clone();
    if let Some(animal) = payload
        .get("animal_option")
        .filter(|choice| !choice.is_null())
    {
        choices.push(animal.clone());
    }
    Some(json!({
        "type": "e167_dairy_crier",
        "decision_id": id,
        "options": choices,
    }))
}

fn e167_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = e167_offer(pending, id).ok_or("現在の酪農家の選択ではありません。")?;
    let index = input["choice_index"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("食料か羊を選んでください。")?;
    let choice = offer["options"]
        .as_array()
        .and_then(|options| options.get(index))
        .cloned()
        .ok_or("提示された品物ではありません。")?;
    Ok(PendingResolution::Custom { payload: choice })
}

fn e167_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.is_e167_dairy_offer() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// E106 急ぎの売り手 (Emergency Seller): the owner's optional sale of building
/// resources, paused as a Custom decision by the on-play path. The view lists
/// each sellable good under its answer key (wood/clay/reed/stone) with the
/// stock and the food per unit, plus the shared family-size cap. The engine
/// (`apply_e106_emergency_seller`) stays the final validator.
fn is_e106_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, payload }
        if source_card == "E106" && payload["type"] == "e106_emergency_seller")
}

fn e106_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && is_e106_offer(pending) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn e106_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !is_e106_offer(pending) {
        return None;
    }
    let cap = pending.context.get("cap")?.as_u64()?;
    let stock = pending.context.get("available")?.as_array()?;
    let available = [
        ("wood", Good::Wood),
        ("clay", Good::Clay),
        ("reed", Good::Reed),
        ("stone", Good::Stone),
    ]
    .into_iter()
    .filter_map(|(key, good)| {
        let good_value = serde_json::to_value(good).ok()?;
        let entry = stock.iter().find(|entry| entry["good"] == good_value)?;
        Some(json!({
            "good": key,
            "count": entry["count"].clone(),
            "food_each": entry["food_each"].clone(),
        }))
    })
    .collect::<Vec<_>>();
    Some(json!({
        "type": "e106_emergency_seller",
        "decision_id": id,
        "family_cap": cap,
        "available": available,
    }))
}

/// Builds the E106 resolution from `{"decision_id", "sell": {good: count}}`.
/// Omitting `sell` (or sending `{}`) declines the optional sale. Counts are
/// checked against the offered stock and the family cap here so the player
/// gets a precise message; the engine re-validates the exchange on apply.
fn e106_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id)
        || !input
            .as_object()
            .is_some_and(|obj| obj.keys().all(|key| key == "decision_id" || key == "sell"))
    {
        return Err("現在の急ぎの売り手の選択ではありません。".into());
    }
    let offer = e106_offer(pending, id).ok_or("現在の急ぎの売り手の選択ではありません。")?;
    let available = offer["available"].as_array().cloned().unwrap_or_default();
    let cap = offer["family_cap"].as_u64().unwrap_or(0);
    let mut sell = serde_json::Map::new();
    let mut total = 0_u64;
    if let Some(answer) = input.get("sell") {
        let answer = answer
            .as_object()
            .ok_or("売る建築資材の数を入力してください。")?;
        for (key, count) in answer {
            let count = count
                .as_u64()
                .ok_or("売る数は0以上の整数で入力してください。")?;
            if !["wood", "clay", "reed", "stone"].contains(&key.as_str()) {
                return Err("その建築資材は売れません。".into());
            }
            if count == 0 {
                continue;
            }
            let stock = available
                .iter()
                .find(|entry| entry["good"] == key.as_str())
                .and_then(|entry| entry["count"].as_u64())
                .ok_or("その建築資材は売れません。")?;
            if count > stock {
                return Err("売る数が手持ちの建築資材を超えています。".into());
            }
            total = total.checked_add(count).ok_or("売る数が多すぎます。")?;
            sell.insert(key.clone(), json!(count));
        }
    }
    if total > cap {
        return Err("売る数は家族の人数までです。".into());
    }
    Ok(PendingResolution::Custom {
        payload: json!({"type": "e106_emergency_seller", "sell": sell}),
    })
}

/// B167 厩舎長 (Stable Sergeant): the owner's optional pay-2-food bundle
/// (1 sheep + 1 boar + 1 cattle), paused as a Custom decision on play when
/// the owner can pay and house all three animals. The engine
/// (`apply_b167_stable_master`) stays the final validator.
fn is_b167_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, payload }
        if source_card == "B167" && payload["type"] == "b167_stable_master")
}

fn b167_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && is_b167_offer(pending) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn b167_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !is_b167_offer(pending) {
        return None;
    }
    Some(json!({
        "type": "b167_stable_master",
        "decision_id": id,
        "source_card": "B167",
        "food_cost": 2,
        "gains": [
            {"animal": "sheep", "amount": 1},
            {"animal": "boar", "amount": 1},
            {"animal": "cattle", "amount": 1},
        ],
    }))
}

fn b167_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id) {
        return Err("現在の厩舎長の選択ではありません。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("食料2を払って羊・猪・牛を得るか、辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"type": "b167_stable_master", "confirmed": confirmed}),
    })
}

fn cpu_c138_work_default(_game: &Game, pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player == 0 || !pending.is_c138_day_laborer_offer() {
        return None;
    }
    if !matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. } if completion.action.space == Space::DayLaborer)
    {
        return None;
    }
    pending.headless_default_resolution()
}

fn d093_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_d093_return_placed_person_home_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    Some(json!({
        "type": "d093_return_placed_person_home",
        "decision_id": id,
        "candidates": payload["candidates"],
        "sheep_cost": payload["sheep_cost"],
        "food_cost": payload["food_cost"],
    }))
}

fn d093_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = d093_offer(pending, id).ok_or("現在の人物帰宅の選択ではありません。")?;
    let space = input
        .get("return_space")
        .ok_or("人物を選ぶか、辞退してください。")?;
    if !space.is_null() {
        let choice: Space = serde_json::from_value(space.clone())
            .map_err(|_| "提示されたアクションスペースを選んでください。")?;
        let candidates: Vec<Space> = serde_json::from_value(offer["candidates"].clone())
            .map_err(|_| "人物の候補を確認できません。")?;
        if !candidates.contains(&choice) {
            return Err("その人物は帰宅できません。".into());
        }
    }
    Ok(PendingResolution::Custom {
        payload: json!({"space":space}),
    })
}

fn c042_extra_accumulation_offer(game: &Game, id: u64) -> Option<Value> {
    let decision = game.pending().filter(|decision| decision.player == 0)?;
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        return None;
    };
    if source_card != "C042"
        || payload.get("action").and_then(Value::as_str)
            != Some("c042_extra_accumulation_placement")
    {
        return None;
    }
    let spaces: Vec<Space> =
        serde_json::from_value(payload.get("candidate_spaces")?.clone()).ok()?;
    if spaces.is_empty() {
        return None;
    }
    Some(json!({
        "type": "c042_extra_accumulation",
        "decision_id": id,
        "source_card": "C042",
        "spaces": spaces,
    }))
}

fn place_on_other_and_extra_worker_offer(game: &Game, id: u64) -> Option<Value> {
    let decision = game.pending().filter(|decision| decision.player == 0)?;
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        return None;
    };
    if payload.get("type").and_then(Value::as_str) != Some("after_worker_optional")
        || payload.get("action").and_then(Value::as_str) != Some("place_on_other_and_extra_worker")
    {
        return None;
    }
    let space = payload.get("space")?.clone();
    let other_space = payload.get("other_space")?.clone();
    let good = payload.get("cost_good")?.clone();
    let amount = payload.get("cost_amount")?.clone();
    Some(json!({
        "type": "place_on_other_and_extra_worker",
        "decision_id": id,
        "source_card": source_card,
        "space": space,
        "other_space": other_space,
        "good": good,
        "amount": amount,
    }))
}

const HARVEST_SPEND_DECISION_ID_BASE: u64 = 0x5EED_0000;

fn harvest_spend_decision_id(round: u8) -> u64 {
    HARVEST_SPEND_DECISION_ID_BASE + u64::from(round)
}

// D125 uses a typed Custom purchase; do not route it through SpendResource
// or change the engine's recorded good/none continuation.
fn d125_purchase_offer(
    pending: &PendingDecision,
    id: u64,
    available_food: Option<u32>,
) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "D125" || payload["type"] != "buy_building_resource" {
        return None;
    }
    let ordinary = payload["wood_clay_reed_food_cost"].as_u64()?;
    let stone = payload["stone_food_cost"].as_u64()?;
    let options: Vec<Value> = [
        ("wood", ordinary),
        ("clay", ordinary),
        ("reed", ordinary),
        ("stone", stone),
    ]
    .into_iter()
    .filter(|(_, cost)| available_food.is_none_or(|food| u64::from(food) >= *cost))
    .map(|(good, cost)| json!({"good":good,"food_cost":cost}))
    .collect();
    Some(
        json!({"type":"d125_buy_building_resource","source_card":"D125",
        "decision_id":id,"player":0,"optional":true,"options":options}),
    )
}

fn d125_purchase_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    d125_purchase_offer(pending, id, None).ok_or("現在の森林交易人の選択ではありません。")?;
    if !input
        .as_object()
        .is_some_and(|object| object.len() == 2 && object.contains_key("good"))
    {
        return Err("建築資材を1つ選ぶか、辞退してください。".into());
    }
    let good = match &input["good"] {
        Value::Null => "none",
        Value::String(good) if matches!(good.as_str(), "wood" | "clay" | "reed" | "stone") => {
            good.as_str()
        }
        _ => return Err("提示された建築資材を1つ選んでください。".into()),
    };
    Ok(PendingResolution::Custom {
        payload: json!({"good":good}),
    })
}

fn after_worker_optional_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if let Some(offer) = d125_purchase_offer(pending, id, None) {
        return Some(offer);
    }
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card == "A082"
        && payload.get("type").and_then(Value::as_str)
            == Some("after_worker_optional_take_building_resource")
    {
        return Some(json!({
            "type": "a082_take_building_resource",
            "decision_id": id,
            "source_card": "A082",
            "candidates": pending.context.get("candidates").cloned().unwrap_or(json!([])),
            "default_space": pending.context.get("default_space").cloned().unwrap_or(Value::Null),
            "default_good": pending.context.get("default_good").cloned().unwrap_or(Value::Null),
        }));
    }
    if source_card == "A093"
        && payload.get("type").and_then(Value::as_str) == Some("optional_family_growth_after_room")
    {
        return Some(json!({
            "type": "a093_family_growth",
            "decision_id": id,
            "source_card": "A093",
            "wood_cost": payload.get("wood_cost").cloned().unwrap_or(json!(1)),
            "grain_cost": payload.get("grain_cost").cloned().unwrap_or(json!(1)),
        }));
    }
    if payload.get("type").and_then(Value::as_str) != Some("after_worker_optional") {
        return None;
    }
    let action = payload.get("action").and_then(Value::as_str)?;
    if source_card == "E078" && action == "building_resource_exchange" {
        return Some(json!({
            "type": "after_worker_optional",
            "decision_id": id,
            "source_card": source_card,
            "action": action,
            "supply": payload.get("supply"),
        }));
    }
    if source_card == "E127" && action == "optional_free_room" {
        return Some(json!({
            "type": "after_worker_optional",
            "decision_id": id,
            "source_card": source_card,
            "action": action,
            "room_sites": payload.get("room_sites"),
        }));
    }
    // C154 双子の研究者 rides the same shared decision shape: its handler
    // emits `after_worker_optional` / `buy_bonus_point` with the printed
    // 1 food -> 1 bonus point, and `points` is projected below. Without this
    // entry the owner's placement fell through `stage_human_work` to the
    // headless default, which silently declines the printed purchase.
    if !matches!(
        (source_card.as_str(), action),
        ("B017", "spend_plow_field")
            | ("B060", "pay_to_schedule_food")
            | ("B109", "optional_food_per_occupation")
            | ("A034", "after_fence_build_exchange")
            | ("A056", "optional_exchange")
            | ("C126", "optional_exchange")
            | ("C131", "play_occupation_for_food")
            | ("A138", "optional_food_per_person_and_good")
            | ("C154", "buy_bonus_point")
            | ("B123", "optional_stone_per_room")
            | ("B127", "optional_family_growth")
            | ("B146", "discard_for_building_resource")
            | ("B147", "optional_pay_good_gain_animal")
            | ("C114", "space_return_or_place_exchange")
            | ("C036", "space_return_or_place_exchange")
            | ("C102", "space_return_or_place_exchange")
            | ("D068", "space_return_or_place_exchange")
            | ("D101", "space_return_or_place_exchange")
            | ("D019", "space_return_or_place_exchange")
            | ("E075", "space_return_or_place_exchange")
            | ("C082", "optional_multi_exchange")
            | ("C168", "c168_day_laborer_animals")
            | ("D138", "animal_space_leave_one")
            | ("D103", "place_person_on_card_for_resources")
    ) {
        return None;
    }
    Some(json!({
        "type": "after_worker_optional",
        "decision_id": id,
        "source_card": source_card,
        "action": action,
        "space": payload.get("space"),
        "cost_good": payload.get("cost_good"),
        "cost_amount": payload.get("cost_amount"),
        "receive_good": payload.get("receive_good"),
        "receive_amount": payload.get("receive_amount"),
        "plow": payload.get("plow"),
        "rounds": payload.get("rounds"),
        "fence_amount": payload.get("fence_amount"),
        "food_amount": payload.get("food_amount"),
        "points": payload.get("points"),
        "food_gain": payload.get("food_gain"),
        "food_per_person": payload.get("food_per_person"),
        "bonus_good": payload.get("bonus_good"),
        "bonus_amount": payload.get("bonus_amount"),
        "animal": payload.get("animal"),
        "animal_amount": payload.get("animal_amount"),
        "animals": payload.get("animals"),
        "remaining_harvests": payload.get("remaining_harvests"),
        "good": payload.get("good"),
        "amount": payload.get("amount"),
        "gains": payload.get("gains"),
        "hand": payload.get("hand"),
        "place_on_space": payload.get("place_on_space"),
        "gain_goods": payload.get("gain_goods"),
        "gain_animal": payload.get("gain_animal"),
        "gain_bonus_points": payload.get("gain_bonus_points"),
        "is_extra_good": payload.get("is_extra_good"),
        "plow_fields": payload.get("plow_fields"),
        "cost_food": payload.get("cost_food"),
        "reward_options": payload.get("reward_options"),
    }))
}

fn after_worker_optional_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let Some(offer) = after_worker_optional_offer(pending, id) else {
        return Err("現在の任意効果の選択ではありません。".into());
    };
    if offer["type"] == "d125_buy_building_resource" {
        return d125_purchase_answer(input, pending, id);
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("この効果を適用するか辞退してください。")?;
    if !confirmed {
        return Ok(PendingResolution::Custom {
            payload: json!({"confirmed": false}),
        });
    }
    if offer["type"] == "a082_take_building_resource" {
        let candidates = offer["candidates"].as_array().cloned().unwrap_or_default();
        if candidates.is_empty() {
            return Err("取得できる建設資材がありません。".into());
        }
        if let Some(space_value) = input.get("space").filter(|value| !value.is_null()) {
            let chosen = candidates
                .iter()
                .find(|candidate| candidate["space"] == *space_value)
                .ok_or("提示された累積スペースを選んでください。")?;
            return Ok(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "space": chosen["space"],
                    "good": chosen["good"],
                }),
            });
        }
        return Ok(PendingResolution::Custom {
            payload: json!({
                "confirmed": true,
                "space": offer["default_space"],
                "good": offer["default_good"],
            }),
        });
    }
    if offer["source_card"] == "E078" && offer["action"] == "building_resource_exchange" {
        let exchanges: Vec<(Good, Good)> = serde_json::from_value(
            input
                .get("exchanges")
                .cloned()
                .ok_or("交換する資材を指定してください。")?,
        )
        .map_err(|err| err.to_string())?;
        return Ok(PendingResolution::Custom {
            payload: json!({"confirmed": true, "exchanges": exchanges}),
        });
    }
    if offer["source_card"] == "E127" && offer["action"] == "optional_free_room" {
        let room_site = input
            .get("room_site")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("建設する部屋の位置を選択してください。")?;
        if !offer["room_sites"].as_array().is_some_and(|sites| {
            sites
                .iter()
                .any(|site| site.as_u64() == Some(room_site as u64))
        }) {
            return Err("提示された部屋の位置を選択してください。".into());
        }
        return Ok(PendingResolution::Custom {
            payload: json!({"confirmed": true, "room_site": room_site}),
        });
    }
    if offer["source_card"] == "D103" {
        let reward = input
            .get("reward")
            .and_then(Value::as_str)
            .ok_or("D103 の報酬を選んでください。")?;
        let offered = offer["reward_options"]
            .as_array()
            .is_some_and(|options| options.iter().any(|option| option == reward));
        if !offered {
            return Err("提示された報酬を選んでください。".into());
        }
        return Ok(PendingResolution::Custom {
            payload: json!({"confirmed": true, "reward": reward}),
        });
    }
    Ok(PendingResolution::Custom {
        payload: match input.get("card_id").and_then(Value::as_str) {
            Some(card_id) => json!({"confirmed": true, "card_id": card_id}),
            None => json!({"confirmed": true}),
        },
    })
}

/// E053 ボアスピア (Boar Spear): the optional conversion of newly gained wild
/// boars into 4 food each. The engine offers it through
/// `CardHooks::e053_boar_spear_offer`; without a Web view the offer fell
/// through `stage_human_work` to the headless default and was declined.
fn e053_boar_spear_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_e053_boar_spear_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    Some(json!({
        "type": "boar_spear_convert",
        "decision_id": id,
        "source_card": "E053",
        "player": 0,
        "max_boars": payload.get("max_boars").cloned().unwrap_or(json!(0)),
    }))
}

// The final-worker Web preview must resume the same real FinishPlacement
// offer without running the harvest before its feeding form is committed.
fn e053_final_work_offer(pending: &PendingDecision, space: Space) -> bool {
    pending.player == 0
        && pending.is_e053_boar_spear_offer()
        && matches!(
            &pending.continuation,
            crate::pending::Continuation::PostWork { completion, .. }
                if completion.action.space == space
        )
}

fn e053_boar_spear_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer =
        e053_boar_spear_offer(pending, id).ok_or("現在のボアスピアの選択ではありません。")?;
    let max_boars = offer["max_boars"].as_u64().unwrap_or(0);
    let count = input
        .get("count")
        .and_then(Value::as_u64)
        .ok_or("変換する猪の数を指定してください。")?;
    if count > max_boars {
        return Err("得た頭数より多くの猪は変換できません。".into());
    }
    Ok(PendingResolution::Custom {
        payload: json!({"count": count}),
    })
}

/// E103 狼 (Wolf): the optional take of the top good on this card's pile
/// (moving it into the owner's supply and gaining 1 wild boar through the
/// ordinary animal accommodation funnel). The engine offers it through the
/// same E053-shaped `FinishPlacement` tail; without a Web view the offer fell
/// through `stage_human_work` to the headless decline default.
fn e103_wolf_take_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_e103_wolf_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    Some(json!({
        "type": "wolf_take_top",
        "decision_id": id,
        "source_card": "E103",
        "player": 0,
        "good": payload.get("good").cloned().unwrap_or(Value::Null),
    }))
}

// The final-worker Web preview must resume the same real FinishPlacement
// offer without running the harvest before its choice is committed.
fn e103_final_work_offer(pending: &PendingDecision, space: Space) -> bool {
    pending.player == 0
        && pending.is_e103_wolf_offer()
        && matches!(
            &pending.continuation,
            crate::pending::Continuation::PostWork { completion, .. }
                if completion.action.space == space
        )
}

fn e103_wolf_take_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if e103_wolf_take_offer(pending, id).is_none() {
        return Err("現在の狼の選択ではありません。".into());
    }
    let accept = input
        .get("accept")
        .and_then(Value::as_bool)
        .ok_or("狼の品物を受け取るか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"accept": accept}),
    })
}

fn c057_crudite_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::SpendResource {
        source_card,
        options,
        optional,
    } = &pending.kind
    else {
        return None;
    };
    if !matches!(source_card.as_str(), "C057" | "C143") || !*optional {
        return None;
    }
    Some(json!({
        "type": "spend_resource",
        "decision_id": id,
        "player": 0,
        "source_card": source_card,
        "options": options,
        "optional": optional,
    }))
}

fn c072_improvement_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    match &pending.kind {
        PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "C072" => {
            major_or_minor_improvement_view(pending, id)
        }
        _ => None,
    }
}

fn a137_take_other_accumulation_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A137"
        || payload.get("type").and_then(Value::as_str)
            != Some("after_worker_optional_take_other_accumulation")
    {
        return None;
    }
    let animal_side = payload
        .get("animal_side")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some(json!({
        "type": "a137_take_other_accumulation",
        "decision_id": id,
        "source_card": source_card,
        "other_space": payload.get("other_space"),
        "animal_side": animal_side,
    }))
}

fn a137_take_other_accumulation_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if a137_take_other_accumulation_offer(pending, id).is_none() {
        return Err("現在の任意効果の選択ではありません。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("この効果を適用するか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"confirmed": confirmed}),
    })
}

fn a147_animal_purchase_offer(game: &Game, id: u64) -> Option<Value> {
    let pending = game.pending().filter(|decision| decision.player == 0)?;
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A147"
        || payload.get("type").and_then(Value::as_str) != Some("optional_buy_animal")
        || payload.get("mode").and_then(Value::as_str) != Some("same")
    {
        return None;
    }
    let animal_name = payload.get("animal").and_then(Value::as_str)?;
    let animal = match animal_name {
        "sheep" => Animal::Sheep,
        "boar" => Animal::Boar,
        "cattle" => Animal::Cattle,
        _ => return None,
    };
    let cost = u32::try_from(payload.get("food_cost").and_then(Value::as_u64)?).ok()?;
    let player = &game.public.players[pending.player];
    let options: Vec<Value> =
        crate::card_events::fixed_animal_purchase_options(player, animal, cost, &game.card_set)
            .into_iter()
            .map(|plan| json!({"animal": animal_name, "cost": cost, "plan": plan}))
            .collect();
    if options.is_empty() {
        return None;
    }
    Some(json!({
        "type": "a147_animal_purchase",
        "decision_id": id,
        "player": 0,
        "source_card": source_card,
        "animal": animal_name,
        "cost": cost,
        "options": options,
    }))
}

fn a147_animal_purchase_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = a147_animal_purchase_offer(game, pending.id)
        .ok_or("現在の家畜購入の選択ではありません。")?;
    let payload = match input.get("option") {
        Some(Value::Null) => json!({"confirmed": false}),
        Some(option) => {
            let index = option
                .as_u64()
                .and_then(|number| usize::try_from(number).ok())
                .ok_or("買う家畜の置き先を選んでください。")?;
            offer["options"]
                .as_array()
                .and_then(|options| options.get(index))
                .cloned()
                .ok_or("現在選べる家畜の購入ではありません。")?
        }
        None => return Err("家畜を買うか辞退してください。".into()),
    };
    Ok(PendingResolution::Custom { payload })
}

fn d092_growth_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "D092" || payload["type"] != "optional_family_growth_penalty" {
        return None;
    }
    Some(json!({
        "type": "a168_d092_growth",
        "player": 0,
        "source_card": "D092",
        "decision_id": id,
        "bonus_point_delta": payload["bonus_point_delta"],
    }))
}

fn a027_oven_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A027"
        || payload.get("type").and_then(Value::as_str) != Some("a027_oven_build")
    {
        return None;
    }
    Some(json!({
        "type": "a027_oven_build",
        "player": 0,
        "source_card": "A027",
        "decision_id": id,
        "options": payload.get("options"),
    }))
}

fn a027_oven_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = a027_oven_offer(pending, id).ok_or("現在の窯建設の選択ではありません。")?;
    if !input.as_object().is_some_and(|object| object.len() == 2) {
        return Err("窯の選択または辞退を指定してください。".into());
    }
    let choice = input
        .get("improvement")
        .cloned()
        .ok_or("建設する窯を選ぶか、辞退してください。")?;
    if choice.is_null() {
        return Ok(PendingResolution::Custom {
            payload: json!({"improvement": null}),
        });
    }
    let improvement_id = choice.as_str().ok_or("建設する窯を選んでください。")?;
    let offered = offer["options"].as_array().is_some_and(|options| {
        options.iter().any(|option| {
            option.get("improvement_id").and_then(Value::as_str) == Some(improvement_id)
        })
    });
    if !offered {
        return Err("提示された窯ではありません。".into());
    }
    Ok(PendingResolution::Custom {
        payload: json!({"improvement": improvement_id}),
    })
}

fn d151_extra_placement_offer(game: &Game, id: u64) -> Option<Value> {
    let decision = game.pending().filter(|decision| decision.player == 0)?;
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        return None;
    };
    if source_card != "D151"
        || payload.get("type").and_then(Value::as_str) != Some("after_worker_optional")
        || payload.get("action").and_then(Value::as_str) != Some("d151_extra_placement_any_space")
    {
        return None;
    }
    let spaces = payload.get("candidate_spaces")?.clone();
    Some(json!({
        "type": "d151_extra_placement",
        "decision_id": id,
        "source_card": source_card,
        "spaces": spaces,
    }))
}

fn is_before_worker_gain_or_exchange_pending(decision: &crate::pending::PendingDecision) -> bool {
    matches!(
        &decision.kind,
        PendingKind::Custom { payload, .. } if payload["type"] == "before_worker_gain_or_exchange"
    )
}

fn before_worker_gain_or_exchange_offer(
    decision: &crate::pending::PendingDecision,
    id: u64,
) -> Option<Value> {
    if !is_before_worker_gain_or_exchange_pending(decision) {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        return None;
    };
    Some(json!({
        "type": "before_worker_gain_or_exchange",
        "decision_id": id,
        "player": decision.player,
        "source_card": source_card,
        "gain_good": payload["gain_good"],
        "gain_amount": payload["gain_amount"],
        "give_good": payload["give_good"],
        "receive_good": payload["receive_good"],
        "max_exchanges": payload["max_exchanges"],
    }))
}

fn before_worker_gain_or_exchange_answer(
    input: &Value,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let choice = match input.get("choice").and_then(Value::as_str) {
        Some("gain") => json!("gain"),
        Some("decline") => json!("decline"),
        Some("exchange") => {
            let count = input
                .get("count")
                .and_then(Value::as_u64)
                .ok_or("交換する木材の個数を指定してください。")?;
            json!({"exchange": {"count": count}})
        }
        _ => return Err("木材2を得るか、交換するかを選んでください。".into()),
    };
    Ok(PendingResolution::Custom {
        payload: json!({
            "type": "before_worker_gain_or_exchange",
            "choice": choice,
        }),
    })
}

// E138 家畜の専門家 (Livestock Expert): the printed effect is a mandatory
// species choice, and E138 is the only producer of `ChooseAnimalDouble`
// today. The owner cannot decline, so the offer carries no decline path.
fn livestock_double_options(pending: &PendingDecision) -> Option<&[(Animal, u32)]> {
    match &pending.kind {
        PendingKind::ChooseAnimalDouble {
            source_card,
            options,
        } if source_card == "E138" => Some(options),
        _ => None,
    }
}

fn livestock_double_view(pending: &PendingDecision, id: u64) -> Option<Value> {
    let options = livestock_double_options(pending)?;
    Some(json!({"type":"e138_animal_double", "decision_id":id,
        "source_card":"E138", "options":options}))
}

fn livestock_double_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if pending.player != 0
        || !input
            .as_object()
            .is_some_and(|object| object.len() == 2 && object.contains_key("e138_option"))
    {
        return Err("現在の家畜の専門家の選択ではありません。".into());
    }
    let index = input["e138_option"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("家畜を選んでください。")?;
    let (animal, _) = livestock_double_options(pending)
        .and_then(|options| options.get(index))
        .ok_or("選べない家畜です。")?;
    Ok(PendingResolution::ChooseAnimalDouble {
        animal: *animal,
        animal_plan: None,
    })
}

/// C167 家畜買い取り人: the human owner's affordable animal choices after a
/// rival's Fencing action. Housing is deliberately not a second client-side
/// rule: the engine applies the standard pasture/stable/pet/discard path when
/// the answer is resolved.
fn c167_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (_, offer) = pending.c167_cattle_buyer_offer()?;
    let actor = offer["actor"].as_u64()?;
    let space: Space = serde_json::from_value(offer["space"].clone()).ok()?;
    if space != Space::Fencing {
        return None;
    }
    let player = game.public.players.get(pending.player)?;
    let options: Vec<Value> = [
        (Animal::Sheep, "sheep"),
        (Animal::Boar, "boar"),
        (Animal::Cattle, "cattle"),
    ]
    .into_iter()
    .filter(|(animal, _)| player.supply.get(Good::Food) >= crate::other_player_interrupt_t3_ops::c167_food_cost(*animal))
    .map(|(animal, name)| {
        json!({"animal":name,"cost":crate::other_player_interrupt_t3_ops::c167_food_cost(animal)})
    })
    .collect();
    if options.is_empty() {
        return None;
    }
    Some(
        json!({"type":"c167_cattle_buyer","decision_id":id,"player":0,
        "source_card":"C167","actor":actor,"space":space,"options":options}),
    )
}

fn c167_answer(
    game: &Game,
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = c167_offer(game, pending, id).ok_or("現在の家畜買い取り人の選択ではありません")?;
    let options = offer["options"]
        .as_array()
        .ok_or("家畜の選択肢がありません")?;
    let animal_from_index = |value: &Value| -> Result<Option<String>, String> {
        if value.is_null() {
            return Ok(None);
        }
        let index = value
            .as_u64()
            .and_then(|number| usize::try_from(number).ok())
            .ok_or("提示された家畜を選んでください")?;
        let animal = options
            .get(index)
            .and_then(|option| option["animal"].as_str())
            .ok_or("提示された家畜を選んでください")?;
        Ok(Some(animal.to_owned()))
    };
    let animal_from_name = |value: &Value| -> Result<Option<String>, String> {
        if value.is_null() {
            return Ok(None);
        }
        let animal = value.as_str().ok_or("提示された家畜を選んでください")?;
        if !options
            .iter()
            .any(|option| option["animal"].as_str() == Some(animal))
        {
            return Err("現在買える家畜ではありません".into());
        }
        Ok(Some(animal.to_owned()))
    };
    let object = input.as_object().ok_or("家畜を買うか辞退してください")?;
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "decision_id" | "accept" | "choice_index" | "animal"
        )
    }) || (object.contains_key("choice_index") && object.contains_key("animal"))
    {
        return Err("家畜の選択肢を一つだけ指定してください".into());
    }
    let accept = object
        .get("accept")
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| "accept must be a boolean".to_string())
        })
        .transpose()?;
    let selection = if let Some(value) = object.get("choice_index") {
        animal_from_index(value)?
    } else if let Some(value) = object.get("animal") {
        animal_from_name(value)?
    } else {
        None
    };
    let has_selection = object.contains_key("choice_index") || object.contains_key("animal");
    if (accept == Some(true) && selection.is_none())
        || (accept == Some(false) && selection.is_some())
        || (accept.is_none() && !has_selection)
    {
        return Err("家畜を買うか辞退してください".into());
    }
    Ok(PendingResolution::Custom {
        payload: match selection {
            Some(animal) => json!({"accept":true,"animal":animal}),
            None => json!({"accept":false}),
        },
    })
}

// Only the real D083 animal-placement prefix on another seat's Fencing
// may precede the C167 owner choice through this extra staged route.
fn c167_d083_prefix_default(game: &Game, pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0
        && game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C167")
        // The shared animal-gain handler still labels its typed kind C147.
        // The phase dispatcher stamps the actual card and resume position.
        // Validate that genuine D083 receipt instead of broadening the gate.
        && pending.context["card"] == "D083"
        && matches!(
            &pending.kind,
            PendingKind::ChooseAnimalPlacement {
                source_card,
                animal: Animal::Boar,
                amount: 1,
            } if source_card == "C147" || source_card == "D083"
        )
        && matches!(
            &pending.continuation,
            crate::pending::Continuation::PostWork { player, resume, completion }
                if *player == pending.player
                    && completion.action.space == Space::Fencing
                    && resume.phase == crate::card_events::TriggerPhase::After
                    && game.public.players[*player]
                        .played_cards
                        .get(resume.after.card_index)
                        .is_some_and(|id| id == "D083")
        )
    {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn c167_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.c167_cattle_buyer_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// Bind the Web-only stage ID and its rendered offer to the reconstructed
/// engine state. This is deliberately separate from `Game::integrity_hash`:
/// the latter proves the engine state, while this value also covers the Web
/// stage identifier and payload persisted in the C167 sidecar.
fn c167_offer_integrity(game: &Game, offer_id: u64, offer: &Value) -> Result<String, String> {
    let mut hasher = Sha256::new();
    hasher.update(game.integrity_hash().as_bytes());
    hasher.update(offer_id.to_le_bytes());
    let offer_bytes = serde_json::to_vec(offer).map_err(|error| error.to_string())?;
    hasher.update(&offer_bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

fn a159_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (_, offer) = pending.a159_joiner_offer()?;
    let actor = offer["actor"].as_u64()?;
    let space: Space = serde_json::from_value(offer["space"].clone()).ok()?;
    let food =
        crate::multiplayer_and_pass_ops::MarineAccumSpace::from_space(space).a159_food_reward()?;
    Some(json!({"type":"a159_joiner_of_the_sea","decision_id":id,
        "actor":actor,"space":space,"wood":1,"food":food}))
}
fn a159_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    a159_offer(pending, id).ok_or("現在の海の指物師の選択ではありません。")?;
    if !input.as_object().is_some_and(|value| value.len() == 2) {
        return Err("受諾または辞退を選んでください。".into());
    }
    let accept = input["accept"]
        .as_bool()
        .ok_or("受諾または辞退を選んでください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"accept":accept}),
    })
}
fn a159_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.a159_joiner_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// A128 岸辺の建築士 (Riparian Builder): the owner's optional discounted room
/// build when another player uses Reed Bank. The view advertises every legal
/// room cell and the trigger-time discounted cost; the answer names one
/// chosen cell or declines with `cell: null`. The engine re-validates the
/// choice and re-prices against the house at resolution time.
fn a128_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (_, offer) = pending.a128_riparian_builder_offer()?;
    let actor = offer["actor"].as_u64()?;
    let space: Space = serde_json::from_value(offer["space"].clone()).ok()?;
    if space != Space::ReedBank {
        return None;
    }
    Some(json!({"type":"a128_riparian_builder","decision_id":id,
        "source_card":"A128","player":0,"actor":actor,"space":space,
        "valid_cells":offer["valid_cells"],"house":offer["house"],
        "cost":offer["cost"]}))
}
fn a128_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    a128_offer(pending, id).ok_or("現在の岸辺の建築士の選択ではありません。")?;
    let object = input
        .as_object()
        .ok_or("建設するマスを選ぶか辞退してください。")?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "decision_id" | "cell"))
    {
        return Err("建設するマスを選ぶか辞退してください。".into());
    }
    let cell = object
        .get("cell")
        .ok_or("建設するマスを選ぶか辞退してください。")?;
    if cell.is_null() {
        return Ok(PendingResolution::Custom {
            payload: json!({"cell": null}),
        });
    }
    let chosen = cell
        .as_u64()
        .ok_or("建設するマスを選ぶか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"cell": chosen}),
    })
}
fn a128_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.a128_riparian_builder_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn a132_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let (_, offer) = pending.a132_publican_offer()?;
    let actor = offer["actor"].as_u64()?;
    Some(json!({"type":"a132_publican","decision_id":id,
        "actor":actor,"grain":1,"bonus_points":1}))
}
fn a132_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    a132_offer(pending, id).ok_or("現在の居酒屋の店主の選択ではありません。")?;
    if !input.as_object().is_some_and(|value| value.len() == 2) {
        return Err("受諾または辞退を選んでください。".into());
    }
    let accept = input["accept"]
        .as_bool()
        .ok_or("受諾または辞退を選んでください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({"accept":accept}),
    })
}
fn a132_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.a132_publican_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// A150 舞台の裏方 (Stagehand): the owner's branch choice for another
/// player's Traveling Players use. Only branches the owner can currently
/// perform are listed; the human answers with one branch name or
/// `"decline"`, and the engine re-validates the choice (and spawns that
/// ordinary action's own decision) on resolution.
fn a150_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let offer = pending.a150_stagehand_offer()?;
    Some(json!({"type":"a150_stagehand","decision_id":id,
        "player":0,"source_card":"A150",
        "actor":offer["actor"],"space":offer["space"],"options":offer["options"]}))
}

fn a150_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    a150_offer(pending, id).ok_or("現在の舞台の裏方（A150）の選択ではありません。")?;
    if !input.as_object().is_some_and(|value| value.len() == 2) {
        return Err("柵建設・厩建設・部屋建設のいずれか1つか、辞退を選んでください。".into());
    }
    let choice = input["choice"]
        .as_str()
        .ok_or("柵建設・厩建設・部屋建設のいずれか1つか、辞退を選んでください。")?;
    if !matches!(
        choice,
        "fencing" | "build_stables" | "build_rooms" | "decline"
    ) {
        return Err("柵建設・厩建設・部屋建設のいずれか1つか、辞退を選んでください。".into());
    }
    Ok(PendingResolution::Custom {
        payload: json!({"choice":choice}),
    })
}

fn a150_cpu_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && pending.a150_stagehand_offer().is_some() {
        pending.headless_default_resolution()
    } else {
        None
    }
}

/// A150's granted fencing branch: the dedicated Build Fences decision
/// spawned by the owner's accepted `fencing` choice.
fn a150_fences_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && pending.is_a150_stagehand_child()
        && matches!(&pending.kind, PendingKind::GrantedAction {
            source_card,
            action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
            trigger_space: Space::TravelingPlayers,
            optional: true,
        } if source_card == "A150")
}

fn a150_fences_view(game: &Game, id: u64, cancellable: bool) -> Value {
    json!({"type":"a150_fences", "player":0, "source_card":"A150", "decision_id":id,
        "cancellable":cancellable,"hints":Game::fence_hints_for_payer(&game.public.players[0])})
}

fn a150_fences_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id)
        || !input.as_object().is_some_and(|fields| fields.len() == 2)
    {
        return Err("現在の舞台の裏方（A150）の柵建設の選択ではありません".into());
    }
    let value = input
        .get("detail")
        .ok_or("牧場を選ぶか、辞退してください")?;
    let detail = if value.is_null() {
        None
    } else {
        let detail = serde_json::from_value::<Detail>(value.clone())
            .map_err(|_| "柵を建てる牧場の持ち方が不正です")?;
        if !crate::cards::per_card_generated::c016::is_fencing_detail(&detail) {
            return Err("通常の柵を建てる牧場を指定してください".into());
        }
        Some(detail)
    };
    Ok(PendingResolution::GrantedAction { detail })
}

/// A150's granted room branch inside a post-work sequence: the dedicated
/// BuildRooms decision spawned by the owner's accepted `build_rooms`
/// choice, quoted at the ordinary room price.
fn a150_rooms_offer(game: &Game, pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_a150_stagehand_child() {
        return None;
    }
    let PendingKind::BuildRooms {
        source_card,
        valid_sites,
        default_sites,
        reed_discount_per_room,
        trigger_space,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A150" {
        return None;
    }
    Some(json!({
        "type": "a150_build_rooms",
        "player": 0,
        "decision_id": id,
        "source_card": source_card,
        "valid_sites": valid_sites,
        "default_sites": default_sites,
        "reed_discount_per_room": reed_discount_per_room,
        "trigger_space": trigger_space,
        "payment": crate::engine::room_quote(
            &game.public.players[0],
            *reed_discount_per_room,
            &game.card_set,
        ),
    }))
}

fn a150_rooms_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let PendingKind::BuildRooms { valid_sites, .. } = &pending.kind else {
        return Err("現在の舞台の裏方（A150）の部屋建設の選択ではありません。".into());
    };
    let sites: Vec<usize> = serde_json::from_value(
        input
            .get("sites")
            .cloned()
            .ok_or("部屋を建てるマスを選ぶか、辞退してください。")?,
    )
    .map_err(|_| "部屋を建てるマスの一覧が正しくありません。".to_string())?;
    if sites.iter().any(|site| !valid_sites.contains(site)) {
        return Err("提示された建設場所を選んでください。".into());
    }
    let wood_sites: Vec<usize> = match input.get("wood_sites") {
        None => Vec::new(),
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| "木材で支払うマスの一覧が正しくありません。".to_string())?,
    };
    if wood_sites
        .iter()
        .any(|site| !sites.contains(site) || !valid_sites.contains(site))
    {
        return Err("提示された建設場所を選んでください。".into());
    }
    if wood_sites.is_empty() {
        Ok(PendingResolution::BuildRooms { sites })
    } else {
        Ok(PendingResolution::BuildRoomsWithWood { sites, wood_sites })
    }
}

fn c142_bundle_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom { source_card, .. } = &pending.kind else {
        return None;
    };
    if source_card != "C142"
        || pending.context.get("type").and_then(Value::as_str)
            != Some("after_worker_optional_bundle_gain")
    {
        return None;
    }
    Some(json!({
        "type": "b166_c142_choice",
        "decision_id": id,
        "source_card": "C142",
        "player": 0,
        "owner_goods": pending.context.get("owner_goods"),
        "others_good": pending.context.get("others_good"),
        "others_amount": pending.context.get("others_amount"),
    }))
}

/// C022 籠椅子 (Basket Chair): the one Web view for the owner's optional
/// move of the first person placed this work phase. Shared by the
/// post-work-sequence route (`post_work_sequence_offer`) and the
/// live-game-pending route (`view`), so both routes always present the same
/// answer shape (the same id/type the answer paths validate).
fn c022_first_person_offer(pending: &crate::pending::PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_c022_offer() {
        return None;
    }
    let from_space = match &pending.kind {
        PendingKind::Custom { payload, .. } => payload.get("from_space").cloned(),
        _ => None,
    };
    Some(json!({
        "type": "c022_first_person",
        "decision_id": id,
        "source_card": "C022",
        "player": 0,
        "from_space": from_space,
    }))
}

fn post_work_sequence_offer(game: &Game, id: u64) -> Option<Value> {
    let decision = game.pending().filter(|decision| decision.player == 0)?;
    if let Some(view) = livestock_double_view(decision, id) {
        return Some(view);
    }
    if let Some(entry) = a096_entry(decision) {
        return Some(a096_view(game, entry, id));
    }
    if let Some(offer) = b131_minor_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a092_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = b085_center_stable_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e005_night_loot_view(decision, id) {
        return Some(offer);
    }
    match &decision.kind {
        PendingKind::SowOneField { options, .. } => {
            return Some(json!({
                "type": "sow_one_field",
                "player": 0,
                "decision_id": id,
                "options": options,
            }));
        }
        PendingKind::A111RoomBuildRoundFood {
            source_card,
            trigger_round,
            good,
            amount,
            rounds,
        } => {
            return Some(json!({
                "type": "a111_round_food",
                "player": 0,
                "decision_id": id,
                "source_card": source_card,
                "trigger_round": trigger_round,
                "good": good,
                "amount": amount,
                "rounds": rounds,
            }));
        }
        PendingKind::BakeBread { source_card, .. } if source_card == "B108" => {
            return Some(b108_bake_view(game, decision, id));
        }
        PendingKind::BakeBread { source_card, .. } if source_card == "C107" => {
            return Some(json!({
                "type": "c107_bake_bread",
                "player": 0,
                "decision_id": id,
                "source_card": source_card,
            }));
        }
        _ => {}
    }
    if let Some(offer) = a159_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a150_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = c167_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = d149_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a128_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a156_buyer_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a132_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a154_paymaster_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a158_culinary_artist_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = build_stable_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = before_worker_gain_or_exchange_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = registered_bake_sequence_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = c072_improvement_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = c057_crudite_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = b152_junior_artist_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = b150_move_offer_view(decision, id) {
        return Some(offer);
    }
    if decision.context.get("c025_before_bake").is_some() {
        if let Some(mut offer) = decisions::c060_before_bake_offer(decision) {
            offer["decision_id"] = json!(id);
            return Some(offer);
        }
    }
    if let PendingKind::ChooseTriggerOrder {
        site: crate::registry::EventKind::AfterBakeBread,
        triggers,
        ..
    } = &decision.kind
    {
        return Some(json!({
            "type": "farmland_trigger_order",
            "decision_id": id,
            "cards": triggers.iter().map(|(card, _, _)| card).collect::<Vec<_>>(),
        }));
    }
    if let Some(offer) = e097_web_offer(game, decision, id) {
        return Some(offer);
    }
    if crate::cards::per_card_generated::c080::web_sequence_pending(game, decision) {
        return match &decision.kind {
            PendingKind::SpendResource {
                source_card,
                options,
                ..
            } => Some(json!({
                "type":"c080_purchase","source_card":source_card,"decision_id":id,
                "options":options,
            })),
            PendingKind::PlowFields {
                source_card,
                valid_sites,
                amount,
                cost,
                ..
            } => Some(json!({
                "type":"farmland_plow","source_card":source_card,"decision_id":id,
                "valid_sites":valid_sites,"amount":amount,"cost":cost,
            })),
            _ => None,
        };
    }
    if let PendingKind::PlowFields {
        source_card,
        valid_sites,
        amount,
        cost,
        ..
    } = &decision.kind
    {
        if matches!(
            source_card.as_str(),
            "A091" | "B091" | "D001" | "D090" | "E019" | "E128" | "E004"
        ) {
            return Some(json!({
                "type": "farmland_plow",
                "player": 0,
                "decision_id": id,
                "source_card": source_card,
                "valid_sites": valid_sites,
                "amount": amount,
                "cost": cost,
            }));
        }
    }
    if let Some(offer) = c152_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e146_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = after_worker_occupation_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a131_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = renovate_offer_view(game, decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e148_place_triggered_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = c138_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = b087_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = c146_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = c153_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = d161_offer(decision, id) {
        return Some(offer);
    }
    if let PendingKind::ChooseGain {
        source_card,
        options,
    } = &decision.kind
    {
        if matches!(
            source_card.as_str(),
            "A086" | "E022" | "E122" | "E163" | "B156"
        ) && !crate::baking_capability::oven_cottar_pending(decision)
            && !(source_card == "E122"
                && crate::on_play_real_actions::shelter_preceding_cottar(game, decision))
        {
            return Some(json!({
                "type": "choose_gain",
                "player": 0,
                "source_card": source_card,
                "decision_id": id,
                "options": options,
            }));
        }
    }
    if let PendingKind::SpendResource {
        source_card,
        options,
        optional,
    } = &decision.kind
    {
        if matches!(source_card.as_str(), "E054" | "D039" | "D073" | "D137") {
            return Some(json!({
                "type": "spend_resource",
                "player": 0,
                "source_card": source_card,
                "decision_id": id,
                "options": options,
                "optional": optional,
            }));
        }
    }
    if let Some(offer) = e082_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e167_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e148_reserve_stables_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e106_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = b167_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = d093_offer(decision, id) {
        return Some(offer);
    }
    if let Some(value) = b003_moonshine_view(decision, id) {
        return Some(value);
    }
    if let Some(value) = b009_choice_view(decision, id) {
        return Some(value);
    }
    if let Some(value) = b027_workshop_view(decision, id) {
        return Some(value);
    }
    if let Some(value) = d027_swap_view(decision, id) {
        return Some(value);
    }
    if let Some(offer) = c042_extra_accumulation_offer(game, id) {
        return Some(offer);
    }
    if let Some(offer) = d151_extra_placement_offer(game, id) {
        return Some(offer);
    }
    if let Some(offer) = d125_purchase_offer(
        decision,
        id,
        Some(game.public.players[0].supply.get(Good::Food)),
    ) {
        return Some(offer);
    }
    if let Some(offer) = after_worker_optional_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e053_boar_spear_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = e103_wolf_take_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a137_take_other_accumulation_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = a147_animal_purchase_offer(game, id) {
        return Some(offer);
    }
    if let Some(offer) = a027_oven_offer(decision, id) {
        return Some(offer);
    }
    if let Some(offer) = d092_growth_offer(decision, id) {
        return Some(offer);
    }
    // C022 籠椅子: the optional first-person move must stay answerable on the
    // post-work-sequence route too (the last placement of a harvest round),
    // not only on the live-game-pending route.
    if let Some(offer) = c022_first_person_offer(decision, id) {
        return Some(offer);
    }
    if decision.is_c003_offer() {
        return Some(json!({
            "type": "c003_extra_placement",
            "decision_id": id,
            "source_card": "C003",
            "player": 0,
        }));
    }
    if let Some(value) = d096_improvement_offer(decision, id) {
        return Some(value);
    }
    if let Some(offer) = place_on_other_and_extra_worker_offer(game, id) {
        return Some(offer);
    }
    if decision.player == 0 && decision.is_c015_market_placement() {
        return Some(c015_market_view(game, decision, id, true));
    }
    if c015_fences(decision, 0) {
        return Some(c015_view(game, id, true));
    }
    if c016_fences(decision, 0) {
        return Some(c016_view(game, id, true));
    }
    if a150_fences_pending(decision, 0) {
        return Some(a150_fences_view(game, id, false));
    }
    if let Some(offer) = a150_rooms_offer(game, decision, id) {
        return Some(offer);
    }
    if e130_discounted_pending(decision, 0) {
        return e130_discounted_view(game, decision, id, true);
    }
    if nail_basket_fences(decision, 0) {
        return Some(nail_basket_view(game, id, true));
    }
    if b015_pasture_pending(decision, 0) {
        return b015_pasture_view(game, decision, id, true);
    }
    if before_bake_bread_exchange_pending(decision, 0) {
        return before_bake_bread_exchange_view(decision, id, true);
    }
    if c112_exchange_pending(decision, 0) {
        return c112_exchange_view(decision, id, true);
    }
    if after_bake_bread_exchange_pending(decision, 0) {
        return after_bake_bread_exchange_view(decision, id, true);
    }
    if let Some(offer) = a048_view(decision, id, true) {
        return Some(offer);
    }
    if b026_fences(decision, 0) {
        return Some(b026_view(game, id));
    }
    if a167_d074_order(decision) {
        let PendingKind::ChooseTriggerOrder { triggers, .. } = &decision.kind else {
            return None;
        };
        return Some(json!({
            "type":"a167_trigger_order","decision_id":id,
            "cards":triggers.iter().map(|(card, _, _)| card).collect::<Vec<_>>()
        }));
    }
    if decision.is_c147_d164_cattle_order() {
        let PendingKind::ChooseTriggerOrder { triggers, .. } = &decision.kind else {
            return None;
        };
        return Some(json!({
            "type":"c147_trigger_order","decision_id":id,
            "cards":triggers.iter().map(|(card, _, _)| card).collect::<Vec<_>>()
        }));
    }
    if let Some(plans) = c147_animal_options(game, decision) {
        let PendingKind::ChooseAnimalPlacement {
            source_card,
            animal,
            amount,
        } = &decision.kind
        else {
            return None;
        };
        return Some(json!({"type":"c147_animal_placement","decision_id":id,
            "source_card":source_card,"animal":animal,"amount":amount,"options":plans}));
    }
    if let Some(offer) = shelter_offer(game, decision, id) {
        return Some(offer);
    }
    if let Some(mut choice) = crate::paper_knife::web_sequence_offer(game, decision) {
        choice["decision_id"] = json!(id);
        return Some(choice);
    }
    if is_renovation_work_choice(decision) {
        return match &decision.kind {
            PendingKind::ChooseTriggerOrder { triggers, .. } => Some(
                json!({"type":"e013_trigger_order","decision_id":id,"cards":triggers.iter().map(|(card, _, _)| card).collect::<Vec<_>>()}),
            ),
            PendingKind::AfterRenovationBuildStable {
                source_card, cells, ..
            } => Some(
                json!({"type":"e013_renovation_stable","decision_id":id,"source_card":source_card,"cells":cells}),
            ),
            _ => renovation_exchange_offer(decision, id),
        };
    }
    if let PendingKind::PlowFields {
        source_card,
        valid_sites,
        amount,
        cost,
        ..
    } = &decision.kind
    {
        if matches!(
            source_card.as_str(),
            "A091" | "B091" | "D001" | "D090" | "E019" | "E128" | "E004"
        ) {
            return Some(json!({
                "type": "farmland_plow",
                "decision_id": id,
                "source_card": source_card,
                "valid_sites": valid_sites,
                "amount": amount,
                "cost": cost,
            }));
        }
    }
    if let Some(cards) = farmland_plow_order(decision) {
        return Some(json!({"type":"farmland_trigger_order","decision_id":id,"cards":cards}));
    }
    if matches!(&decision.continuation, crate::pending::Continuation::PostWork { completion, .. }
        if matches!(completion.action.space, Space::Farmland | Space::Cultivation))
    {
        match &decision.kind {
            PendingKind::PlowFields {
                source_card,
                valid_sites,
                amount,
                cost,
                trigger_space: Space::Farmland | Space::Cultivation,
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
        PendingKind::Custom { .. } if c142_bundle_offer(decision, id).is_some() => {
            c142_bundle_offer(decision, id)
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
                .is_some_and(|p| livestock_double_options(p).is_some())
            {
                return Err("家畜を1種類選んでください。".into());
            }
            if game.pending().is_some_and(|p| {
                p.a159_joiner_offer().is_some()
                    || p.a150_stagehand_offer().is_some()
                    || p.is_a150_stagehand_child()
                    || p.c153_pattern_maker_offer().is_some()
                    || p.d161_cabbage_buyer_offer().is_some()
                    || p.a132_publican_offer().is_some()
                    || p.a156_buyer_offer().is_some()
                    || p.a154_paymaster_offer().is_some()
                    || is_a158_web_offer(p)
                    || p.c167_cattle_buyer_offer().is_some()
                    || p.d149_casual_worker_offer().is_some()
                    || p.a128_riparian_builder_offer().is_some()
                    || matches!(&p.kind, PendingKind::ClaimPlacedResourcePair { .. })
            }) {
                return Err("相手の手を取り消せません。辞退を選んでください。".into());
            }
            if game.pending().is_some_and(|p| {
                matches!(&p.kind, PendingKind::C152PuppeteerInterrupt { .. })
                    || matches!(
                        &p.kind,
                        PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
                    )
            }) {
                return Err("相手の手を取り消せません。辞退を選んでください。".into());
            }
            if game.pending().is_some_and(|p| {
                matches!(
                    &p.kind,
                    PendingKind::AfterCraftImprovementPlayOccupation { .. }
                )
            }) {
                return Err("相手の手を取り消せません。辞退を選んでください。".into());
            }
            if game.pending().is_some_and(|p| {
                matches!(&p.kind, PendingKind::PlaceTriggeredReservedStable { .. })
            }) {
                return Err("無料の厩建設は辞退できません。建設先を選んでください。".into());
            }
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
            Some("e005_night_loot") => e005_night_loot_resolution(input, &offer)?,
            Some("e138_animal_double") => livestock_double_answer(
                input,
                game.pending().ok_or("家畜の専門家の選択がありません。")?,
                *id,
            )?,
            Some("a159_joiner_of_the_sea") => a159_answer(
                input,
                game.pending().ok_or("海の指物師の選択がありません。")?,
                *id,
            )?,
            Some("a150_stagehand") => a150_answer(
                input,
                game.pending().ok_or("舞台の裏方の選択がありません。")?,
                *id,
            )?,
            Some("a150_fences") => a150_fences_answer(input, *id)?,
            Some("a150_build_rooms") => {
                let pending = game
                    .pending()
                    .ok_or("舞台の裏方の部屋建設選択がありません。")?;
                a150_rooms_answer(input, pending, *id)?
            }
            Some("c167_cattle_buyer") => c167_answer(
                game,
                input,
                game.pending().ok_or("家畜買い取り人の選択がありません。")?,
                *id,
            )?,
            Some("a128_riparian_builder") => a128_answer(
                input,
                game.pending().ok_or("岸辺の建築士の選択がありません。")?,
                *id,
            )?,
            Some("d149_casual_worker") => d149_answer(
                game,
                input,
                game.pending().ok_or("臨時労働者の選択がありません。")?,
                *id,
            )?,
            Some("a156_buyer") => a156_answer(
                input,
                game.pending().ok_or("買い付け人の選択がありません。")?,
                *id,
            )?,
            Some("c153_pattern_maker_exchange") => c153_answer(
                input,
                game.pending().ok_or("C153の選択がありません。")?,
                *id,
            )?,
            Some("d161_cabbage_buyer") => d161_answer(
                input,
                game.pending().ok_or("キャベツ買いの選択がありません。")?,
                *id,
            )?,
            Some("a132_publican") => a132_answer(
                input,
                game.pending().ok_or("居酒屋の店主の選択がありません。")?,
                *id,
            )?,
            Some("a154_paymaster") => a154_answer(
                input,
                game.pending().ok_or("主計官の選択がありません。")?,
                *id,
            )?,
            Some("a158_culinary_artist") => a158_answer(
                input,
                game.pending().ok_or("台所の芸術家の選択がありません。")?,
                *id,
            )?,
            Some("build_stable" | "build_stable_before_space") => {
                let pending = game.pending().ok_or("厩建設の選択がありません。")?;
                build_stable_answer(input, pending)?
            }
            Some("c042_extra_accumulation") => {
                let pending = game.pending().ok_or("C042 の追加配置がありません。")?;
                let offer = c042_extra_accumulation_offer(game, pending.id)
                    .ok_or("C042 の追加配置を確認できません。")?;
                if input.get("confirmed").and_then(Value::as_bool) == Some(false) {
                    PendingResolution::Custom {
                        payload: json!({"confirmed": false}),
                    }
                } else {
                    let space = input
                        .get("space")
                        .cloned()
                        .ok_or("追加で人物を置く累積スペースを選んでください。")?;
                    if !offer["spaces"]
                        .as_array()
                        .is_some_and(|spaces| spaces.iter().any(|candidate| candidate == &space))
                    {
                        return Err("選択できない累積スペースです。".into());
                    }
                    PendingResolution::Custom {
                        payload: json!({"confirmed": true, "space": space}),
                    }
                }
            }
            Some("d151_extra_placement") => {
                if input.get("confirmed").and_then(Value::as_bool) == Some(false) {
                    PendingResolution::Custom {
                        payload: json!({"confirmed": false}),
                    }
                } else {
                    let pending = game.pending().ok_or("D151 の追加配置がありません。")?;
                    let offer = d151_extra_placement_offer(game, pending.id)
                        .ok_or("D151 の追加配置を確認できません。")?;
                    let space = input
                        .get("space")
                        .cloned()
                        .ok_or("もう1人を置くアクションスペースを選んでください。")?;
                    if !offer["spaces"]
                        .as_array()
                        .is_some_and(|spaces| spaces.iter().any(|candidate| candidate == &space))
                    {
                        return Err("選択できないアクションスペースです。".into());
                    }
                    PendingResolution::Custom {
                        payload: json!({"confirmed": true, "space": space}),
                    }
                }
            }
            Some("place_on_other_and_extra_worker") => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("追加効果を受けるか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
                }
            }
            Some("after_worker_optional") => {
                let pending = game.pending().ok_or("任意効果の選択がありません。")?;
                after_worker_optional_answer(input, pending, *id)?
            }
            Some("boar_spear_convert") => {
                let pending = game.pending().ok_or("ボアスピアの選択がありません。")?;
                e053_boar_spear_answer(input, pending, *id)?
            }
            Some("wolf_take_top") => {
                let pending = game.pending().ok_or("狼の選択がありません。")?;
                e103_wolf_take_answer(input, pending, *id)?
            }
            Some(
                "a082_take_building_resource" | "a093_family_growth" | "d125_buy_building_resource",
            ) => {
                let pending = game.pending().ok_or("任意効果の選択がありません。")?;
                after_worker_optional_answer(input, pending, *id)?
            }
            Some("a092_adopt_newborn") => {
                let pending = game.pending().ok_or("養父母の選択がありません。")?;
                a092_answer(input, pending, *id)?
            }
            Some("b131_minor_improvement") => b131_minor_answer(game, input, *id)?,
            Some("a096_minor") => {
                let pending = game.pending().ok_or("受注生産職人の選択がありません。")?;
                let entry = a096_entry(pending).ok_or("受注生産職人の選択がありません。")?;
                let value = input
                    .get("a096_minor")
                    .ok_or("小進歩を出すか見送ってください。")?;
                let detail = if value.is_null() {
                    None
                } else {
                    let index = value
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or("小進歩を指定してください。")?;
                    let (_, detail) = a096_options(game, entry)
                        .into_iter()
                        .nth(index)
                        .ok_or("この小進歩は出せません。")?;
                    Some(detail)
                };
                PendingResolution::RoundSpace { entry, detail }
            }
            Some("a137_take_other_accumulation") => {
                let pending = game.pending().ok_or("任意効果の選択がありません。")?;
                a137_take_other_accumulation_answer(input, pending, *id)?
            }
            Some("a147_animal_purchase") => {
                let pending = game.pending().ok_or("家畜購入の選択がありません。")?;
                a147_animal_purchase_answer(game, input, pending, *id)?
            }
            Some("a027_oven_build") => {
                let pending = game.pending().ok_or("窯置き場の選択がありません。")?;
                a027_oven_answer(input, pending, *id)?
            }
            Some("e097_beneficiary_play") => e097_web_answer(input, &offer)?,
            Some("after_worker_occupation") => after_worker_occupation_answer(
                game,
                input,
                game.pending().ok_or("追加職業の選択がありません。")?,
                *id,
            )?,
            Some("b003_moonshine") => b003_moonshine_answer(input, *id)?,
            Some("b009_choice") => b009_choice_answer(input, *id)?,
            Some("b027_workshop") => b027_workshop_answer(input, *id)?,
            Some("d027_retraining_swap") => {
                let pending = game.pending().ok_or("再教育の交換がありません。")?;
                d027_swap_answer(input, pending, *id)?
            }
            Some("c015_fences") => c015_answer(input, *id)?,
            Some("c015_market_placement") => c015_market_answer(input, *id)?,
            Some("c016_fences") => c016_answer(input, *id)?,
            Some("e130_discounted_improvement") => {
                let pending = game.pending().ok_or("現在の進歩選択ではありません。")?;
                e130_discounted_answer(input, pending, *id)?
            }
            Some("e015_fences") => nail_basket_answer(input, *id)?,
            Some("b015_pasture") => b015_pasture_answer(input, *id)?,
            Some("after_bake_bread_optional_exchange") => {
                after_bake_bread_exchange_answer(input, *id)?
            }
            Some("c060_before_bake_build") => {
                let pending = game
                    .pending()
                    .ok_or("現在の陶工の小窯の選択ではありません。")?;
                let mut answer_input = input.clone();
                answer_input["decision_id"] = json!(pending.id);
                decisions::c060_answer(&answer_input, Some(pending))?
                    .ok_or("陶工の小窯の選択を指定してください。")?
            }
            Some("a048_wood_exchange") => a048_answer(
                input,
                game.pending().ok_or("削り馬の選択がありません。")?,
                *id,
            )?,
            Some("before_bake_bread_optional_exchange") => before_bake_bread_exchange_answer(
                input,
                game.pending().ok_or("パン焼き前の交換がありません。")?,
                *id,
            )?,
            Some("c112_exchange") => c112_exchange_answer(
                input,
                game.pending().ok_or("脱穀者の交換がありません。")?,
                *id,
            )?,
            Some("major_or_minor_improvement") => {
                let pending = game.pending().ok_or("進歩の選択がありません。")?;
                major_or_minor_improvement_answer(input, pending)?
            }
            Some("b026_fences") => b026_answer(input, *id)?,
            Some("c147_animal_placement") => {
                if !input.as_object().is_some_and(|input| input.len() == 2) {
                    return Err("現在の家畜追加選択ではありません。".into());
                }
                let pending = game.pending().ok_or("家畜追加の選択がありません。")?;
                let plans =
                    c147_animal_options(game, pending).ok_or("家畜追加の選択がありません。")?;
                let plan = input["c147_animal_option"]
                    .as_u64()
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| plans.get(index))
                    .cloned()
                    .ok_or("家畜の置き先を指定してください。")?;
                PendingResolution::ChooseAnimalPlacement { plan }
            }
            Some("a131_free_occupation") => a131_answer(
                game,
                input,
                game.pending().ok_or("工芸指南の選択がありません。")?,
                *id,
            )?,
            Some("c152_puppeteer_interrupt") => c152_answer(
                game,
                input,
                game.pending().ok_or("人形使いの選択がありません。")?,
                *id,
            )?,
            Some("e146_printed_cost_gain") => e146_answer(
                input,
                game.pending().ok_or("転売人の選択がありません。")?,
                *id,
            )?,
            Some("renovate_offer") => {
                let pending = game.pending().ok_or("現在の改築の選択ではありません。")?;
                renovate_answer(game, input, pending)?
            }
            Some("e148_place_triggered_reserved_stable") => {
                let pending = game.pending().ok_or("怠け者の厩建設選択がありません。")?;
                let PendingKind::PlaceTriggeredReservedStable { valid_sites, .. } = &pending.kind
                else {
                    return Err("怠け者の厩建設選択がありません。".into());
                };
                e148_place_triggered_answer(input, *id, valid_sites)?
            }
            Some("c138_day_laborer_choice") => c138_answer(
                input,
                game.pending().ok_or("日雇いの選択がありません。")?,
                *id,
            )?,
            Some("b087_build_or_renovate") => {
                b087_answer(input, game.pending().ok_or("B087 choice is missing.")?, *id)?
            }
            Some("c146_place_pairs" | "c146_claim_pair") => {
                c146_answer(input, game.pending().ok_or("missing C146 decision")?, *id)?
            }
            Some("choose_gain") => {
                let pending = game.pending().ok_or("追加選択がありません。")?;
                let PendingKind::ChooseGain { options, .. } = &pending.kind else {
                    return Err("追加選択が不正です。".into());
                };
                if !input.as_object().is_some_and(|object| object.len() == 2) {
                    return Err("得る品物を選んでください。".into());
                }
                let index = input["gain_index"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("得る品物を選んでください。")?;
                let chosen = options
                    .get(index)
                    .cloned()
                    .ok_or("提示された品物を選んでください。")?;
                PendingResolution::ChooseGain { chosen }
            }
            Some("spend_resource") => {
                let pending = game.pending().ok_or("資源交換の選択がありません。")?;
                let PendingKind::SpendResource {
                    options, optional, ..
                } = &pending.kind
                else {
                    return Err("資源交換の選択が不正です。".into());
                };
                if !input
                    .as_object()
                    .is_some_and(|object| object.len() == 2 && object.contains_key("option_index"))
                {
                    return Err("提示された資源交換を選ぶか、辞退してください。".into());
                }
                let option_index: Option<usize> = match input.get("option_index") {
                    Some(Value::Null) => None,
                    Some(value) => Some(
                        value
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                            .ok_or("invalid spend_resource option_index")?,
                    ),
                    None => return Err("提示された資源交換を選ぶか、辞退してください。".into()),
                };
                if option_index.is_some_and(|index| index >= options.len()) {
                    return Err("提示された資源交換を選んでください。".into());
                }
                if option_index.is_none() && !*optional {
                    return Err("この資源交換は辞退できません。".into());
                }
                PendingResolution::SpendResource { option_index }
            }
            Some("e082_exchange") => {
                let pending = game.pending().ok_or("不当利得の選択がありません。")?;
                e082_choice(input, pending)?
            }
            Some("e148_reserve_stables") => e148_reserve_stables_answer(
                input,
                game.pending().ok_or("厩の予約選択がありません。")?,
                *id,
            )?,
            Some("b167_stable_master") => b167_answer(input, *id)?,
            Some("e106_emergency_seller") => e106_answer(
                input,
                game.pending().ok_or("急ぎの売り手の選択がありません。")?,
                *id,
            )?,
            Some("e167_dairy_crier") => e167_answer(
                input,
                game.pending().ok_or("酪農家の選択がありません。")?,
                *id,
            )?,
            Some("d093_return_placed_person_home") => d093_answer(
                input,
                game.pending().ok_or("人物帰宅の選択がありません。")?,
                *id,
            )?,
            Some("a003_granted_purchase" | "a003_grant_order") => {
                paper_knife_grant_answer(input, &offer)?
            }
            Some("a003_select" | "a003_drawn") => PendingResolution::Custom {
                payload: input
                    .get("paper_knife")
                    .cloned()
                    .ok_or("ペーパーナイフの選択がありません。")?,
            },
            Some("sow_one_field") => {
                let PendingKind::SowOneField { options, .. } = &game
                    .pending()
                    .ok_or("A115 の種まき選択がありません。")?
                    .kind
                else {
                    return Err("A115 の種まき選択がありません。".into());
                };
                let option = input
                    .get("sow_one_field_option")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or("種まきする畑と作物を選んでください。")?;
                if option >= options.len() {
                    return Err("提示された畑と作物を選んでください。".into());
                }
                PendingResolution::SowOneField { option }
            }
            Some("a111_round_food") => {
                let accept = input
                    .get("a111_place_food")
                    .and_then(Value::as_bool)
                    .ok_or("食料を置くか辞退するかを選んでください。")?;
                PendingResolution::A111RoomBuildRoundFood { accept }
            }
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
            Some("b152_junior_artist") => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("B152 の移動を行うか辞退してください。")?;
                if !confirmed {
                    PendingResolution::Custom {
                        payload: json!({"confirmed": false}),
                    }
                } else {
                    let pending = game.pending().ok_or("B152 の選択がありません。")?;
                    let offer = b152_junior_artist_offer(pending, pending.id)
                        .ok_or("B152 の選択を確認できません。")?;
                    let target = input
                        .get("target_space")
                        .cloned()
                        .or_else(|| {
                            offer["targets"]
                                .as_array()
                                .and_then(|targets| targets.first().cloned())
                        })
                        .ok_or("移動先のスペースを選んでください。")?;
                    let mut payload = json!({"confirmed": true, "target_space": target});
                    if let Some(detail) = input.get("detail").filter(|value| !value.is_null()) {
                        payload["detail"] = detail.clone();
                    }
                    PendingResolution::Custom { payload }
                }
            }
            Some("b150_move_to_other") => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("B150 の移動を行うか辞退してください。")?;
                let mut payload = json!({"confirmed": confirmed});
                if confirmed {
                    if let Some(detail) = input.get("detail").filter(|value| !value.is_null()) {
                        payload["detail"] = detail.clone();
                    }
                }
                PendingResolution::Custom { payload }
            }
            Some("b130_fences") => {
                if !input.as_object().is_some_and(|obj| obj.len() == 2) {
                    return Err("invalid B130 fence answer".into());
                }
                let detail: Option<Detail> =
                    serde_json::from_value(input.get("detail").cloned().ok_or("fence or decline")?)
                        .map_err(|_| "invalid B130 fence detail")?;
                if detail.as_ref().is_some_and(|detail| {
                    !matches!(detail, Detail::Fence { .. } | Detail::FenceDetailed { .. })
                }) {
                    return Err("B130 requires ordinary fencing detail".into());
                }
                PendingResolution::Custom {
                    payload: match detail {
                        Some(detail) => json!({"confirmed":true,"detail":detail}),
                        None => json!({"confirmed":false}),
                    },
                }
            }
            Some("site_manager_purchase") => {
                let PendingKind::SiteManagerPurchase { options } =
                    &game.pending().ok_or("missing Site Manager choice")?.kind
                else {
                    return Err("missing Site Manager purchase".into());
                };
                ConstructionOffer::SiteManager(options.clone()).resolve(input, *id)?
            }
            Some("registered_bake_grant") => {
                if !input.as_object().is_some_and(|obj| obj.len() == 2) {
                    return Err("invalid baking grant answer".into());
                }
                let value = input.get("baking_sources").ok_or("bake or decline")?;
                let detail = if value.is_null() {
                    if offer["optional"] == false {
                        return Err(
                            "先に焼成前の効果を選んだため、パンを焼く必要があります。".into()
                        );
                    }
                    None
                } else {
                    if offer["can_accept"] != true {
                        return Err("unsupported baking combination".into());
                    }
                    let baking = serde_json::from_value::<
                        Vec<crate::baking_capability::BakingSourceAllocation>,
                    >(value.clone())
                    .map_err(|_| "invalid baking allocation")?;
                    if baking.is_empty() {
                        return Err("choose grain to bake or decline".into());
                    }
                    Some(Detail::BakeWithSources { baking })
                };
                if offer["sibling"] == true {
                    PendingResolution::Custom {
                        payload: match detail {
                            Some(detail) => json!({"confirmed":true,"detail":detail}),
                            None => json!({"confirmed":false}),
                        },
                    }
                } else {
                    PendingResolution::GrantedAction { detail }
                }
            }
            Some("a003_gain" | "oven_cottar") => {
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
            Some("a037_renovation_exchange") => PendingResolution::RenovationExchange {
                confirmed: input["confirmed"]
                    .as_bool()
                    .ok_or("confirmed is required")?,
            },
            Some("e013_renovation_stable") => PendingResolution::AfterRenovationBuildStable {
                cell: serde_json::from_value(
                    input
                        .get("stable_cell")
                        .cloned()
                        .ok_or("stable_cell is required")?,
                )
                .map_err(|_| "invalid stable_cell")?,
            },
            Some(
                "b166_trigger_order"
                | "farmland_trigger_order"
                | "e013_trigger_order"
                | "a167_trigger_order"
                | "c147_trigger_order",
            ) => {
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
            Some("c080_purchase") => {
                if !input.as_object().is_some_and(|object| object.len() == 2) {
                    return Err("invalid C080 purchase answer".into());
                }
                let option_index: Option<usize> = serde_json::from_value(
                    input
                        .get("option_index")
                        .cloned()
                        .ok_or("purchase or decline")?,
                )
                .map_err(|_| "invalid C080 purchase index")?;
                if option_index.is_some_and(|index| {
                    offer["options"]
                        .as_array()
                        .is_none_or(|options| index >= options.len())
                }) {
                    return Err("C080 purchase is not offered".into());
                }
                PendingResolution::SpendResource { option_index }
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
            Some("c107_bake_bread") => {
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
            Some("before_worker_gain_or_exchange") => {
                before_worker_gain_or_exchange_answer(input, *id)?
            }
            Some("c022_first_person") => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("籠椅子の移動を受諾するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
                }
            }
            Some("c003_extra_placement") => {
                let pending = game.pending().ok_or("C003 の追加配置がありません。")?;
                if input.get("decision_id").and_then(Value::as_u64) != Some(pending.id) {
                    return Err(
                        "現在の追加配置選択ではありません。画面を再表示してください。".into(),
                    );
                }
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("馬車旅行の追加配置を受諾するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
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
        let returning_worker = offer["type"] == "d093_return_placed_person_home"
            && matches!(&choice, PendingResolution::Custom { payload } if !payload["space"].is_null());
        let a092_extra_worker = offer["type"] == "a092_adopt_newborn"
            && matches!(
                &choice,
                PendingResolution::Custom { payload }
                    if payload.get("confirmed").and_then(Value::as_bool) == Some(true)
            );
        let mut trial = (**game).clone();
        // Accepting D093 or A092 makes a formerly last placement non-final.
        // Commit the native continuation normally, not the pre-harvest
        // projection. If an earlier staged answer was previewed, replay the
        // prefix on the actual pre-work game before promoting the result.
        if (returning_worker || a092_extra_worker) && !answers.is_empty() {
            trial = self.game.clone();
            trial.apply_with_decisions(action.clone())?;
            for answer in answers {
                trial.resolve_pending_and_resume(answer.clone())?;
            }
            if trial.pending().map(|p| &p.kind) != game.pending().map(|p| &p.kind) {
                return Err("追加効果の選択を再現できません。".into());
            }
        }
        let harvesting =
            self.game.will_harvest_after_work() && !returning_worker && !a092_extra_worker;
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
        if offer["type"] == "e167_dairy_crier" {
            while let Some(answer) = trial.pending().and_then(e167_cpu_default) {
                step = if harvesting {
                    preview_resume_post_work_sequence(&mut trial, action.space, answer.clone())?
                } else {
                    trial.resolve_pending_and_resume(answer.clone())?
                };
                answers.push(answer);
            }
        }
        let mut tail_budget = crate::model::DEFAULT_EVENT_BUDGET;
        while let Some(answer) = trial.pending().and_then(|p| {
            optional_tail_cpu_default(p)
                .or_else(|| b167_cpu_default(p))
                .or_else(|| e106_cpu_default(p))
                .or_else(|| e148_cpu_default(p))
        }) {
            if tail_budget == 0 {
                return Err("optional tail choices did not converge".into());
            }
            tail_budget -= 1;
            step = if harvesting {
                preview_resume_post_work_sequence(&mut trial, action.space, answer.clone())?
            } else {
                trial.resolve_pending_and_resume(answer.clone())?
            };
            answers.push(answer);
        }
        // C146 and C153 are independent owner decisions.  Drain only their
        // CPU-owned forms (and the established renovation prefix choices),
        // stopping as soon as the human's next actual offer is reached.
        while let Some(answer) = trial.pending().and_then(|p| {
            cpu_renovation_prefix_default(&trial, p)
                .or_else(|| p.cpu_renovation_owner_choice_default())
        }) {
            step = if harvesting {
                preview_resume_post_work_sequence(&mut trial, action.space, answer.clone())?
            } else {
                trial.resolve_pending_and_resume(answer.clone())?
            };
            answers.push(answer);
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
                // A renovation chain that ends a non-harvest round resumes into
                // the ReturningHome stage (e.g. A029 Ale Benches). That decision
                // is rendered from the live game pending, so promote the trial
                // to the session game instead of rejecting it as unsupported.
                if !harvesting
                    && trial
                        .pending()
                        .is_some_and(crate::returning_home::is_ale_benches_offer)
                {
                    next.game = trial;
                    next.pending = None;
                    next.advance_cpu()?;
                    *self = next;
                    return Ok(());
                }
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

/// CPU Archway: compare only simple native resource actions against a
/// genuine decline. A disposable canonical resolution validates each move;
/// this never consumes a later human decision or guesses a compound plan.
fn cpu_d051_archway_choice(
    game: &Game,
    pending: &PendingDecision,
) -> Result<PendingResolution, String> {
    if pending.player == 0 || !crate::returning_home::is_archway_offer(pending) {
        return Err("not a CPU Archway offer".into());
    }
    let decline = PendingResolution::Custom {
        payload: json!({"action":"decline","manual_harvest":true}),
    };
    let owner = pending.player;
    let score = |g: &Game| -> u64 {
        [
            Good::Wood,
            Good::Clay,
            Good::Reed,
            Good::Stone,
            Good::Food,
            Good::Grain,
            Good::Vegetable,
        ]
        .into_iter()
        .map(|good| u64::from(g.public.players[owner].supply.get(good)))
        .sum()
    };
    let mut baseline = game.clone();
    baseline.resolve_pending_and_resume(decline.clone())?;
    let mut best = (score(&baseline), decline);
    let Some(spaces) = pending.context["effect"]["op"]["candidate_spaces"].as_array() else {
        return Ok(best.1);
    };
    for raw in spaces {
        let Ok(space) = serde_json::from_value::<Space>(raw.clone()) else {
            continue;
        };
        let details = match space {
            Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::TravelingPlayers
            | Space::GrainSeeds
            | Space::VegetableSeeds => vec![Detail::None],
            Space::ResourceMarket if game.config.players == 3 => vec![
                Detail::MarketChoice(Good::Reed),
                Detail::MarketChoice(Good::Stone),
            ],
            Space::ResourceMarket => vec![Detail::None],
            Space::DayLaborer
                if game.public.players[owner]
                    .played_cards
                    .iter()
                    .any(|id| id == "A114") =>
            {
                vec![
                    Detail::DayLaborerGain(Good::Grain),
                    Detail::DayLaborerGain(Good::Vegetable),
                ]
            }
            Space::DayLaborer => vec![Detail::None],
            _ => continue,
        };
        for detail in details {
            let choice = PendingResolution::Custom {
                payload: json!({"action":"accept","space":space,"detail":detail,"manual_harvest":true}),
            };
            let mut trial = game.clone();
            if trial.resolve_pending_and_resume(choice.clone()).is_ok()
                && trial.public.round == baseline.public.round
                && score(&trial) > best.0
            {
                best = (score(&trial), choice);
            }
        }
    }
    Ok(best.1)
}

/// Quote only Archway choices that can execute on the canonical game clone.
fn d051_archway_web_options(game: &Game, pending: &crate::pending::PendingDecision) -> Vec<Value> {
    if pending.player != 0 || !crate::returning_home::is_archway_offer(pending) {
        return Vec::new();
    }
    let Some(spaces) = pending.context["effect"]["op"]["candidate_spaces"].as_array() else {
        return Vec::new();
    };
    let mut options = Vec::new();
    for raw in spaces {
        let Ok(space) = serde_json::from_value::<Space>(raw.clone()) else {
            continue;
        };
        let details = match space {
            Space::Farmland => {
                crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])
                    .into_iter()
                    .map(|cell| Detail::Plow { cell })
                    .collect()
            }
            Space::Cultivation => {
                // Ordinary plow-only and plow-and-sow on the new physical
                // field. The same canonical probe validates each real plan.
                let owner = &game.public.players[0];
                let mut choices = Vec::new();
                // The printed "and/or" also permits sowing an existing
                // empty field without placing a new field tile.
                for (cell, site) in owner.farm.iter().enumerate() {
                    if matches!(
                        site.tile,
                        crate::model::Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    ) {
                        for (good, crop) in [
                            (Good::Grain, crate::model::Crop::Grain),
                            (Good::Vegetable, crate::model::Crop::Vegetable),
                        ] {
                            if owner.supply.get(good) > 0 {
                                choices.push(Detail::Cultivate {
                                    plow: None,
                                    plantings: vec![Plant {
                                        cell,
                                        crop,
                                        extra: false,
                                    }],
                                });
                            }
                        }
                    }
                }
                for cell in crate::sow_hooks::valid_plow_sites_for_player(owner) {
                    choices.push(Detail::Cultivate {
                        plow: Some(cell),
                        plantings: vec![],
                    });
                    for (good, crop) in [
                        (Good::Grain, crate::model::Crop::Grain),
                        (Good::Vegetable, crate::model::Crop::Vegetable),
                    ] {
                        if owner.supply.get(good) > 0 {
                            choices.push(Detail::Cultivate {
                                plow: Some(cell),
                                plantings: vec![Plant {
                                    cell,
                                    crop,
                                    extra: false,
                                }],
                            });
                        }
                    }
                }
                choices
            }
            Space::Lessons | Space::ExtraLessons => game.cards.hands[0]
                .iter()
                .filter(|id| {
                    game.card_set
                        .definition(id)
                        .is_some_and(|card| card.kind == crate::cards::CardKind::Occupation)
                })
                .map(|id| Detail::PlayOccupation {
                    card_id: id.clone(),
                })
                .collect(),
            Space::FamilyGrowthWithRoom => {
                let mut choices = vec![Detail::None];
                choices.extend(
                    game.cards.hands[0]
                        .iter()
                        .filter(|id| {
                            game.card_set.definition(id).is_some_and(|card| {
                                card.kind == crate::cards::CardKind::MinorImprovement
                            })
                        })
                        .map(|id| Detail::GrowWithMinor {
                            card_id: id.clone(),
                        }),
                );
                choices
            }
            Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth => vec![Detail::None],
            Space::HouseRedevelopment => {
                let mut choices = vec![Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                }];
                for &improvement in &game.public.improvement_market {
                    if matches!(improvement, Improvement::Hearth4 | Improvement::Hearth5) {
                        choices.push(Detail::RenovateDetailed {
                            bonus_improvement: Some(improvement),
                            instant_baking: vec![],
                            purchase_mode: crate::engine::PurchaseMode::Pay,
                            pastures: vec![],
                            occupancy: None,
                        });
                        choices.extend(
                            game.public.players[0]
                                .improvements
                                .iter()
                                .copied()
                                .filter(|owned| {
                                    matches!(
                                        owned,
                                        Improvement::Fireplace2 | Improvement::Fireplace3
                                    )
                                })
                                .map(|owned| Detail::RenovateDetailed {
                                    bonus_improvement: Some(improvement),
                                    instant_baking: vec![],
                                    purchase_mode: crate::engine::PurchaseMode::Exchange(owned),
                                    pastures: vec![],
                                    occupancy: None,
                                }),
                        );
                    } else {
                        choices.push(Detail::Renovate {
                            bonus_improvement: Some(improvement),
                            instant_bake: 0,
                            pastures: vec![],
                        });
                    }
                }
                choices.extend(
                    game.cards.hands[0]
                        .iter()
                        .filter(|id| {
                            game.card_set.definition(id).is_some_and(|card| {
                                card.kind == crate::cards::CardKind::MinorImprovement
                            })
                        })
                        .map(|id| Detail::RenovateAndPlayMinor {
                            card_id: id.clone(),
                            pastures: vec![],
                        }),
                );
                choices
            }
            Space::FarmRedevelopment => vec![Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            }],
            Space::MajorImprovement | Space::MeetingPlace => {
                let mut choices: Vec<_> = game.cards.hands[0]
                    .iter()
                    .filter(|id| {
                        game.card_set.definition(id).is_some_and(|card| {
                            card.kind == crate::cards::CardKind::MinorImprovement
                        })
                    })
                    .map(|id| Detail::PlayMinor {
                        card_id: id.clone(),
                    })
                    .collect();
                if space == Space::MajorImprovement {
                    for &improvement in &game.public.improvement_market {
                        if matches!(improvement, Improvement::Hearth4 | Improvement::Hearth5) {
                            choices.push(Detail::BuyWithMode {
                                improvement,
                                instant_baking: vec![],
                                mode: crate::engine::PurchaseMode::Pay,
                            });
                            choices.extend(
                                game.public.players[0]
                                    .improvements
                                    .iter()
                                    .copied()
                                    .filter(|owned| {
                                        matches!(
                                            owned,
                                            Improvement::Fireplace2 | Improvement::Fireplace3
                                        )
                                    })
                                    .map(|owned| Detail::BuyWithMode {
                                        improvement,
                                        instant_baking: vec![],
                                        mode: crate::engine::PurchaseMode::Exchange(owned),
                                    }),
                            );
                        } else {
                            choices.push(Detail::Buy {
                                improvement,
                                instant_bake: 0,
                            });
                        }
                    }
                } else {
                    choices.push(Detail::None);
                }
                choices
            }
            Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::GrainSeeds
            | Space::VegetableSeeds
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::TravelingPlayers => vec![Detail::None],
            Space::DayLaborer
                if game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "A114") =>
            {
                vec![
                    Detail::DayLaborerGain(Good::Grain),
                    Detail::DayLaborerGain(Good::Vegetable),
                ]
            }
            Space::DayLaborer => vec![Detail::None],
            Space::ResourceMarket if game.config.players == 3 => vec![
                Detail::MarketChoice(Good::Reed),
                Detail::MarketChoice(Good::Stone),
            ],
            Space::ResourceMarket => vec![Detail::None],
            // Unsupported compound actions are not shown as executable options.
            _ => Vec::new(),
        };
        for detail in details {
            let payload =
                json!({"action":"accept","space":space,"detail":detail,"manual_harvest":true});
            let mut probe = game.clone();
            if probe
                .resolve_pending_and_resume(PendingResolution::Custom { payload })
                .is_ok()
            {
                options.push(json!({"space":space,"detail":detail}));
            }
        }
    }
    options
}

/// Quote the ordinary construction editor only when at least one simple
/// actual room/stable plan succeeds. The submitted multi-site plan is
/// independently validated by the real relocation transaction.
fn d051_archway_build_hints(
    game: &Game,
    pending: &crate::pending::PendingDecision,
) -> Option<Value> {
    if pending.player != 0
        || !crate::returning_home::is_archway_offer(pending)
        || !pending.context["effect"]["op"]["candidate_spaces"]
            .as_array()?
            .iter()
            .any(|space| *space == json!(Space::FarmExpansion))
    {
        return None;
    }
    let mut quote = game.search_clone();
    quote.public.active_player = 0;
    let hints = quote.detail_hints(Space::FarmExpansion);
    let details = hints
        .room_cells
        .iter()
        .map(|site| Detail::Build {
            rooms: vec![*site],
            stables: vec![],
        })
        .chain(hints.stable_cells.iter().map(|site| Detail::Build {
            rooms: vec![],
            stables: vec![*site],
        }));
    let payable = details.into_iter().any(|detail| {
        let mut probe = game.clone();
        probe.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"action":"accept","space":Space::FarmExpansion,"detail":detail,"manual_harvest":true}),
        }).is_ok()
    });
    payable.then(|| json!({"room_cells":hints.room_cells,"stable_cells":hints.stable_cells}))
}

/// Ordinary physical-field sowing is only offered when the genuine
/// relocated transaction can complete without unresolved child choices.
fn d051_archway_sow_available(game: &Game, pending: &PendingDecision) -> bool {
    if pending.player != 0
        || !crate::returning_home::is_archway_offer(pending)
        || !pending.context["effect"]["op"]["candidate_spaces"]
            .as_array()
            .is_some_and(|spaces| spaces.contains(&json!(Space::GrainUtilization)))
    {
        return false;
    }
    let owner = &game.public.players[0];
    owner.farm.iter().enumerate().any(|(cell, site)| {
        matches!(site.tile, crate::model::Tile::Field { crop: None, remaining: 0 })
            && [(Good::Grain, crate::model::Crop::Grain), (Good::Vegetable, crate::model::Crop::Vegetable)]
                .into_iter().any(|(good, crop)| {
                    if owner.supply.get(good) == 0 { return false; }
                    let detail = Detail::Sow { plantings: vec![Plant {cell,crop,extra:false}], bake:0 };
                    let mut probe = game.clone();
                    probe.resolve_pending_and_resume(PendingResolution::Custom {
                        payload:json!({"action":"accept","space":Space::GrainUtilization,"detail":detail,"manual_harvest":true}),
                    }).is_ok()
                })
    })
}

/// Ordinary physical baking only. Quote at least one actual owned-oven
/// allocation, then submit the complete explicit allocation for validation.
fn d051_archway_bake_available(game: &Game, pending: &PendingDecision) -> bool {
    if pending.player != 0
        || !crate::returning_home::is_archway_offer(pending)
        || !pending.context["effect"]["op"]["candidate_spaces"]
            .as_array()
            .is_some_and(|spaces| spaces.contains(&json!(Space::GrainUtilization)))
    {
        return false;
    }
    let owner = &game.public.players[0];
    owner.supply.grain > 0 && owner.improvements.iter().any(|improvement| {
        let detail=Detail::SowDetailed {
            plantings: vec![],
            baking: vec![crate::engine::BakeAllocation {improvement:*improvement,grain:1}],
        };
        let mut probe=game.clone();
        probe.resolve_pending_and_resume(PendingResolution::Custom {
            payload:json!({"action":"accept","space":Space::GrainUtilization,"detail":detail,"manual_harvest":true}),
        }).is_ok()
    })
}

/// The two printed parts of Grain Utilization can be used together. Quote
/// an actual joint plan, not merely two independently affordable choices.
fn d051_archway_sow_and_bake_available(game: &Game, pending: &PendingDecision) -> bool {
    if pending.player != 0
        || !crate::returning_home::is_archway_offer(pending)
        || !pending.context["effect"]["op"]["candidate_spaces"]
            .as_array()
            .is_some_and(|spaces| spaces.contains(&json!(Space::GrainUtilization)))
    {
        return false;
    }
    let owner = &game.public.players[0];
    owner.supply.grain > 0 && owner.farm.iter().enumerate().any(|(cell,site)| {
        matches!(site.tile, crate::model::Tile::Field { crop: None, remaining: 0 })
            && [(Good::Grain, crate::model::Crop::Grain), (Good::Vegetable, crate::model::Crop::Vegetable)]
                .into_iter().any(|(good,crop)| {
                    if owner.supply.get(good) == 0 { return false; }
                    owner.improvements.iter().any(|improvement| {
                        let detail=Detail::SowDetailed {
                            plantings:vec![Plant { cell,crop,extra:false }],
                            baking:vec![crate::engine::BakeAllocation { improvement:*improvement,grain:1 }],
                        };
                        let mut probe=game.clone();
                        probe.resolve_pending_and_resume(PendingResolution::Custom {
                            payload:json!({"action":"accept","space":Space::GrainUtilization,"detail":detail,"manual_harvest":true}),
                        }).is_ok()
                    })
                })
    })
}

/// Reuse canonical fencing proposals including splits. Keep only proposals
/// that the actual relocation transaction can complete; the submitted plan
/// is independently checked by that same transaction.
fn d051_archway_fence_hints(game: &Game, pending: &PendingDecision) -> Option<Value> {
    d051_archway_fence_hints_for_space(game, pending, Space::Fencing)
}

fn d051_archway_redevelopment_hints(game: &Game, pending: &PendingDecision) -> Option<Value> {
    d051_archway_fence_hints_for_space(game, pending, Space::FarmRedevelopment)
}

fn d051_archway_redevelopment_detail(detail: Detail) -> Option<Detail> {
    match detail {
        Detail::Fence { pastures } if !pastures.is_empty() => Some(Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures,
        }),
        Detail::FenceDetailed {
            pastures,
            occupancy,
        } if !pastures.is_empty() => Some(Detail::RenovateDetailed {
            bonus_improvement: None,
            instant_baking: vec![],
            purchase_mode: crate::engine::PurchaseMode::Auto,
            pastures,
            occupancy: Some(occupancy),
        }),
        _ => None,
    }
}

fn d051_archway_fence_hints_for_space(
    game: &Game,
    pending: &PendingDecision,
    space: Space,
) -> Option<Value> {
    if pending.player != 0
        || !crate::returning_home::is_archway_offer(pending)
        || !pending.context["effect"]["op"]["candidate_spaces"]
            .as_array()?
            .iter()
            .any(|candidate| *candidate == json!(space))
    {
        return None;
    }
    let mut hints = Game::fence_hints_for_payer(&game.public.players[0]);
    hints.proposals.retain(|proposal| {
        let detail = match &proposal.occupancy {
            Some(occupancy) => Detail::FenceDetailed {
                pastures: proposal.pastures.clone(),
                occupancy: occupancy.clone(),
            },
            None => Detail::Fence {
                pastures: proposal.pastures.clone(),
            },
        };
        let detail = if space == Space::FarmRedevelopment {
            let Some(detail) = d051_archway_redevelopment_detail(detail) else {
                return false;
            };
            detail
        } else {
            detail
        };
        let mut probe = game.clone();
        probe.resolve_pending_and_resume(PendingResolution::Custom {
            payload:json!({"action":"accept","space":space,"detail":detail,"manual_harvest":true}),
        }).is_ok()
    });
    (!hints.proposals.is_empty()).then(|| json!(hints))
}

/// These actual animal-market routes support the native explicit placement
/// editor. Quote a legal canonical discard plan (not a forced policy):
/// the owner may keep/cook/return using the normal placement validator.
fn d051_archway_animal_markets(
    game: &Game,
    pending: &crate::pending::PendingDecision,
) -> Vec<Space> {
    if pending.player != 0 || !crate::returning_home::is_archway_offer(pending) {
        return Vec::new();
    }
    pending.context["effect"]["op"]["candidate_spaces"].as_array().into_iter().flatten()
        .filter_map(|raw| serde_json::from_value::<Space>(raw.clone()).ok())
        .filter(|space| {
            let species: &[Animal] = match space {
                Space::SheepMarket => &[Animal::Sheep],
                Space::PigMarket => &[Animal::Boar],
                Space::CattleMarket => &[Animal::Cattle],
                Space::AnimalMarket => &[Animal::Sheep, Animal::Boar, Animal::Cattle],
                _ => return false,
            };
            let count = if *space == Space::AnimalMarket { 1 } else {
                game.public.animal_accumulations.get(space).copied().unwrap_or(0)
            };
            species.iter().any(|animal| {
                let mut probe = game.clone();
                let detail = Detail::Animals(crate::engine::AnimalPlan::discard_all(*animal, count));
                probe.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":space,"detail":detail,"manual_harvest":true}),
                }).is_ok()
            })
        }).collect()
}

/// CPU-only final bonus offers are resolved without touching the human's
/// offer, regardless of which seat placed the final worker.
fn finish_cpu_final_bonus(game: &mut Game) -> Result<(), String> {
    for _ in 0..game.public.players.len() * 2 {
        let Some(pending) = game.pending() else { break };
        if pending.player == 0 {
            break;
        }
        if let Some(answer) = pending.cpu_renovation_owner_choice_default() {
            game.resolve_pending_and_resume(answer)?;
            continue;
        }
        let answer = if pending.asset_value_options().is_some() {
            PendingResolution::Custom {
                payload: json!({"purchase":null}),
            }
        } else if pending.c071_sow_options().is_some() || pending.d115_sow_options().is_some() {
            // CPU default remains a genuine logged decline. Never consume a
            // human's sow choice while draining another player's harvest.
            PendingResolution::Custom {
                payload: json!({"plantings":null}),
            }
        } else if crate::round_boundary::is_breeding_optional_buy_offer(pending) {
            // CPU-only C124 purchase: preserve the human's offer, but advance
            // the recorded harvest window past an opponent's optional buy.
            pending
                .headless_default_resolution()
                .ok_or("missing CPU breeding purchase decline")?
        } else if pending.is_d132_exemption_offer() {
            pending
                .headless_default_resolution()
                .ok_or("missing D132 decline")?
        } else if crate::returning_home::is_returning_home_choice_offer(pending) {
            pending
                .headless_default_resolution()
                .ok_or("missing CPU returning-home decline")?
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
            || pending.is_human_renovation_owner_choice()
            || crate::returning_home::is_ale_benches_offer(pending)
            || crate::returning_home::is_d102_return_stable_offer(pending)
            || crate::returning_home::is_d102_minor_child(pending)
            || crate::returning_home::is_returning_home_choice_offer(pending)
            || pending.is_d132_exemption_offer()
            || pending.is_e027_after_harvest_deposit()
            || pending.c071_sow_options().is_some()
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::HarvestDecisionWindow(payload)
                        if payload.offer.card_id == "D129"
                ))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::SpendResource { source_card, optional: true, .. }
                        if matches!(source_card.as_str(), "D039" | "D073" | "D137")
                ))
            || pending.d115_sow_options().is_some()
            || crate::round_boundary::is_c125_night_placement(pending)
            || (pending.player == 0
                && crate::round_boundary::is_breeding_optional_buy_offer(pending))
        {
            return Ok(transition);
        }
        let default = crate::paper_knife::cpu_child_default(pending)
            .or_else(|| pending.cpu_renovation_owner_choice_default())
            .or_else(|| pending.kind.default_resolution())
            .ok_or("the card decision before this harvest requires a choice")?;
        transition = game.resolve_pending_and_resume(default)?;
    }
    Err("card decisions before final harvest did not converge".into())
}

/// C124 石材輸入業者 (Stone Importer): the breeding-phase optional purchase
/// the engine queues (`HarvestBreedingOptionalBuy` + `breeding_optional_buy_rule`)
/// at the first harvest. Exposed ahead of the breeding plan so the Web shows
/// the printed choice during the breeding phase.
fn breeding_buy_stage_offer(
    game: &Game,
    preview: &crate::model::PublicState,
) -> Option<(String, u32, Good, u32)> {
    let harvest_idx = crate::harvest::harvest_index_for_round(game.public.round)?;
    let player = preview.players.first()?;
    if player.c108_next_harvest_skip.armed {
        return None;
    }
    // C071 液体肥料 and D115 飼い葉の栽培人 queue their own breeding offers
    // ahead of the C124 purchase. Defer to the engine's real window so those
    // human choices stay in order instead of being pre-answered.
    if player
        .played_cards
        .iter()
        .any(|id| matches!(id.as_str(), "C071" | "D115"))
    {
        return None;
    }
    for card_id in &player.played_cards {
        let Some((costs, gain_good, gain_amount)) =
            crate::harvest::breeding_optional_buy_rule(&game.card_set, card_id)
        else {
            continue;
        };
        let Some(&cost) = costs.get(harvest_idx) else {
            continue;
        };
        if player.supply.get(Good::Food) < cost {
            continue;
        }
        return Some((card_id.clone(), cost, gain_good, gain_amount));
    }
    None
}

/// Keep a human C124 石材輸入業者 breeding-phase purchase open: the Web
/// renders it during the staged harvest instead of auto-declining it.
fn finish_web_followups_keeping_breeding_buy(
    game: &mut Game,
    transition: Transition,
) -> Result<(), String> {
    if let Transition::Paused(ref pending) = transition {
        if pending.player == 0 && crate::round_boundary::is_breeding_optional_buy_offer(pending) {
            return Ok(());
        }
    }
    finish_web_followups(game, transition)
}

pub(crate) fn finish_web_followups(game: &mut Game, transition: Transition) -> Result<(), String> {
    finish_web_followups_with_breeding_choice(game, transition, false)
}

// The seven answer_cards-based manual harvest paths must retain the real
// owner C124 choice. Other callers keep their existing default-decline contract.
fn finish_web_followups_with_breeding_choice(
    game: &mut Game,
    mut transition: Transition,
    keep_breeding_buy: bool,
) -> Result<(), String> {
    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
        let Transition::Paused(pending) = transition else {
            return Ok(());
        };
        if matches!(pending.kind, PendingKind::FinalHarvestBonus { .. })
            || pending.asset_value_options().is_some()
            || pending.is_human_renovation_owner_choice()
            || pending.is_d132_exemption_offer()
            || pending.is_e027_after_harvest_deposit()
            || pending.c071_sow_options().is_some()
            || pending.d115_sow_options().is_some()
        {
            return finish_cpu_final_bonus(game);
        }
        if (keep_breeding_buy
            && pending.player == 0
            && crate::round_boundary::is_breeding_optional_buy_offer(&pending))
            || crate::round_boundary::keep_live_web_round_boundary(&pending)
            || crate::returning_home::keep_live_web_home_offer(&pending)
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::ChooseGain { source_card, .. }
                        if matches!(source_card.as_str(), "A086" | "B156" | "E022")
                ))
            || (pending.player == 0
                && (pending.is_junior_artist_offer() || pending.is_b150_move_offer()))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::Custom { source_card, payload }
                        if matches!(
                            (source_card.as_str(), payload["action"].as_str()),
                            ("B146", Some("discard_for_building_resource"))
                                | ("B147", Some("optional_pay_good_gain_animal"))
                        )
                ))
            || (pending.player == 0
                && (c072_improvement_offer(&pending, pending.id).is_some()
                    || c057_crudite_offer(&pending, pending.id).is_some()
                    || matches!(
                        &pending.kind,
                        PendingKind::Custom { source_card, payload }
                            if source_card == "C082"
                                && payload.get("action").and_then(Value::as_str)
                                    == Some("optional_multi_exchange")
                    )))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::Custom { payload, .. }
                        if matches!(
                            payload.get("type").and_then(Value::as_str),
                            Some(
                                "after_worker_optional_take_building_resource"
                                    | "optional_family_growth_after_room"
                                    | "a076_work_phase_start_exchange"
                            )
                        )
                ))
            || (pending.player == 0
                && (after_worker_optional_offer(&pending, pending.id).is_some()
                    || c142_bundle_offer(&pending, pending.id).is_some()))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::PlowFields { source_card, .. }
                        if matches!(source_card.as_str(), "A091" | "B091" | "D001" | "D090" | "E019" | "E128" | "E004")
                ))
            || (pending.player == 0
                && matches!(&pending.kind, PendingKind::NightLoot { source_card, .. } if source_card == "E005"))
            || (pending.player == 0 && pending.is_a092_adopt_newborn_offer())
            || (pending.player == 0
                && (pending.a150_stagehand_offer().is_some() || pending.is_a150_stagehand_child()))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::SpendResource { source_card, optional: true, .. }
                        if matches!(source_card.as_str(), "D039" | "D073" | "D137")
                ))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::HarvestDecisionWindow(payload)
                        if payload.offer.card_id == "D129"
                ))
            || (pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::GrantedAction {
                        source_card,
                        action: crate::turn_flow_ops::GrantedActionKind::PlayMinorImprovement,
                        ..
                    } if source_card == "B131"
                ))
        {
            return Ok(());
        }
        if pending.player == 0 && plow_sites(&pending).is_some() {
            return Err("先に種子図鑑の支払いか辞退を確定してください。".into());
        }
        if pending.player == 0
            && matches!(
                &pending.kind,
                PendingKind::AfterImprovementPrintedCostGain { .. }
            )
        {
            return Ok(());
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
        if d125_purchase_offer(&pending, pending.id, None).is_some() {
            return Ok(());
        }
        let Some(default) = crate::paper_knife::cpu_child_default(&pending)
            .or_else(|| pending.cpu_renovation_owner_choice_default())
            .or_else(|| pending.kind.default_resolution())
        else {
            return Err("改築後の追加選択にはまだ対応していません。この手を取り消せます。".into());
        };
        transition = game.resolve_pending_and_resume(default)?;
    }
    Err("改築後の処理が上限を超えました。".into())
}

fn c015_fences(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(&pending.kind, PendingKind::GrantedAction {
            source_card,
            action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
            trigger_space: Space::PigMarket,
            optional: true,
        } if source_card == "C015")
        && matches!(&pending.continuation,
            crate::pending::Continuation::BeforeWork { player: actor, completion, .. }
                if *actor == player && completion.action.space == Space::PigMarket)
}

fn c015_view(game: &Game, id: u64, cancellable: bool) -> Value {
    json!({"type":"c015_fences", "player":0, "source_card":"C015", "decision_id":id,
        "cancellable":cancellable,"hints":Game::fence_hints_for_payer(&game.public.players[0])})
}

fn c015_market_view(game: &Game, pending: &PendingDecision, id: u64, cancellable: bool) -> Value {
    let amount = match &pending.kind {
        PendingKind::Custom { payload, .. } => payload["amount"].clone(),
        _ => Value::Null,
    };
    json!({"type":"c015_market_placement","source_card":"C015","player":0,
        "decision_id":id,"cancellable":cancellable,"amount":amount,
        "player_projection":game.public.players[0]})
}

fn c015_market_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id)
        || !input.as_object().is_some_and(|fields| fields.len() == 2)
    {
        return Err("現在の猪配置の選択ではありません".into());
    }
    let plan: crate::engine::AnimalPlan = serde_json::from_value(
        input
            .get("plan")
            .cloned()
            .ok_or("猪の配置を指定してください")?,
    )
    .map_err(|_| "猪の配置が不正です")?;
    Ok(PendingResolution::Custom {
        payload: serde_json::to_value(plan).map_err(|e| e.to_string())?,
    })
}

fn c015_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id)
        || !input.as_object().is_some_and(|fields| fields.len() == 2)
    {
        return Err("現在の猟師の囲いの選択ではありません".into());
    }
    let value = input
        .get("detail")
        .ok_or("牧場を選ぶか、辞退してください")?;
    let detail = if value.is_null() {
        None
    } else {
        let detail = serde_json::from_value::<Detail>(value.clone())
            .map_err(|_| "柵を建てる牧場の持ち方が不正です")?;
        if !crate::cards::per_card_generated::c016::is_fencing_detail(&detail) {
            return Err("通常の柵を建てる牧場を指定してください".into());
        }
        Some(detail)
    };
    Ok(PendingResolution::GrantedAction { detail })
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
        "cancellable":cancellable,"hints":Game::fence_hints_for_payer(&game.public.players[0])})
}

fn b015_pasture_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(
            &pending.kind,
            PendingKind::AfterWorkerBuildPastureFromGainedWood { source_card, .. }
                if source_card == "B015"
        )
}

fn b015_pasture_hints(
    player: &crate::model::Player,
    wood_budget: u32,
    free_fence_segments: u32,
) -> crate::hints::FenceHints {
    use crate::hints::{FenceHints, FenceProposal};
    use crate::model::{CostSubstitutionPlan, Tile, FARM_CELLS};
    let empty = (0..FARM_CELLS)
        .filter(|&cell| matches!(player.farm[cell].tile, Tile::Empty))
        .collect::<Vec<_>>();
    let mut proposals = Vec::new();
    // The normal hints are intentionally bounded. Here the same canonical
    // wood-only builder validates each new one/two-cell candidate, rather
    // than advertising split/extension/substitute-payment candidates.
    let mut regions = empty.iter().map(|&cell| vec![cell]).collect::<Vec<_>>();
    for &a in &empty {
        for &b in &empty {
            if b > a {
                regions.push(vec![a, b]);
            }
        }
    }
    for region in regions {
        let mut trial = player.clone();
        trial.free_fence_wood = trial.free_fence_wood.saturating_add(free_fence_segments);
        let before = trial.supply.wood;
        let pastures = vec![region];
        if crate::engine::build_pastures_with_plan_on_space(
            &mut trial,
            &pastures,
            None,
            Some(&CostSubstitutionPlan::new(Vec::new())),
            None,
        )
        .is_ok()
        {
            let cost_wood = before.saturating_sub(trial.supply.wood);
            if cost_wood <= wood_budget {
                proposals.push(FenceProposal {
                    pastures,
                    occupancy: None,
                    cost_wood,
                    kind: "new".into(),
                });
            }
        }
    }
    FenceHints {
        available_wood: player.supply.wood.min(wood_budget),
        available_clay: 0,
        free_fence_wood: player.free_fence_wood.saturating_add(free_fence_segments),
        remaining_segments: 15usize.saturating_sub(player.fence_budget_used()),
        extendable_cells: Vec::new(),
        proposals,
    }
}

fn b015_pasture_view(
    game: &Game,
    pending: &PendingDecision,
    id: u64,
    cancellable: bool,
) -> Option<Value> {
    let PendingKind::AfterWorkerBuildPastureFromGainedWood {
        source_card,
        trigger_space,
        wood_budget,
        free_fence_segments,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0
        || !game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == source_card)
    {
        return None;
    }
    Some(
        json!({"type":"b015_pasture", "player":0, "source_card":source_card,
        "decision_id":id, "cancellable":cancellable,
        "trigger_space":serde_json::to_value(trigger_space).ok()?,
        "wood_budget":wood_budget, "free_fence_segments":free_fence_segments,
        "hints":b015_pasture_hints(&game.public.players[0], *wood_budget, *free_fence_segments)}),
    )
}

fn b015_pasture_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2) {
        return Err("牧場を選ぶか、辞退してください。".into());
    }
    let value = input
        .get("detail")
        .ok_or("牧場を選ぶか、辞退してください。")?;
    let detail = if value.is_null() {
        None
    } else {
        let detail = serde_json::from_value::<Detail>(value.clone())
            .map_err(|_| "柵を建てる牧場の指定が不正です。".to_string())?;
        if !matches!(detail, Detail::Fence { .. } | Detail::FenceDetailed { .. }) {
            return Err("柵を建てる牧場を指定してください。".into());
        }
        Some(detail)
    };
    Ok(PendingResolution::AfterWorkerBuildPastureFromGainedWood { detail })
}

fn c016_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id) {
        return Err("現在の畑の柵の選択ではありません".into());
    }
    let value = input
        .get("detail")
        .ok_or("牧場を選ぶか、辞退してください")?;
    let detail = if value.is_null() {
        None
    } else {
        let detail = serde_json::from_value::<Detail>(value.clone())
            .map_err(|_| "柵を建てる牧場の持ち方が不正です")?;
        if !crate::cards::per_card_generated::c016::is_fencing_detail(&detail) {
            return Err("柵を建てる牧場を指定してください".into());
        }
        Some(detail)
    };
    Ok(PendingResolution::GrantedAction { detail })
}

fn before_bake_bread_exchange_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && (matches!(
            &pending.kind,
            PendingKind::BeforeBakeBreadOptionalExchange { .. }
        ) || matches!(&pending.kind, PendingKind::BeforeWorkerExchange {
                source_card, pay_good: Good::Clay, pay_amount: 1,
                gain_good: Good::Grain, gain_amount: 1, ..
            } if source_card == "D066"))
}

fn before_bake_bread_exchange_view(
    pending: &PendingDecision,
    id: u64,
    cancellable: bool,
) -> Option<Value> {
    if !before_bake_bread_exchange_pending(pending, 0) {
        return None;
    }
    let (source_card, give, give_amount, receive, receive_amount, bonus_points) =
        match &pending.kind {
            PendingKind::BeforeBakeBreadOptionalExchange {
                source_card,
                give,
                give_amount,
                receive,
                receive_amount,
                bonus_points,
            } => (
                source_card,
                *give,
                *give_amount,
                *receive,
                *receive_amount,
                *bonus_points,
            ),
            PendingKind::BeforeWorkerExchange {
                source_card,
                pay_good,
                pay_amount,
                gain_good,
                gain_amount,
                ..
            } => (
                source_card,
                *pay_good,
                *pay_amount,
                *gain_good,
                *gain_amount,
                0,
            ),
            _ => return None,
        };
    Some(
        json!({"type":"before_bake_bread_optional_exchange", "player":0,
        "source_card":source_card, "decision_id":id, "cancellable":cancellable,
        "give":give, "give_amount":give_amount, "receive":receive,
        "receive_amount":receive_amount, "bonus_points":bonus_points}),
    )
}

fn before_bake_bread_exchange_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2)
        || !before_bake_bread_exchange_pending(pending, 0)
    {
        return Err("交換するか辞退してください。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("交換するか辞退してください。")?;
    match &pending.kind {
        PendingKind::BeforeWorkerExchange { .. } => {
            Ok(PendingResolution::BeforeWorkerExchange { take: confirmed })
        }
        PendingKind::BeforeBakeBreadOptionalExchange { .. } => {
            Ok(PendingResolution::BeforeBakeBreadOptionalExchange { confirmed })
        }
        _ => Err("パン焼き前の交換がありません。".into()),
    }
}

fn c112_exchange_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(
            &pending.kind,
            PendingKind::BeforeWorkerExchange {
                source_card,
                pay_good: Good::Food,
                pay_amount: 1,
                gain_good: Good::Grain,
                gain_amount: 1,
                ..
            } if source_card == "C112"
        )
}

fn c112_exchange_view(pending: &PendingDecision, id: u64, cancellable: bool) -> Option<Value> {
    if !c112_exchange_pending(pending, 0) {
        return None;
    }
    let PendingKind::BeforeWorkerExchange {
        source_card,
        pay_good,
        pay_amount,
        gain_good,
        gain_amount,
        ..
    } = &pending.kind
    else {
        return None;
    };
    Some(json!({
        "type": "c112_exchange",
        "player": 0,
        "source_card": source_card,
        "decision_id": id,
        "cancellable": cancellable,
        "give": pay_good,
        "give_amount": pay_amount,
        "receive": gain_good,
        "receive_amount": gain_amount,
    }))
}

fn c112_exchange_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|v| v.len() == 2) || !c112_exchange_pending(pending, 0) {
        return Err("交換するか辞退してください。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("交換するか辞退してください。")?;
    Ok(PendingResolution::BeforeWorkerExchange { take: confirmed })
}

fn cpu_c112_exchange_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && c112_exchange_pending(pending, pending.player) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

fn after_bake_bread_exchange_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(
            &pending.kind,
            PendingKind::AfterBakeBreadOptionalExchange { .. }
        )
}

fn after_bake_bread_exchange_view(
    pending: &PendingDecision,
    id: u64,
    cancellable: bool,
) -> Option<Value> {
    let PendingKind::AfterBakeBreadOptionalExchange {
        source_card,
        give,
        give_amount,
        receive,
        receive_amount,
        bonus_points,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0 {
        return None;
    }
    Some(
        json!({"type":"after_bake_bread_optional_exchange", "player":0,
        "source_card":source_card, "decision_id":id, "cancellable":cancellable,
        "give":give, "give_amount":give_amount,
        "receive":receive, "receive_amount":receive_amount,
        "bonus_points":bonus_points}),
    )
}

fn after_bake_bread_exchange_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id) {
        return Err("現在のパン焼き後の交換選択ではありません。".into());
    }
    if !input.as_object().is_some_and(|v| v.len() == 2) {
        return Err("交換するか辞退してください。".into());
    }
    let confirmed = input
        .get("confirmed")
        .and_then(Value::as_bool)
        .ok_or("交換するか辞退してください。")?;
    Ok(PendingResolution::AfterBakeBreadOptionalExchange { confirmed })
}

fn a048_exchange_pending(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(
            &pending.kind,
            PendingKind::AfterWoodDepositThresholdExchange {
                source_card,
                wood_deposited,
                wood_after,
            } if source_card == "A048" && *wood_deposited > 0 && *wood_after >= 5
        )
}

fn a048_view(pending: &PendingDecision, id: u64, cancellable: bool) -> Option<Value> {
    let PendingKind::AfterWoodDepositThresholdExchange {
        source_card,
        wood_deposited,
        wood_after,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0 || source_card != "A048" || *wood_deposited == 0 || *wood_after < 5 {
        return None;
    }
    Some(json!({
        "type": "a048_wood_exchange",
        "player": 0,
        "decision_id": id,
        "source_card": source_card,
        "wood_deposited": wood_deposited,
        "wood_after": wood_after,
        "wood_cost": 1,
        "food": 3,
        "optional": *wood_after < 7,
        "cancellable": cancellable,
    }))
}

fn a048_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = a048_view(pending, id, false).ok_or("現在の削り馬の交換ではありません。")?;
    if !input.as_object().is_some_and(|input| input.len() == 2) {
        return Err("交換または辞退を選んでください。".into());
    }
    let exchange = input
        .get("exchange")
        .and_then(Value::as_bool)
        .ok_or("交換または辞退を選んでください。")?;
    if !exchange && offer["optional"] != true {
        return Err("木材7以上では交換が必須です。".into());
    }
    Ok(PendingResolution::AfterWoodDepositThresholdExchange { exchange })
}

fn nail_basket_fences(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(&pending.kind, PendingKind::AfterWorkerPlaceStoneBuildFences {
            source_card, trigger_space: Space::Forest | Space::Copse | Space::Grove,
        } if source_card == "E015")
}

fn nail_basket_view(game: &Game, id: u64, cancellable: bool) -> Value {
    // Offer the actual fence budget AFTER the printed stone payment.
    // This projection neither spends nor moves any material on the live board.
    let mut payer = game.public.players[0].clone();
    if payer.supply.pay(Good::Stone, 1).is_err() {
        return Value::Null;
    }
    json!({"type":"e015_fences", "player":0, "source_card":"E015", "decision_id":id,
        "cancellable":cancellable, "hints":Game::fence_hints_for_payer(&payer)})
}

fn nail_basket_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input
        .as_object()
        .is_some_and(|object| object.len() == 2 && object.contains_key("detail"))
    {
        return Err("牧場を選ぶか、辞退してください。".into());
    }
    let detail: Option<Detail> =
        serde_json::from_value(input["detail"].clone()).map_err(|_| "柵の指定が不正です。")?;
    if detail.as_ref().is_some_and(|d| match d {
        Detail::Fence { .. } | Detail::FenceDetailed { .. } => false,
        Detail::WithCostSubstitution { detail, .. } => !matches!(
            detail.as_ref(),
            Detail::Fence { .. } | Detail::FenceDetailed { .. }
        ),
        _ => true,
    }) {
        return Err("柵を建てる牧場を指定してください。".into());
    }
    Ok(PendingResolution::AfterWorkerPlaceStoneBuildFences { detail })
}

fn cpu_nail_basket_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player != 0 && nail_basket_fences(pending, pending.player) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

// B026 耕地の垣根 (Agrarian Fences): after the owner uses Grain Utilization
// without performing both printed actions, the card offers a Build Fences
// action at its normal cost in place of the unused one (Issue #3897). The
// offer reuses the ordinary fencing editor, so the view carries the same
// fence hints as the Build Fences work action and the answer is a `Detail::
// Fence` / `FenceDetailed` (optionally wrapped in a cost substitution) or
// `null` to decline the printed "may".
fn b026_fences(pending: &PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(&pending.kind, PendingKind::AfterWorkerBuildFencesReplacement {
            source_card, ..
        } if source_card == "B026")
}

fn b026_view(game: &Game, id: u64) -> Value {
    json!({"type":"b026_fences", "player":0, "source_card":"B026", "decision_id":id,
        "hints":Game::fence_hints_for_payer(&game.public.players[0])})
}

fn b026_answer(input: &Value, id: u64) -> Result<PendingResolution, String> {
    if input.get("decision_id").and_then(Value::as_u64) != Some(id) {
        return Err("現在の耕地の垣根の選択ではありません".into());
    }
    let value = input
        .get("detail")
        .ok_or("柵を建てるか、辞退してください")?;
    let detail = if value.is_null() {
        None
    } else {
        let detail = serde_json::from_value::<Detail>(value.clone())
            .map_err(|_| "柵を建てる牧場の持ち方が不正です")?;
        if !crate::cards::per_card_generated::c016::is_fencing_detail(&detail) {
            return Err("柵を建てる牧場を指定してください".into());
        }
        Some(detail)
    };
    Ok(PendingResolution::AfterWorkerBuildFencesReplacement { detail })
}

// E088 柵作りの達人: the owner picks one printed wood tier *and* the exact fence
// layout. The editor payload is the canonical Build Fences hint set (complete
// new regions per changed pasture plus the animal allocation a split needs),
// and every tier is quoted at its printed flat wood price, so the preview and
// the settlement cannot disagree.
fn fence_master_view(game: &Game, id: u64, options: &[(u32, u32)]) -> Value {
    let player = &game.public.players[0];
    let hints = Game::fence_hints_for_payer(player);
    let tiers: Vec<Value> = options
        .iter()
        .map(|&(wood, fences)| {
            let proposals = serde_json::to_value(crate::round_boundary::fence_master::proposals(
                player, wood, fences,
            ))
            .unwrap_or_else(|_| json!([]));
            json!({
                "wood": wood,
                "fences": fences,
                "cost_wood": wood,
                "available_wood": player.supply.wood,
                "available_clay": player.supply.clay,
                "free_fence_wood": 0,
                "remaining_segments": hints.remaining_segments,
                "extendable_cells": hints.extendable_cells,
                "proposals": proposals,
            })
        })
        .collect();
    json!({
        "type":"fence_master", "player":0, "source_card":"E088", "decision_id":id,
        "options":options, "tiers":tiers
    })
}

// E088 answers: `{"decision_id":N,"wood":null}` declines the printed "may";
// `{"decision_id":N,"wood":2,"detail":<Build Fences detail>}` builds the exact
// layout the owner chose. A build without a layout is refused here so the
// human choice is never replaced by the engine's default.
fn fence_master_answer(
    input: &Value,
) -> Result<crate::round_boundary::RoundBoundaryResolution, String> {
    use crate::round_boundary::RoundBoundaryResolution;
    let wood: Option<u32> = serde_json::from_value(
        input
            .get("wood")
            .cloned()
            .ok_or("柵を建てるか、辞退してください。")?,
    )
    .map_err(|_| "木材の選択が不正です。")?;
    let Some(wood) = wood else {
        return Ok(RoundBoundaryResolution::Decline);
    };
    let detail: Detail = serde_json::from_value(
        input
            .get("detail")
            .cloned()
            .ok_or("建てる柵の配置を指定してください。")?,
    )
    .map_err(|_| "柵の配置が不正です。")?;
    if !matches!(detail, Detail::Fence { .. } | Detail::FenceDetailed { .. }) {
        return Err("通常の柵の建て方を指定してください。".into());
    }
    Ok(RoundBoundaryResolution::BuildFences {
        wood,
        detail: Some(detail),
    })
}

// Native C147 offers exactly one animal of the market species. Generate
// choices from the actual owner farm at the pause, not from caller quantities.
fn a167_d074_order(pending: &PendingDecision) -> bool {
    if pending.player != 0 {
        return false;
    }
    matches!(&pending.kind, PendingKind::ChooseTriggerOrder { phase, site, triggers }
        if *phase == crate::card_events::TriggerPhase::After
            && *site == crate::registry::EventKind::WorkerPlaced
            && triggers.len() == 2
            && triggers.iter().any(|(card, _, _)| card == "A167")
            && triggers.iter().any(|(card, _, _)| card == "D074"))
        && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
            if completion.action.space == Space::FarmExpansion)
}

fn c147_animal_options(
    game: &Game,
    pending: &PendingDecision,
) -> Option<Vec<crate::engine::AnimalPlan>> {
    use crate::engine::{AnimalPlan, CardAnimalMove};
    let PendingKind::ChooseAnimalPlacement {
        source_card,
        animal,
        amount: 1,
    } = &pending.kind
    else {
        return None;
    };
    if pending.player != 0 || !matches!(source_card.as_str(), "C147" | "A167") {
        return None;
    }
    let p = &game.public.players[0];
    if !p.played_cards.iter().any(|id| id == source_card) {
        return None;
    }
    let empty = AnimalPlan::discard_all(*animal, 0);
    let mut plans = Vec::new();
    let mut offer = |plan: AnimalPlan| {
        if crate::engine::place_animals(&mut p.clone(), &plan, 1, &game.card_set.definitions)
            .is_ok()
        {
            plans.push(plan);
        }
    };
    let mut pet = empty.clone();
    pet.pet = true;
    offer(pet);
    for pasture in &p.pastures {
        let mut plan = empty.clone();
        plan.to_pastures.push((pasture.id, 1));
        offer(plan);
    }
    for (index, cell) in p.farm.iter().enumerate() {
        if cell.stable {
            let mut plan = empty.clone();
            plan.to_stables.push(index);
            offer(plan);
        }
    }
    for holding in &p.card_animal_holdings {
        let mut plan = empty.clone();
        plan.to_cards.push(CardAnimalMove {
            card_id: holding.card_id.clone(),
            quantity: 1,
        });
        offer(plan);
    }
    let mut cooked = empty;
    cooked.cook = 1;
    offer(cooked);
    offer(AnimalPlan::discard_all(*animal, 1));
    Some(plans)
}

fn a073_sow(pending: &crate::pending::PendingDecision, player: usize) -> bool {
    pending.player == player
        && matches!(&pending.kind, PendingKind::GrantedAction {
        source_card,
        action: crate::turn_flow_ops::GrantedActionKind::Sow,
        optional: true,
        ..
    } if matches!(source_card.as_str(), "A073" | "D112"))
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

fn a073_view(id: u64, source_card: &str) -> Value {
    json!({"type":"a073_sow", "player":0, "source_card":source_card, "decision_id":id})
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
            harvest_spend_done: Vec::new(),
            harvest_spend_choices: Vec::new(),
        };
        session.advance_cpu()?;
        Ok(session)
    }
    /// Step past CPU-side renovation prefix decisions so a human C146 or
    /// C153 owner's choice is never auto-declined by the CPU loop.
    fn stage_cpu_renovation_owner_choice(&mut self, action: &Action) -> Result<bool, String> {
        let actor = self.game.public.active_player;
        if actor == 0
            || !action_may_renovate(action)
            || !human_renovation_owner_choice_available(&self.game)
        {
            return Ok(false);
        }
        let house_before = self.game.public.players[actor].house;
        if house_before == crate::model::House::Stone {
            return Ok(false);
        }
        let (step, _) = self.game.probe_action(action)?;
        if !matches!(step, Transition::Paused(_)) {
            return Ok(false);
        }
        let harvesting = self.game.will_harvest_after_work();
        let mut staged = self.game.clone();
        staged.apply_with_decisions(action.clone())?;
        let mut answers = Vec::new();
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Some(offer) = staged.pending() else {
                return Ok(false);
            };
            let renovated = staged.public.players[actor].house != house_before;
            let human_owner_choice = offer.player == 0
                && renovated
                && (offer.is_c146_claim_offer()
                    || c153_offer(offer, offer.id).is_some()
                    || d161_offer(offer, offer.id).is_some());
            if human_owner_choice {
                if harvesting {
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action: action.clone(),
                        answers,
                        offer_id: None,
                    });
                    self.bind_stage_id();
                } else {
                    self.game = staged;
                }
                return Ok(true);
            }
            let Some(answer) = cpu_renovation_prefix_default(&staged, offer)
                .or_else(|| offer.cpu_renovation_owner_choice_default())
            else {
                return Ok(false);
            };
            if harvesting {
                preview_resume_post_work_sequence(&mut staged, action.space, answer.clone())?;
            } else {
                staged.resolve_pending_and_resume(answer.clone())?;
            }
            answers.push(answer);
        }
        Err("改築後の所有者の選択が完了しません。".into())
    }

    /// Keep an E167 affected human's choice before ordinary final-worker
    /// feeding, even when the occupation belongs to the CPU.
    fn stage_e167_final_worker(&mut self, action: &Action) -> Result<bool, String> {
        if !self.game.will_harvest_after_work()
            || !matches!(&action.detail, Detail::PlayOccupation { card_id } if card_id == "E167")
        {
            return Ok(false);
        }
        let (step, _) = self.game.probe_action(action)?;
        if !matches!(&step, Transition::Paused(pending) if pending.is_e167_dairy_offer()) {
            return Ok(false);
        }
        let mut staged = self.game.clone();
        staged.apply_with_decisions(action.clone())?;
        let mut answers = Vec::new();
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let offer = staged.pending().ok_or("酪農家の選択を再現できません。")?;
            if e167_offer(offer, offer.id).is_some() {
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action: action.clone(),
                    answers,
                    offer_id: None,
                });
                self.bind_stage_id();
                return Ok(true);
            }
            let answer = e167_cpu_default(offer).ok_or("未対応の酪農家の選択です。")?;
            preview_resume_post_work_sequence(&mut staged, action.space, answer.clone())?;
            answers.push(answer);
        }
        Err("酪農家の選択が完了しません。".into())
    }

    /// Stage a final CPU action until E148's human-owner choice. CPU-owned
    /// predecessors (notably C138 on Day Laborer) are replayed with the same
    /// deterministic answers used by the harvest projection.
    fn stage_e148_final_worker(&mut self, action: &Action) -> Result<bool, String> {
        if !self.game.will_harvest_after_work() {
            return Ok(false);
        }
        let mut staged = self.game.clone();
        let mut step = staged.apply_with_decisions(action.clone())?;
        let mut answers = Vec::new();
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(pending) = &step else {
                return Ok(false);
            };
            if pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::PlaceTriggeredReservedStable { .. }
                )
            {
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action: action.clone(),
                    answers,
                    offer_id: None,
                });
                self.bind_stage_id();
                return Ok(true);
            }
            if pending.player == 0 {
                return Ok(false);
            }
            let answer = cpu_c138_work_default(&staged, pending)
                .or_else(|| e167_cpu_default(pending))
                .or_else(|| cpu_paper_knife_work_default(&staged, pending))
                .or_else(|| cpu_typed_bake_default(&staged, pending))
                .or_else(|| cpu_c147_work_default(&staged, pending))
                .or_else(|| cpu_c080_default(&staged, pending));
            let Some(answer) = answer else {
                return Ok(false);
            };
            step = preview_resume_post_work_sequence(&mut staged, action.space, answer.clone())?;
            answers.push(answer);
        }
        Err("怠け者の厩建設選択が完了しません。".into())
    }

    /// Stage a final-work action until the first HUMAN optional-tail offer,
    /// recording deterministic answers for CPU-owned tail offers ahead of
    /// it (e.g. a CPU A159 decline before the human's A154). Returns false
    /// without committing anything when the sequence does not reach a
    /// human tail offer through CPU tail defaults alone; the existing
    /// per-card final-worker paths remain responsible for those cases.
    fn stage_optional_tail_final_worker(&mut self, action: &Action) -> Result<bool, String> {
        if !self.game.will_harvest_after_work() {
            return Ok(false);
        }
        let (step, _) = self.game.probe_action(action)?;
        if !matches!(step, Transition::Paused(_)) {
            return Ok(false);
        }
        let mut staged = self.game.clone();
        let mut step = staged.apply_with_decisions(action.clone())?;
        let mut answers = Vec::new();
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(offer) = &step else {
                return Ok(false);
            };
            if offer.player == 0 {
                if offer.is_optional_tail_offer() && post_work_sequence_offer(&staged, 0).is_some()
                {
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action: action.clone(),
                        answers,
                        offer_id: None,
                    });
                    self.bind_stage_id();
                    return Ok(true);
                }
                if action.space == Space::Fencing
                    && self.game.public.players[0]
                        .played_cards
                        .iter()
                        .any(|id| id == "C167")
                {
                    // Harvest preview may choose a deterministic default for a
                    // human-owned optional effect. Never fall through to that
                    // path with an earlier human prefix: this branch has no
                    // generic Web stage for an unsupported choice, so reject
                    // explicitly instead of silently skipping the choice.
                    // A direct C167 offer was handled above, and CPU prefixes
                    // continue through the recorded-default path below.
                    return Err("C167 final-work chain has an unsupported human decision".into());
                }
                return Ok(false);
            }
            let Some(answer) = optional_tail_cpu_default(offer)
                .or_else(|| c167_d083_prefix_default(&staged, offer))
            else {
                return Ok(false);
            };
            match preview_resume_post_work_sequence(&mut staged, action.space, answer.clone()) {
                Ok(next) => step = next,
                Err(_) => return Ok(false),
            }
            answers.push(answer);
        }
        Err("optional tail choices before harvest did not converge".into())
    }

    fn queue_or_apply(&mut self, action: Action) -> Result<(), String> {
        // A150 may follow another CPU-owned optional tail offer. Native
        // ordinary work keeps the real log of each prefix answer and stops
        // at the first human A150 choice, without committing a search clone.
        if self.game.public.active_player != 0
            && action.space == Space::TravelingPlayers
            && !self.game.will_harvest_after_work()
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A150")
        {
            let mut staged = self.game.clone();
            let mut step = staged.apply_with_decisions(action.clone())?;
            for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                let Transition::Paused(offer) = &step else {
                    break;
                };
                if a150_offer(offer, offer.id).is_some() {
                    self.game = staged;
                    return Ok(());
                }
                let Some(answer) = optional_tail_cpu_default(offer) else {
                    break;
                };
                step = staged.resolve_pending_and_resume(answer)?;
            }
        }
        // On non-final Fencing the actual owner's first C167 offer is logged
        // as an ordinary interactive pause. For an earlier CPU-owned prefix,
        // the common live optional-tail guard preserves the later human offer.
        if self.game.public.active_player != 0
            && action.space == Space::Fencing
            && !self.game.will_harvest_after_work()
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "C167")
            && self
                .game
                .probe_action(&action)?
                .1
                .pending()
                .is_some_and(|p| p.player == 0 && p.c167_cattle_buyer_offer().is_some())
        {
            self.game.apply_with_decisions(action)?;
            return Ok(());
        }
        // A159 is the affected human's choice while a rival takes a marine
        // accumulation space. Never resolve that owner's choice in CPU policy.
        if self.game.public.active_player != 0
            && matches!(action.space, Space::Fishing | Space::ReedBank)
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A159")
        {
            let (step, _) = self.game.probe_action(&action)?;
            if matches!(&step, Transition::Paused(offer) if a159_offer(offer,offer.id).is_some()) {
                if self.game.will_harvest_after_work() {
                    let mut staged = self.game.clone();
                    let Transition::Paused(offer) = staged.apply_with_decisions(action.clone())?
                    else {
                        return Err("海の指物師の選択を再現できません。".into());
                    };
                    if a159_offer(&offer, offer.id).is_none() {
                        return Err("海の指物師の選択を再現できません。".into());
                    }
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action,
                        answers: Vec::new(),
                        offer_id: None,
                    });
                    self.bind_stage_id();
                } else {
                    self.game.apply_with_decisions(action)?;
                }
                return Ok(());
            }
        }
        // A132 Publican is the affected human's choice while a rival performs
        // an unconditional Sow. Keep that owner decision out of CPU policy.
        if self.game.public.active_player != 0
            && crate::sow_hooks::is_unconditional_sow_action(&action)
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A132")
        {
            let (step, _) = self.game.probe_action(&action)?;
            // Ordinary CPU sowing may first pause for its own Drill Harrow.
            // Preserve that real before-work continuation and policy answer
            // if it leads to the human Publican offer. Never use a search
            // clone as the committed game, and leave final-worker staging to
            // its separate harvest continuation contract.
            if !self.game.will_harvest_after_work()
                && matches!(&step, Transition::Paused(offer)
                    if offer.player == self.game.public.active_player
                        && matches!(&offer.kind, PendingKind::PlowFields { source_card, .. }
                            if source_card == "D017")
                        && matches!(&offer.continuation, crate::pending::Continuation::BeforeWork {
                            player, stage: crate::pending::BeforeWorkStage::Actor, completion, ..
                        } if *player == offer.player && completion.action == action))
            {
                let mut staged = self.game.clone();
                let Transition::Paused(prefix) = staged.apply_with_decisions(action.clone())?
                else {
                    return Err("Drill Harrow choice path changed".into());
                };
                let answer = prefix
                    .headless_default_resolution()
                    .ok_or("missing Drill Harrow CPU default")?;
                let after = staged.resolve_pending_and_resume(answer)?;
                if matches!(&after, Transition::Paused(offer) if a132_offer(offer, offer.id).is_some())
                {
                    self.game = staged;
                    return Ok(());
                }
            }
            if matches!(&step, Transition::Paused(offer) if a132_offer(offer,offer.id).is_some()) {
                if self.game.will_harvest_after_work() {
                    let mut staged = self.game.clone();
                    let Transition::Paused(offer) = staged.apply_with_decisions(action.clone())?
                    else {
                        return Err("居酒屋の店主の選択を再現できません。".into());
                    };
                    if a132_offer(&offer, offer.id).is_none() {
                        return Err("居酒屋の店主の選択を再現できません。".into());
                    }
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action,
                        answers: Vec::new(),
                        offer_id: None,
                    });
                    self.bind_stage_id();
                } else {
                    self.game.apply_with_decisions(action)?;
                }
                return Ok(());
            }
        }
        // A154 is the affected human owner's choice while a rival uses a food
        // accumulation space. Never resolve that owner's choice in CPU policy.
        if self.game.public.active_player != 0
            && matches!(action.space, Space::Fishing | Space::TravelingPlayers)
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A154")
        {
            let (step, _) = self.game.probe_action(&action)?;
            if matches!(&step, Transition::Paused(offer) if a154_paymaster_offer(offer,offer.id).is_some())
            {
                if self.game.will_harvest_after_work() {
                    let mut staged = self.game.clone();
                    let Transition::Paused(offer) = staged.apply_with_decisions(action.clone())?
                    else {
                        return Err("主計官の選択を再現できません。".into());
                    };
                    if a154_paymaster_offer(&offer, offer.id).is_none() {
                        return Err("主計官の選択を再現できません。".into());
                    }
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action,
                        answers: Vec::new(),
                        offer_id: None,
                    });
                    self.bind_stage_id();
                } else {
                    self.game.apply_with_decisions(action)?;
                }
                return Ok(());
            }
        }
        // D149 is the affected human owner's exclusive choice while a rival
        // uses a Quarry (石切り場): 1 food or 1 free stable, or decline. Never
        // resolve that owner's choice in CPU policy, and stage it in front of
        // the final-work harvest like the other owner offers.
        if self.game.public.active_player != 0
            && matches!(action.space, Space::WesternQuarry | Space::EasternQuarry)
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D149")
        {
            let (step, _) = self.game.probe_action(&action)?;
            if matches!(&step, Transition::Paused(offer) if d149_offer(&self.game, offer, offer.id).is_some())
            {
                if self.game.will_harvest_after_work() {
                    let mut staged = self.game.clone();
                    let Transition::Paused(offer) = staged.apply_with_decisions(action.clone())?
                    else {
                        return Err("臨時労働者の選択を再現できません。".into());
                    };
                    if d149_offer(&staged, &offer, offer.id).is_none() {
                        return Err("臨時労働者の選択を再現できません。".into());
                    }
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action,
                        answers: Vec::new(),
                        offer_id: None,
                    });
                    self.bind_stage_id();
                } else {
                    self.game.apply_with_decisions(action)?;
                }
                return Ok(());
            }
        }
        if self.game.public.active_player != 0
            && action.space == Space::TravelingPlayers
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "C152" || id == "A158")
        {
            let owner_interrupt = |p: &PendingDecision| {
                p.player == 0
                    && (matches!(&p.kind, PendingKind::C152PuppeteerInterrupt { .. })
                        || is_a158_web_offer(p))
            };
            let (_, projection) = self.game.probe_action(&action)?;
            if projection.pending().is_some_and(owner_interrupt) {
                if self.game.will_harvest_after_work() {
                    let mut staged = self.game.clone();
                    let Transition::Paused(p) = staged.apply_with_decisions(action.clone())? else {
                        return Err("カード所有者の選択を再現できません。".into());
                    };
                    if !owner_interrupt(&p) {
                        return Err("カード所有者の選択を再現できません。".into());
                    }
                    self.pending = Some(PendingHarvest::PostWorkSequence {
                        game: Box::new(staged),
                        action,
                        answers: Vec::new(),
                        offer_id: None,
                    });
                    self.bind_stage_id();
                } else {
                    self.game.apply_with_decisions(action)?;
                }
                return Ok(());
            }
        }
        if self.stage_cpu_renovation_owner_choice(&action)? {
            return Ok(());
        }
        // E148's other-player interrupt belongs to the human owner, not to
        // the CPU actor. Preserve that pause instead of letting the live Web
        // boundary consume its deterministic first-site default. The same
        // staged form is required before a final worker's harvest.
        let e148_reserved_trigger = self.game.public.active_player != 0
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E148")
            && self.game.public.players[0]
                .e148_reserved_spaces
                .contains(&action.space);
        if e148_reserved_trigger
            && self.game.will_harvest_after_work()
            && self.stage_e148_final_worker(&action)?
        {
            return Ok(());
        }
        if e148_reserved_trigger {
            if let Ok((step, _)) = self.game.probe_action(&action) {
                if matches!(&step, Transition::Paused(p) if p.player == 0 && matches!(&p.kind, PendingKind::PlaceTriggeredReservedStable { .. }))
                {
                    if self.game.will_harvest_after_work() {
                        let mut staged = self.game.clone();
                        let Transition::Paused(p) = staged.apply_with_decisions(action.clone())?
                        else {
                            return Err("怠け者の厩建設選択を再現できません。".into());
                        };
                        if p.player != 0
                            || !matches!(&p.kind, PendingKind::PlaceTriggeredReservedStable { .. })
                        {
                            return Err("怠け者の厩建設選択を再現できません。".into());
                        }
                        self.pending = Some(PendingHarvest::PostWorkSequence {
                            game: Box::new(staged),
                            action,
                            answers: Vec::new(),
                            offer_id: None,
                        });
                        self.bind_stage_id();
                    } else {
                        self.game.apply_with_decisions(action)?;
                    }
                    return Ok(());
                }
            }
        }
        if self.stage_e167_final_worker(&action)? {
            return Ok(());
        }
        // The native logged interactive route preserves every affected
        // decision; the Web CPU loop below answers only its own seats.
        if !self.game.will_harvest_after_work()
            && matches!(&action.detail, Detail::PlayOccupation { card_id } if card_id == "E167")
            && self
                .game
                .probe_action(&action)?
                .1
                .pending()
                .is_some_and(|p| p.is_e167_dairy_offer())
        {
            self.game.apply_with_decisions(action)?;
            return Ok(());
        }
        if self.game.will_harvest_after_work() {
            // A111 壁装飾人 / A115 森林官: keep the card's own decision ahead
            // of the harvest feed when the triggering use is the last worker.
            let owns_decision_card = match action.space {
                Space::FarmExpansion => self.game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "A111"),
                Space::Forest | Space::Copse | Space::Grove => self.game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "A115"),
                _ => false,
            };
            if owns_decision_card {
                let (step, _) = self.game.probe_action(&action)?;
                if let Transition::Paused(offer) = step {
                    if offer.player == 0
                        && matches!(
                            &offer.kind,
                            PendingKind::SowOneField { .. }
                                | PendingKind::A111RoomBuildRoundFood { .. }
                        )
                    {
                        let mut staged = self.game.clone();
                        let Transition::Paused(committed) =
                            staged.apply_with_decisions(action.clone())?
                        else {
                            return Err("カードの選択を再現できません。".into());
                        };
                        if committed.player != 0
                            || !matches!(
                                &committed.kind,
                                PendingKind::SowOneField { .. }
                                    | PendingKind::A111RoomBuildRoundFood { .. }
                            )
                        {
                            return Err("カードの選択を再現できません。".into());
                        }
                        self.pending = Some(PendingHarvest::PostWorkSequence {
                            game: Box::new(staged),
                            action,
                            answers: Vec::new(),
                            offer_id: None,
                        });
                        self.bind_stage_id();
                        return Ok(());
                    }
                }
            }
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
            if worker != 0
                && (crate::baking_capability::oven_purchase_card(&action).is_some()
                    || (crate::baking_capability::major_oven_without_immediate_bake(&action)
                        .is_some()
                        && crate::baking_capability::has_owned_minor_baking_slot(
                            self.game.card_set.card_set(),
                            &self.game.public.players[worker],
                        ))
                    || (crate::baking_capability::site_manager_ordinary_work(&action)
                        && crate::baking_capability::has_owned_minor_baking_slot(
                            self.game.card_set.card_set(),
                            &self.game.public.players[worker],
                        ))
                    || ((action.space == Space::Fencing
                        || (action.space == Space::GrainUtilization
                            && matches!(&action.detail, Detail::BakeWithSources { .. })))
                        && self.game.public.players[worker]
                            .played_cards
                            .iter()
                            .any(|id| id == "B130")
                        && crate::baking_capability::has_owned_minor_baking_slot(
                            self.game.card_set.card_set(),
                            &self.game.public.players[worker],
                        ))
                    || (action.space == Space::GrainSeeds
                        && self.game.public.players[worker]
                            .played_cards
                            .iter()
                            .any(|id| id == "E115"))
                    || (matches!(action.space, Space::Lessons | Space::ExtraLessons)
                        && self.game.public.players[worker]
                            .played_cards
                            .iter()
                            .any(|id| id == "B025")
                        && crate::baking_capability::has_owned_minor_baking_slot(
                            self.game.card_set.card_set(),
                            &self.game.public.players[worker],
                        ))
                    || (matches!(action.space, Space::Farmland | Space::Cultivation)
                        && self.game.public.players[worker]
                            .played_cards
                            .iter()
                            .any(|id| id == "A024")
                        && crate::baking_capability::has_owned_minor_baking_slot(
                            self.game.card_set.card_set(),
                            &self.game.public.players[worker],
                        ))
                    || (action
                        .space
                        .is_accumulation_space(self.game.config.players, true)
                        && self.game.public.players[worker]
                            .played_cards
                            .iter()
                            .any(|id| id == "C025")))
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if cpu_typed_bake_default(&projected, offer).is_some()
                        || (offer.context.get("c025_before_bake").is_some()
                            && (cpu_before_bake_bread_exchange_default(offer).is_some()
                                || cpu_c060_before_bake_default(offer).is_some())))
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_typed_bake_default(&projected, offer)
                            .or_else(|| {
                                offer
                                    .context
                                    .get("c025_before_bake")
                                    .and_then(|_| cpu_before_bake_bread_exchange_default(offer))
                            })
                            .or_else(|| {
                                offer
                                    .context
                                    .get("c025_before_bake")
                                    .and_then(|_| cpu_c060_before_bake_default(offer))
                            })
                            .ok_or("CPU baking grant continuation needs a choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU baking choices before harvest did not converge".into());
                }
            }
            if worker != 0
                && action.space == Space::CattleMarket
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "C147")
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if cpu_c147_work_default(&projected, offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_c147_work_default(&projected, offer)
                            .ok_or("CPU C147 continuation needs another choice before harvest")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU C147 choices before harvest did not converge".into());
                }
            }
            if worker != 0
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "C080")
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer) if cpu_c080_default(&projected, offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_c080_default(&projected, offer)
                            .ok_or("CPU C080 continuation needs another choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU C080 choices before harvest did not converge".into());
                }
            }
            if worker != 0
                && matches!(action.space, Space::Forest | Space::Copse | Space::Grove)
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "E015")
            {
                let (step, mut projected) = self.game.probe_action(&action)?;
                if let Transition::Paused(offer) = step {
                    if let Some(answer) = cpu_nail_basket_default(&offer) {
                        if matches!(
                            projected.preview_resume_nail_basket(answer.clone(), action.space)?,
                            Transition::Completed
                        ) {
                            return self.queue_harvest(HarvestWork::PostWorkSequence {
                                action,
                                answers: vec![answer],
                            });
                        }
                        // A sibling choice may require another registered path.
                        // Keep the existing work/harvest dispatcher as fallback.
                    }
                }
            }
            if worker != 0
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "D066")
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if cpu_before_bake_bread_exchange_default(offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_before_bake_bread_exchange_default(offer)
                            .ok_or("CPU D066 continuation needs another choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU D066 choices before harvest did not converge".into());
                }
            }
            if worker != 0
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "C112")
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if cpu_c112_exchange_default(offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_c112_exchange_default(offer)
                            .ok_or("CPU C112 continuation needs another choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU C112 choices before harvest did not converge".into());
                }
            }
            if worker != 0
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "A030" || id == "C061")
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if cpu_after_bake_bread_exchange_default(offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_bake_sequence_default(offer)
                            .ok_or("CPU A030/C061 continuation needs another choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU A030/C061 choices before harvest did not converge".into());
                }
            }
            if worker != 0
                && self.game.public.players[worker]
                    .played_cards
                    .iter()
                    .any(|id| id == "A048")
            {
                let (mut step, mut projected) = self.game.probe_action(&action)?;
                if matches!(&step, Transition::Paused(offer)
                    if cpu_a048_exchange_default(offer).is_some()
                        || mushroom::cpu_wood_choice_default(offer).is_some())
                {
                    let mut answers = Vec::new();
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(offer) = &step else {
                            return self
                                .queue_harvest(HarvestWork::PostWorkSequence { action, answers });
                        };
                        let answer = cpu_a048_exchange_default(offer)
                            .or_else(|| mushroom::cpu_wood_choice_default(offer))
                            .ok_or("CPU A048 continuation needs another choice")?;
                        step = preview_resume_post_work_sequence(
                            &mut projected,
                            action.space,
                            answer.clone(),
                        )?;
                        answers.push(answer);
                    }
                    return Err("CPU A048 choices before harvest did not converge".into());
                }
            }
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
            if worker != 0 && self.game.cards.hands[worker].iter().any(|id| id == "E097") {
                let (step, mut projected) = self.game.probe_action(&action)?;
                if let Transition::Paused(offer) = step {
                    if Game::e097_work_offer(&offer) {
                        let answer = offer
                            .headless_default_resolution()
                            .ok_or("missing E097 CPU default")?;
                        if !matches!(
                            projected.preview_resume_e097_work(answer.clone(), action.space)?,
                            Transition::Completed
                        ) {
                            return Err("unsupported CPU continuation after Beneficiary".into());
                        }
                        return self.queue_harvest(HarvestWork::PostWorkSequence {
                            action,
                            answers: vec![answer],
                        });
                    }
                }
            }
            if self.stage_optional_tail_final_worker(&action)? {
                return Ok(());
            }
            self.queue_harvest(HarvestWork::Ordinary(action))
        } else if self.game.public.active_player == 0
            && matches!(action.space, Space::Forest | Space::Copse | Space::Grove)
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B131")
        {
            self.game.apply_with_decisions(action)?;
            Ok(())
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
        let work = match work {
            HarvestWork::B165GrainFields { work, .. } => work.as_ref(),
            other => other,
        };
        let mut staged = Box::new(self.game.clone());
        let action = work.action().clone();
        if early_feeding.is_none()
            && matches!(work, HarvestWork::Ordinary(_))
            && (crate::returning_home::may_open_pre_harvest_offer(&staged)
                || staged.public.card_action_spaces.get("D051").is_some())
        {
            // Probe Web's deterministic defaults (notably B060). Adopt
            // this route only if it reaches an actual A152/D018 owner decision.
            if staged
                .apply_web_round_boundary(action.clone(), &SimpleHarvestDetails)
                .is_ok()
                && staged.pending().is_some_and(|pending| {
                    pending.is_work_phase_rooms()
                        || crate::returning_home::is_pre_harvest_offer(pending)
                        || crate::returning_home::is_archway_offer(pending)
                })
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
                    } else if let Some(resolution) = a132_cpu_default(p) {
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
            HarvestWork::B165GrainFields { .. } => return Ok(None),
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
                feeding: None,
                b165_fields: Vec::new(),
            })
        } else {
            PendingHarvest::Feeding(work)
        });
        Ok(())
    }

    fn queue_harvest(&mut self, work: HarvestWork) -> Result<(), String> {
        let might_offer = crate::returning_home::may_open_pre_harvest_offer(&self.game)
            || self.game.public.card_action_spaces.get("D051").is_some();
        let field_bonus_offer = self.has_cube_cutter_rule()
            || crate::harvest::field_bonus_exchange_rule(&self.game.card_set, "B101").is_some()
            || crate::harvest::field_bonus_exchange_rule(&self.game.card_set, "C029").is_some();
        let human_work = self.game.public.active_player == 0;
        let pre_field_plan_cards = (human_work
            && (work.plays_minor_card("C054")
                || work.plays_minor_card("C063")
                || work.plays_minor_card("E073")
                || work.plays_minor_card("E058")))
            || work.pre_field_owner(&self.game).is_some_and(|owner| {
                owner
                    .played_cards
                    .iter()
                    .any(|id| matches!(id.as_str(), "C054" | "C063" | "E073" | "E110" | "E058"))
            });
        if might_offer || (field_bonus_offer && !pre_field_plan_cards) {
            if let Some(staged) = self.replay_final_work_to_card_offer(&work)? {
                if staged.pending().is_some_and(|pending| {
                    pending.is_work_phase_rooms()
                        || crate::returning_home::is_pre_harvest_offer(pending)
                        || crate::returning_home::is_archway_offer(pending)
                }) {
                    self.game = *staged;
                    self.pending = None;
                    return Ok(());
                }
                if field_bonus_offer
                    && !pre_field_plan_cards
                    && CubeCutterHarvest::is_offer(&staged)
                {
                    self.pending = Some(PendingHarvest::CubeCutter(CubeCutterHarvest {
                        staged,
                        work,
                        id: None,
                        feeding: None,
                        b165_fields: Vec::new(),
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
                if pending.player != 0 && Game::e097_work_offer(pending) {
                    let answer = pending
                        .headless_default_resolution()
                        .ok_or("missing Beneficiary CPU default")?;
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = cpu_c147_work_default(&self.game, pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0 && pending.is_d159_reed_seller_offer() {
                    // This route deliberately makes no optional purchase for
                    // the CPU. A mandatory choice among existing volunteers
                    // takes the first legal recorded offer.
                    let payload = match pending.context["phase"].as_str() {
                        Some("offer_reed" | "volunteer") => json!({"action":"decline"}),
                        Some("choose_buyer") => {
                            let buyer = pending.context["volunteers"]
                                .as_array()
                                .and_then(|items| items.first())
                                .and_then(Value::as_u64)
                                .ok_or("D159 buyer choice has no volunteers")?;
                            json!({"action":"choose_buyer","buyer":buyer})
                        }
                        _ => return Err("invalid D159 offer phase".into()),
                    };
                    self.game
                        .resolve_pending_and_resume(PendingResolution::Custom { payload })?;
                    continue;
                }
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
                if let Some(answer) = cpu_nail_basket_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0
                    && (a073_sow(pending, pending.player)
                        || c016_fences(pending, pending.player)
                        || c015_fences(pending, pending.player))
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
                if let Some(answer) = e087_cpu_end_answer(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = e026_cpu_answer(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0 && pending.is_work_phase_rooms() {
                    let PendingKind::BuildRooms { default_sites, .. } = &pending.kind else {
                        return Err("expected room sites".into());
                    };
                    self.game.resolve_pending_and_resume(
                        PendingResolution::WorkPhaseRoomsManual {
                            sites: default_sites.clone(),
                            wood_sites: vec![],
                        },
                    )?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_archway_c080_child(pending) {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::SpendResource {
                            option_index: None,
                        })?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_archway_b128_child(pending) {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::Renovate {
                            confirmed: false,
                        })?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_archway_b063_child(pending) {
                    self.game.resolve_pending_and_resume(
                        PendingResolution::BeforeWorkerExchange { take: false },
                    )?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_archway_b091_child(pending) {
                    self.game
                        .resolve_pending_and_resume(PendingResolution::PlowFields {
                            site_indices: vec![],
                        })?;
                    continue;
                }
                if pending.player != 0 && crate::returning_home::is_archway_offer(pending) {
                    let choice = cpu_d051_archway_choice(&self.game, pending)?;
                    self.game.resolve_pending_and_resume(choice)?;
                    continue;
                }
                if pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::AfterImprovementPrintedCostGain { source_card, .. }
                            if source_card == "E146"
                    )
                {
                    let answer = pending
                        .headless_default_resolution()
                        .ok_or("missing E146 printed-cost default")?;
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = b167_cpu_default(pending)
                    .or_else(|| e106_cpu_default(pending))
                    .or_else(|| e148_cpu_default(pending))
                {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::AfterTurnRetrainingSwapOffer { .. }
                    )
                {
                    self.game.resolve_pending_and_resume(
                        PendingResolution::AfterTurnRetrainingSwapOffer { option: None },
                    )?;
                    continue;
                }
                if let Some(answer) = e167_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = cpu_after_bake_bread_exchange_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = cpu_a048_exchange_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
                    )
                {
                    self.game.resolve_pending_and_resume(
                        PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail: None },
                    )?;
                    continue;
                }
                if let Some(answer) = cpu_before_bake_bread_exchange_default(pending)
                    .or_else(|| cpu_c060_before_bake_default(pending))
                    .or_else(|| cpu_typed_bake_default(&self.game, pending))
                {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = cpu_c112_exchange_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0
                    && matches!(&pending.kind, PendingKind::C152PuppeteerInterrupt { .. })
                {
                    self.game.resolve_pending_and_resume(
                        PendingResolution::C152PuppeteerInterrupt { detail: None },
                    )?;
                    continue;
                }
                if pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::AfterCraftImprovementPlayOccupation { .. }
                    )
                {
                    self.game.resolve_pending_and_resume(
                        PendingResolution::AfterCraftImprovementPlayOccupation { detail: None },
                    )?;
                    continue;
                }
                if pending.player != 0 && crate::round_boundary::is_c125_night_placement(pending) {
                    self.game.resolve_pending_and_resume(
                        PendingResolution::BeforeWorkPhaseWorkerPlacement { space: None },
                    )?;
                    continue;
                }
                if let Some(answer) = pending.cpu_renovation_owner_choice_default() {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = c167_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = d149_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a159_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a132_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a154_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a158_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a156_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a150_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if pending.player != 0 && pending.is_a150_stagehand_child() {
                    // A CPU owner never accepts a branch through the CPU
                    // defaults above, so this only drains a child opened by
                    // an explicit resolution; settle it with the engine's
                    // own one-shot default.
                    let answer = pending
                        .headless_default_resolution()
                        .ok_or("missing A150 child default")?;
                    self.game.resolve_pending_and_resume(answer)?;
                    continue;
                }
                if let Some(answer) = a128_cpu_default(pending) {
                    self.game.resolve_pending_and_resume(answer)?;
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
                if pending.player != 0 && crate::returning_home::is_straw_hat_offer(pending) {
                    let choice = pending
                        .headless_default_resolution()
                        .ok_or("missing E010 default")?;
                    self.game.resolve_pending_and_resume(choice)?;
                    continue;
                }
                if pending.player != 0
                    && (crate::returning_home::is_d102_return_stable_offer(pending)
                        || crate::returning_home::is_d102_minor_child(pending))
                {
                    let choice = pending
                        .headless_default_resolution()
                        .ok_or("missing D102 default")?;
                    self.game.resolve_pending_and_resume(choice)?;
                    continue;
                }
                if pending.player != 0 && crate::round_boundary::opening_offer(pending).is_some() {
                    let choice = pending
                        .headless_default_resolution()
                        .ok_or("missing round opening default")?;
                    self.game.resolve_pending_and_resume(choice)?;
                    continue;
                }
                if pending.player != 0
                    && matches!(
                        &pending.kind,
                        PendingKind::Custom { source_card, payload }
                            if source_card == "C103"
                                && payload.get("type").and_then(Value::as_str)
                                    == Some("c103_round_start_exchange")
                    )
                {
                    let choice = pending
                        .headless_default_resolution()
                        .ok_or("missing C103 exchange default")?;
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

    /// Resolve the Web-only optional harvest SpendResource offers (C054 in the
    /// pre-feeding harvest stage, C041 after the feeding phase). The engine
    /// executes these plan-driven from `FeedingPlan::spend_choices`; the Web
    /// presents the printed exchange as a decision and applies the chosen
    /// option to the live state immediately.
    fn harvest_spend_offer_resolved(
        &self,
    ) -> Option<(String, Vec<crate::cards::ResolvedSpendOption>, bool)> {
        let (card_id, trigger, quote) = match &self.pending {
            Some(PendingHarvest::Feeding(action)) => {
                let (preview, _, _) = action.feeding_preview_with_receipts(&self.game).ok()?;
                (
                    "C054",
                    crate::cards::SpendResourceTrigger::HarvestFieldPhase,
                    preview.players.first()?.clone(),
                )
            }
            Some(PendingHarvest::Breeding(action, feeding)) => {
                let preview = action.preview(&self.game, Some(feeding)).ok()?;
                (
                    "C041",
                    crate::cards::SpendResourceTrigger::HarvestAfterFeeding,
                    preview.players.first()?.clone(),
                )
            }
            Some(PendingHarvest::CubeCutter(stage)) if stage.phase() == Some("breeding") => (
                "C041",
                crate::cards::SpendResourceTrigger::HarvestAfterFeeding,
                stage.staged.public.players.first()?.clone(),
            ),
            _ => return None,
        };
        let owner = &quote;
        let played_by_work = self.game.public.active_player == 0
            && match &self.pending {
                Some(PendingHarvest::Feeding(action))
                | Some(PendingHarvest::Breeding(action, _)) => action.plays_minor_card(card_id),
                Some(PendingHarvest::CubeCutter(stage)) => stage.work.plays_minor_card(card_id),
                _ => false,
            };
        if owner.c108_next_harvest_skip.armed
            || (!owner.played_cards.iter().any(|id| id.as_str() == card_id) && !played_by_work)
        {
            return None;
        }
        let round = self.game.public.round;
        if self
            .harvest_spend_done
            .iter()
            .any(|(done_card, done_round)| done_card.as_str() == card_id && *done_round == round)
        {
            return None;
        }
        let definition = self.game.card_set.definition(card_id)?;
        for effect in &definition.effects {
            let crate::cards::CardEffect::SpendResource {
                trigger: effect_trigger,
                options,
                optional,
            } = effect
            else {
                continue;
            };
            if *effect_trigger != trigger {
                continue;
            }
            let resolved: Vec<_> = options
                .iter()
                .map(|option| option.resolve(&quote, None))
                .filter(|option| option.is_affordable(&quote))
                .collect();
            if resolved.is_empty() {
                return None;
            }
            return Some((card_id.to_string(), resolved, *optional));
        }
        None
    }

    fn harvest_spend_offer(&self) -> Option<Value> {
        let (card_id, options, optional) = self.harvest_spend_offer_resolved()?;
        Some(json!({
            "type": "spend_resource",
            "player": 0,
            "source_card": card_id,
            "decision_id": harvest_spend_decision_id(self.game.public.round),
            "options": options,
            "optional": optional,
        }))
    }

    /// C064 穀物蒸留酒製造所's optional round-start choice is recorded ahead
    /// of the round (the round-start dispatcher cannot pause). Offer the
    /// upcoming round's pay/skip decision while the owner can still answer.
    fn c064_plan_offer(&self) -> Option<Value> {
        if self.pending.is_some()
            || self.game.pending().is_some()
            || self.game.public.finished
            || !self.human_turn()
        {
            return None;
        }
        let player = self.game.public.players.first()?;
        if !player.played_cards.iter().any(|id| id == "C064") {
            return None;
        }
        let next_round = self.game.public.round.checked_add(1)?;
        if next_round > 14 {
            return None;
        }
        if player
            .round_start_plans
            .plans_by_card_and_round
            .get("C064")
            .is_some_and(|rounds| rounds.contains_key(&next_round))
        {
            return None;
        }
        Some(json!({
            "type": "c064_plan",
            "decision_id": next_round,
            "round": next_round,
            "cost_good": "grain",
            "cost_amount": 1,
            "food_per_space": 1,
            "rounds": 4,
            "can_pay": player.supply.get(Good::Grain) >= 1,
        }))
    }

    pub fn view(&self) -> Value {
        let human_turn = self.human_turn();
        let decision = match &self.pending {
            Some(PendingHarvest::PaidPlow(offer))=>offer.view(),
            Some(PendingHarvest::MushroomSequence(stage)) => stage.view(),
            Some(PendingHarvest::A073Sow { id, source_card, .. }) => {
                id.map(|id| a073_view(id, source_card))
            }
            Some(PendingHarvest::PostWorkSequence { game, offer_id, .. }) => offer_id.and_then(|id| post_work_sequence_offer(game, id)),
            Some(PendingHarvest::WaresSalesmanHarvest { offer, id, .. }) => Some(json!({
                "type":"wares_salesman","source_card":"E144","decision_id":id,
                "converter":offer.context["converter"],"options":offer.wares_salesman_options()
            })),
            Some(PendingHarvest::CubeCutter(stage)) if CubeCutterHarvest::is_offer(&stage.staged) =>
                stage.id.map(|id| {
                    let source = stage.staged.pending().and_then(|pending| match &pending.kind {
                        PendingKind::HarvestDecisionWindow(window) => {
                            Some(window.offer.card_id.clone())
                        }
                        _ => None,
                    }).or_else(|| stage.staged.pending()
                        .and_then(crate::returning_home::night_school_field_bonus)
                        .map(str::to_owned))
                        .unwrap_or_else(|| "C098".to_owned());
                    let e112_fields = self.cube_cutter_e112_fields(stage).unwrap_or_default();
                    let b165_fields = self.cube_cutter_b165_fields(stage).unwrap_or_default();
                    let mut view = json!({"type":"cube_cutter","player":0,"source_card":source,"decision_id":id});
                    if !e112_fields.is_empty() {
                        view["e112_fields"] = json!(e112_fields);
                    }
                    if !b165_fields.is_empty() {
                        view["b165_fields"] = json!(b165_fields);
                    }
                    view
                }),
            // These Night-School stages already have a complete harvest UI.
            // Do not project the engine's backing continuation as an
            // unsupported decision ahead of the feeding/breeding editor.
            Some(PendingHarvest::Feeding(HarvestWork::NightSchool(_)))
            | Some(PendingHarvest::Breeding(HarvestWork::NightSchool(_), _)) => None,
            Some(PendingHarvest::Feeding(HarvestWork::B165GrainFields { work, .. }))
                if matches!(work.as_ref(), HarvestWork::NightSchool(_)) =>
            {
                None
            }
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
            Some(PendingHarvest::BreedingBuy {
                card_id,
                cost,
                gain_good,
                gain_amount,
                answer: None,
                id,
                ..
            }) => Some(json!({
                "type": "breeding_optional_buy",
                "player": 0,
                "source_card": card_id,
                "decision_id": id,
                "cost_good": "food",
                "cost_amount": cost,
                "gain_good": gain_good,
                "gain_amount": gain_amount,
            })),
            Some(PendingHarvest::BreedingBuy { answer: Some(_), .. }) => None,
            Some(PendingHarvest::OccupationPurchase {
                decision_id,
                action,
                card_id,
                ..
            }) => {
                if card_id == "C085" {
                    Some(json!({
                        "type": "c085_housing",
                        "player": 0,
                        "source_card": "C085",
                        "decision_id": decision_id,
                        "cost_good": "grain",
                        "cost_amount": 1,
                        "food_amount": 2,
                    }))
                } else {
                    let player = &self.game.public.players[0];
                    let occupations = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            self.game
                                .card_set
                                .definition(id)
                                .is_some_and(|card| card.kind == crate::cards::CardKind::Occupation)
                        })
                        .count();
                    let fee = match action.space {
                        Space::Lessons => u32::from(occupations > 0),
                        Space::ExtraLessons => {
                            if self.game.config.players == 3 || occupations >= 2 {
                                2
                            } else {
                                1
                            }
                        }
                        _ => 0,
                    };
                    let food = player.supply.food.saturating_sub(fee);
                    Some(json!({
                        "type": "b113_purchase",
                        "player": 0,
                        "source_card": "B113",
                        "decision_id": decision_id,
                        "options": [
                            {"index": 0, "label": "小麦1を得る（食料1を払う）", "affordable": food >= 1},
                            {"index": 1, "label": "野菜1を得る（食料3を払う）", "affordable": food >= 3},
                        ],
                    }))
                }
            }
            // An opponent's unplayed Elder is a private hand decision.
            // Do not publish even an unsupported-decision notice for it.
            _ if self.game.pending().is_some_and(|pending| {
                pending.player != 0 && matches!(&pending.kind,
                    PendingKind::RoundSpace { round: 1, entries }
                        if !entries.is_empty() && entries.iter().all(|entry| entry.card_id == "E096"))
            }) => None,
            _ => self.game.pending().map(|pending| match &pending.kind {
                PendingKind::GrantedAction {
                    source_card,
                    action: crate::turn_flow_ops::GrantedActionKind::PlayMinorImprovement,
                    ..
                } if pending.player == 0 && source_card == "B131" => {
                    b131_minor_offer(&self.game, pending, pending.id)
                        .unwrap_or(json!({"type":"unsupported"}))
                }
                PendingKind::RoundSpace { .. } if d069_offer(&self.game).is_some() => {
                    let (id, entry, cost, can_buy) = d069_offer(&self.game).unwrap();
                    json!({"type":"d069_purchase","decision_id":id,"entry":entry,"cost":cost,"can_buy":can_buy})
                }
                PendingKind::RoundSpace { .. } if a096_entry(pending).is_some() => {
                    let entry = a096_entry(pending).unwrap();
                    a096_view(&self.game, entry, pending.id)
                }
                PendingKind::RoundSpace { .. } if e152_entry(pending).is_some() => {
                    let entry = e152_entry(pending).unwrap();
                    let options: Vec<_> = e152_options(&self.game, entry)
                        .into_iter()
                        .map(|(label, _)| label)
                        .collect();
                    let mut view = json!({"type":"e152_minor","decision_id":pending.id,"options":options});
                    let baking = c140_round_space_baking_hints(&self.game, entry);
                    if !baking.is_empty() {
                        view["c140_baking_sources"] = json!(baking);
                    }
                    view
                },
                PendingKind::RoundSpace { .. } if e096_entry(pending).is_some() => {
                    json!({"type":"e096_free_play","decision_id":pending.id,"player":0,"source_card":"E096"})
                },
                PendingKind::RoundSpace { .. } if b097_entry(pending).is_some() => {
                    let entry = b097_entry(pending).unwrap();
                    let options: Vec<_> = b097_options(&self.game, entry)
                        .into_iter()
                        .map(|(label, _)| label)
                        .collect();
                    let mut view = json!({"type":"b097_play","decision_id":pending.id,"options":options});
                    let baking = c140_round_space_baking_hints(&self.game, entry);
                    if !baking.is_empty() {
                        view["c140_baking_sources"] = json!(baking);
                    }
                    view
                },
                PendingKind::RoundSpace { .. } if b093_entry(pending).is_some() => {
                    let entry = b093_entry(pending).unwrap_or(0);
                    let mut options = Vec::new();
                    if let PendingKind::RoundSpace { entries, .. } = &pending.kind {
                        if let Some(crate::model::RoundSpaceAction::ChooseAction { options: granted }) =
                            &entries.get(entry).and_then(|entry| entry.action.as_ref())
                        {
                            if granted.contains(&crate::model::RoundSpaceGrantedAction::Sow) {
                                options.push("sow");
                            }
                            if granted.contains(&crate::model::RoundSpaceGrantedAction::Fence) {
                                options.push("fence");
                            }
                        }
                    }
                    json!({
                        "type": "b093_round_action",
                        "decision_id": pending.id,
                        "source_card": "B093",
                        "player": 0,
                        "options": options,
                        "fence_hints": Game::fence_hints_for_payer(&self.game.public.players[0]),
                    })
                }
                PendingKind::RoundSpace { .. }
                    if round_space_minor_entry(pending, "B096").is_some() =>
                {
                    let entry = round_space_minor_entry(pending, "B096").unwrap_or(0);
                    let options: Vec<_> = a096_options(&self.game, entry)
                        .into_iter()
                        .map(|(label, _)| label)
                        .collect();
                    json!({
                        "type": "round_space_minor",
                        "decision_id": pending.id,
                        "source_card": "B096",
                        "options": options,
                    })
                },
                PendingKind::Custom { source_card, payload }
                    if source_card == "C056" && payload["type"] == "c056_stable_cost_choice" =>
                {
                    json!({
                        "type": "c056_stable_cost_choice",
                        "decision_id": pending.id,
                        "player": pending.player,
                        "source_card": source_card,
                        "can_clay": payload["can_clay"],
                        "can_wood": payload["can_wood"],
                    })
                },
                PendingKind::Custom { source_card, payload }
                    if payload["type"] == "before_worker_gain_or_exchange" =>
                {
                    json!({
                        "type": "before_worker_gain_or_exchange",
                        "decision_id": pending.id,
                        "player": pending.player,
                        "source_card": source_card,
                        "gain_good": payload["gain_good"],
                        "gain_amount": payload["gain_amount"],
                        "give_good": payload["give_good"],
                        "receive_good": payload["receive_good"],
                        "max_exchanges": payload["max_exchanges"],
                    })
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
                PendingKind::RoundSpace { .. } if paid_round_plow_offer(&self.game).is_some() => {
                    let offer = paid_round_plow_offer(&self.game).unwrap();
                    match offer.source {
                        PaidRoundPlowSource::D091 => json!({"type":"d091_plow","decision_id":offer.id,"cost":offer.cost,"cells":offer.cells,"stables":d091_stable_offers(&self.game)}),
                        PaidRoundPlowSource::A090 => json!({"type":"d091_plow","decision_id":offer.id,"source_card":"A090","card_name":"鋤職人","cost":offer.cost,"cells":offer.cells,"stables":[]}),
                    }
                },
                PendingKind::RoundSpace { .. } if !d091_stable_offers(&self.game).is_empty() => {
                    json!({"type":"d091_stable","decision_id":pending.id,"stables":d091_stable_offers(&self.game)})
                },
                PendingKind::RoundSpace { .. } if b014_offer(&self.game).is_some() => {
                    let (id, entry) = b014_offer(&self.game).unwrap();
                    let cells = b014_room_cells(&self.game, entry);
                    json!({"type":"b014_room","decision_id":id,"entry":entry,"cells":cells})
                },
                PendingKind::RoundSpace { .. } if b014_discard_offer(&self.game).is_some() => {
                    let (id, entry) = b014_discard_offer(&self.game).unwrap();
                    json!({"type":"b014_discard","decision_id":id,"entry":entry})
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
                PendingKind::RenovationExchange { source_card, give, give_amount, receive, receive_amount, bonus_points } if pending.player == 0 && matches!(&pending.continuation, crate::pending::Continuation::FreeRenovation { .. }) => json!({"type":"a037_renovation_exchange","player":0,"decision_id":pending.id,"source_card":source_card,"give":give,"give_amount":give_amount,"receive":receive,"receive_amount":receive_amount,"bonus_points":bonus_points}),
                PendingKind::PlaceResourcePairsOnCard { .. } | PendingKind::ClaimPlacedResourcePair { .. } => {
                    c146_offer(pending, pending.id).unwrap_or(Value::Null)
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
                PendingKind::AfterCraftImprovementPlayOccupation { .. } =>
                    a131_offer(&self.game,pending,pending.id).unwrap_or(Value::Null),
                PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. } =>
                    after_worker_occupation_offer(&self.game,pending,pending.id).unwrap_or(Value::Null),
                PendingKind::C152PuppeteerInterrupt { .. } =>
                    c152_offer(&self.game,pending,pending.id).unwrap_or(Value::Null),
                PendingKind::PlaceTriggeredReservedStable { .. }
                    if e148_place_triggered_offer(pending, pending.id).is_some() =>
                {
                    e148_place_triggered_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if a156_buyer_offer(pending, pending.id).is_some() => {
                    a156_buyer_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if is_a158_web_offer(pending) => {
                    a158_culinary_artist_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::AfterImprovementPrintedCostGain { .. } if pending.player == 0 => {
                    e146_offer(pending, pending.id)
                        .unwrap_or_else(|| json!({"type":"unsupported"}))
                }
                PendingKind::BuildStable { .. }
                    if build_stable_offer(pending, pending.id).is_some() =>
                {
                    build_stable_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::ReserveStablesOnActionSpaces { .. }
                    if e148_reserve_stables_offer(pending, pending.id).is_some() =>
                {
                    e148_reserve_stables_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if decisions::c060_payload(pending).is_some() => {
                    c060_before_bake_offer(pending).unwrap_or_else(|| json!({"type":"unsupported"}))
                }
                PendingKind::Custom { .. } if pending.player == 0 && pending.is_c138_day_laborer_offer() => {
                    c138_offer(pending, pending.id).unwrap_or_else(|| json!({"type":"unsupported"}))
                }
                PendingKind::Custom { .. }
                    if pending.player == 0 && pending.is_b087_build_or_renovate_offer() =>
                {
                    b087_offer(pending, pending.id).unwrap_or_else(|| json!({"type":"unsupported"}))
                }
                PendingKind::Custom { .. } if pending.player == 0 && pending.is_e082_exchange_offer() => {
                    e082_offer(pending, pending.id).unwrap_or_else(|| json!({"type":"unsupported"}))
                }
                PendingKind::Custom { .. } if e167_offer(pending, pending.id).is_some() => {
                    e167_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if e106_offer(pending, pending.id).is_some() => {
                    e106_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if b167_offer(pending, pending.id).is_some() => {
                    b167_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if d093_offer(pending, pending.id).is_some() => {
                    d093_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::PlowFields {
                    source_card,
                    valid_sites,
                    amount,
                    cost,
                    ..
                } if pending.player == 0
                    // The Archway returning-home B091 child keeps its native
                    // archway_b091_plow view below; this arm serves the
                    // ordinary (non-Archway) optional-plow choices.
                    && !crate::returning_home::is_archway_b091_child(pending)
                    && matches!(source_card.as_str(), "A091" | "B091" | "D001" | "D020" | "D090" | "E019" | "E128" | "E004") =>
                {
                    json!({
                        "type": "farmland_plow",
                        "decision_id": pending.id,
                        "source_card": source_card,
                        "valid_sites": valid_sites,
                        "amount": amount,
                        "cost": cost,
                    })
                }
                PendingKind::Custom { .. } if a092_offer(pending, pending.id).is_some() => {
                    a092_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if a076_offer(pending, pending.id).is_some() => {
                    a076_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. }
                    if c103_round_start_exchange_offer(pending, pending.id).is_some() =>
                {
                    c103_round_start_exchange_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if b085_center_stable_offer(pending, pending.id).is_some() => {
                    b085_center_stable_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if after_worker_optional_offer(pending, pending.id).is_some() => {
                    d125_purchase_offer(
                        pending, pending.id, Some(self.game.public.players[0].supply.get(Good::Food))
                    ).or_else(|| after_worker_optional_offer(pending, pending.id)).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if e053_boar_spear_offer(pending, pending.id).is_some() => {
                    e053_boar_spear_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if e103_wolf_take_offer(pending, pending.id).is_some() => {
                    e103_wolf_take_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if c142_bundle_offer(pending, pending.id).is_some() => {
                    c142_bundle_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if b152_junior_artist_offer(pending, pending.id).is_some() => {
                    b152_junior_artist_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if b150_move_offer_view(pending, pending.id).is_some() => {
                    b150_move_offer_view(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if a137_take_other_accumulation_offer(pending, pending.id).is_some() => {
                    a137_take_other_accumulation_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if a147_animal_purchase_offer(&self.game, pending.id).is_some() => {
                    a147_animal_purchase_offer(&self.game, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if a027_oven_offer(pending, pending.id).is_some() => {
                    a027_oven_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. }
                    if b003_moonshine_view(pending, pending.id).is_some() =>
                {
                    b003_moonshine_view(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if b009_choice_view(pending, pending.id).is_some() => {
                    b009_choice_view(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if d092_growth_offer(pending, pending.id).is_some() => {
                    d092_growth_offer(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if animal_teacher_offer(&self.game, pending.id).is_some() => {
                    animal_teacher_offer(&self.game, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if c167_offer(&self.game, pending, pending.id).is_some() =>
                    c167_offer(&self.game, pending, pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. }
                    if d149_offer(&self.game, pending, pending.id).is_some() =>
                {
                    d149_offer(&self.game, pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::Custom { .. } if c153_offer(pending, pending.id).is_some() =>
                    c153_offer(pending, pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. } if d161_offer(pending, pending.id).is_some() =>
                    d161_offer(pending, pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. } if a159_offer(pending,pending.id).is_some() =>
                    a159_offer(pending,pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. } if a150_offer(pending,pending.id).is_some() =>
                    a150_offer(pending,pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. } if a128_offer(pending,pending.id).is_some() =>
                    a128_offer(pending,pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. } if a132_offer(pending,pending.id).is_some() =>
                    a132_offer(pending,pending.id).unwrap_or(Value::Null),
                PendingKind::Custom { .. } if a154_paymaster_offer(pending,pending.id).is_some() =>
                    a154_paymaster_offer(pending,pending.id).unwrap_or(Value::Null),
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
                    let cancel_play = matches!(
                        &pending.kind,
                        PendingKind::Custom { payload, .. } if payload["a152_decline_cancels_play"] == true
                    );
                    json!({"type":"night_school_paper_maker", "decision_id":pending.id,
                        "decline_cancels_play":cancel_play})
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_night_school_offer(pending) =>
                {
                    json!({
                        "type": "night_school",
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
                    if pending.player == 0 && crate::returning_home::is_apiary_sow_offer(pending) =>
                {
                    json!({
                        "type": "apiary_sow",
                        "decision_id": pending.id,
                        "options": crate::returning_home::apiary_sow_offer_options(pending),
                    })
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_curator_offer(pending) =>
                {
                    json!({"type":"curator", "decision_id":pending.id})
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_ale_benches_offer(pending) =>
                {
                    json!({"type":"ale_benches", "decision_id":pending.id})
                },
                PendingKind::Custom { .. }
                    if pending.player == 0
                        && crate::returning_home::is_d102_return_stable_offer(pending) =>
                {
                    // D102 厩の見本作り: expose the frozen empty-stable cells so
                    // a client can answer choose_option(index) / decline.
                    let cells: Vec<usize> = pending.context["effect"]["op"]["options"]
                        .as_array()
                        .map(|options| {
                            options
                                .iter()
                                .filter_map(|option| {
                                    option["extra_action"]["cell"].as_u64().and_then(|cell| {
                                        usize::try_from(cell).ok()
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({
                        "type": "return_stable_for_minor",
                        "decision_id": pending.id,
                        "cells": cells,
                    })
                },
                PendingKind::MajorOrMinorImprovementAction { options, declinable, .. }
                    if pending.player == 0 && crate::returning_home::is_d102_minor_child(pending) =>
                {
                    let minor_options = options
                        .iter()
                        .enumerate()
                        .filter_map(|(index, option)| match option {
                            crate::pending::MajorOrMinorOption::Minor { card_id, cost } => {
                                Some(json!({"index": index, "card_id": card_id, "cost": cost}))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    json!({
                        "type": "d102_minor_improvement",
                        "decision_id": pending.id,
                        "options": minor_options,
                        "declinable": declinable,
                    })
                },
                PendingKind::MajorOrMinorImprovementAction { .. } if pending.player == 0 => {
                    major_or_minor_improvement_view(pending, pending.id)
                        .unwrap_or(json!({"type": "unsupported"}))
                }
                PendingKind::Custom { source_card, .. }
                    if matches!(
                        source_card.as_str(),
                        "E102" | "E088" | "C143" | "B070" | "B081" | "B089" | "B114" | "E162" | "E126" | "B135"
                    ) && pending.player == 0 =>
                {
                    use crate::round_boundary::{opening_offer, RoundBoundaryOfferKind};
                    match opening_offer(pending).map(|offer| offer.kind) {
                        Some(RoundBoundaryOfferKind::FenceMaster { options }) => {
                            fence_master_view(&self.game, pending.id, &options)
                        }
                        Some(RoundBoundaryOfferKind::AcquirerPurchase { cost, options }) => json!({
                            "type":"acquirer_purchase", "player":0, "source_card":"E102",
                            "decision_id":pending.id, "cost":cost, "options":options
                        }),
                        Some(RoundBoundaryOfferKind::OptionalExchange { give, receive })
                            if source_card == "C143" =>
                        {
                            json!({
                                "type":"c143_round_purchase", "player":0, "source_card":"C143",
                                "decision_id":pending.id, "give":give, "receive":receive,
                            })
                        }
                        Some(RoundBoundaryOfferKind::OptionalExchange { give, receive }) => json!({
                            "type":"b070_crop_purchase", "player":0, "source_card":source_card,
                            "decision_id":pending.id, "give":give, "receive":receive,
                        }),
                        Some(RoundBoundaryOfferKind::AccumulationTake { options }) => json!({
                            "type":"b081_accumulation_take", "player":0, "source_card":source_card,
                            "decision_id":pending.id, "options":options,
                        }),
                        Some(RoundBoundaryOfferKind::StoneHouseStable { cells, wood_cost }) => json!({
                            "type":"b089_stable_build", "player":0, "source_card":source_card,
                            "decision_id":pending.id, "wood_cost":wood_cost, "cells":cells,
                        }),
                        Some(RoundBoundaryOfferKind::Entrepreneur) => json!({
                            "type":"e162_entrepreneur", "player":0, "source_card":"E162",
                            "decision_id":pending.id,
                            "can_deposit":self.game.public.players[0].supply.food > 0,
                            "can_discard":crate::round_boundary::entrepreneur_food(&self.game, 0) > 0,
                            "goods":crate::round_boundary::entrepreneur_missing_goods(&self.game.public.players[0]),
                        }),
                        Some(RoundBoundaryOfferKind::NutritionExpert { animals }) => json!({
                            "type":"b135_nutrition_expert", "player":0, "source_card":"B135",
                            "decision_id":pending.id, "animals":animals,
                        }),
                        Some(RoundBoundaryOfferKind::ResourceChoice { options }) => {
                            let choices: Vec<Value> = options
                                .iter()
                                .enumerate()
                                .map(|(index, bundle)| {
                                    let (good, amount) = if bundle.grain > 0 {
                                        ("grain", bundle.grain)
                                    } else if bundle.vegetable > 0 {
                                        ("vegetable", bundle.vegetable)
                                    } else if bundle.food > 0 {
                                        ("food", bundle.food)
                                    } else if bundle.wood > 0 {
                                        ("wood", bundle.wood)
                                    } else if bundle.clay > 0 {
                                        ("clay", bundle.clay)
                                    } else if bundle.reed > 0 {
                                        ("reed", bundle.reed)
                                    } else {
                                        ("stone", bundle.stone)
                                    };
                                    json!({"index":index, "good":good, "amount":amount})
                                })
                                .collect();
                            json!({
                                "type":if source_card == "E126" { "e126_resource_choice" } else { "b114_resource_choice" },
                                "player":0, "source_card":source_card,
                                "decision_id":pending.id, "options":choices,
                            })
                        }
                        _ => json!({"type":"unsupported"}),
                    }
                },
                PendingKind::Custom { source_card, .. }
                    if source_card == "E097" && pending.player == 0 =>
                {
                    e097_web_offer(&self.game, pending, pending.id).unwrap_or(json!({"type":"unsupported"}))
                },
                PendingKind::BeforeWorkerExchange {source_card,pay_good,pay_amount,gain_good,gain_amount,..}
                    if pending.player==0 && crate::returning_home::is_archway_b063_child(pending) =>
                {
                    json!({"type":"archway_b063_exchange","source_card":source_card,"decision_id":pending.id,
                        "pay_good":pay_good,"pay_amount":pay_amount,"gain_good":gain_good,"gain_amount":gain_amount})
                }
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
                PendingKind::WorkPhaseEndOptionalAction { .. }
                    if crate::cards::per_card_generated::e087::is_offer(pending) =>
                    e087_end_offer(&self.game, pending).unwrap_or(Value::Null),
                _ if crate::cards::per_card_generated::e087::is_order_offer(pending) =>
                    e087_end_offer(&self.game, pending).unwrap_or(Value::Null),
                PendingKind::WorkPhaseEndSowOffer { .. }
                    if pending.player == 0 && crate::e026_sundial::is_offer(pending) =>
                    e026_sow_view(&self.game, pending).unwrap_or(Value::Null),
                PendingKind::BuildRooms { .. }
                    if a150_rooms_offer(&self.game, pending, pending.id).is_some() =>
                {
                    a150_rooms_offer(&self.game, pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::BuildRooms {
                    source_card,
                    valid_sites,
                    default_sites,
                    reed_discount_per_room,
                    trigger_space,
                } if pending.is_work_phase_rooms() => json!({
                    "type": "build_rooms", "player": pending.player, "decision_id": pending.id,
                    "source_card": source_card, "valid_sites": valid_sites,
                    "default_sites": default_sites, "trigger_space": trigger_space,
                    "payment": crate::engine::room_quote(
                        &self.game.public.players[pending.player],
                        *reed_discount_per_room,
                        &self.game.card_set,
                    ),
                    "reed_discount_per_room": reed_discount_per_room,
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
                PendingKind::NightLoot { .. }
                    if pending.player == 0
                        && e005_night_loot_view(pending, pending.id).is_some() =>
                {
                    e005_night_loot_view(pending, pending.id)
                        .unwrap_or_else(|| json!({"type": "unsupported"}))
                }
                PendingKind::NightLoot { source_card, .. }
                    if source_card == "E005" && pending.player != 0 =>
                {
                    // Another seat's E005 choice is never shown to the human.
                    Value::Null
                }
                PendingKind::PlowFields {source_card,valid_sites,amount,cost,..}
                    if pending.player==0 && crate::returning_home::is_archway_b091_child(pending) =>
                {
                    json!({"type":"archway_b091_plow","decision_id":pending.id,"source_card":source_card,
                        "valid_sites":valid_sites,"amount":amount,"cost":cost})
                }
                PendingKind::Custom { .. }
                    if pending.player == 0 && crate::returning_home::is_archway_offer(pending) =>
                {
                    json!({"type":"d051_archway","source_card":"D051","player":0,
                        "decision_id":pending.id,"options":d051_archway_web_options(&self.game,pending),
                        "build_hints":d051_archway_build_hints(&self.game,pending),
                        "fence_hints":d051_archway_fence_hints(&self.game,pending),
                        "redevelopment_hints":d051_archway_redevelopment_hints(&self.game,pending),
                        "sow_available":d051_archway_sow_available(&self.game,pending),
                        "bake_available":d051_archway_bake_available(&self.game,pending),
                        "sow_and_bake_available":d051_archway_sow_and_bake_available(&self.game,pending),
                        "animal_markets":d051_archway_animal_markets(&self.game,pending)})
                }
                PendingKind::Custom { .. }
                    if pending.player == 0 && pending.is_d159_reed_seller_offer() =>
                {
                    json!({"type":"d159_sale","source_card":"D159","player":0,
                        "decision_id":pending.id,"phase":pending.context["phase"],
                        "owner":pending.context["owner"],"volunteers":pending.context["volunteers"]})
                }
                PendingKind::Custom { .. }
                    if pending.player == 0 && pending.asset_value_options().is_some() =>
                {
                    json!({"type":"asset_value_purchase", "decision_id":pending.id,
                        "options":pending.asset_value_options()})
                },
                PendingKind::HarvestDecisionWindow(_)
                    if pending.player == 0 && pending.c071_sow_options().is_some() =>
                {
                    let fields: Vec<_> = self.game.public.players[0].card_fields.iter().enumerate()
                        .flat_map(|(index,field)| field.slots.iter().enumerate().map(move |(slot,_)| {
                            json!({"cell":crate::engine::card_field_sow_cell(index,slot),
                                "card_id":field.spec.card_id,"slot":slot})
                        })).collect();
                    json!({"type":"c071_breeding_sow","player":0,"source_card":"C071",
                        "decision_id":pending.id,"options":pending.c071_sow_options(),"card_field_sites":fields})
                }
                PendingKind::HarvestDecisionWindow(_)
                    if pending.player == 0 && pending.d115_sow_offer().is_some() =>
                {
                    let (max_fields, options) =
                        pending.d115_sow_offer().expect("checked above");
                    let fields: Vec<_> = self.game.public.players[0].card_fields.iter().enumerate()
                        .flat_map(|(index,field)| field.slots.iter().enumerate().map(move |(slot,_)| {
                            json!({"cell":crate::engine::card_field_sow_cell(index,slot),
                                "card_id":field.spec.card_id,"slot":slot})
                        })).collect();
                    json!({"type":"d115_breeding_sow","player":0,"source_card":"D115",
                        "decision_id":pending.id,"max_fields":max_fields,"options":options,"card_field_sites":fields})
                }
                PendingKind::HarvestDecisionWindow(payload)
                    if pending.player == 0
                        && payload.offer.card_id == "D129"
                        && payload.offer.stage == HarvestSubStage::FieldPhase =>
                {
                    json!({
                        "type": "d129_harvest_offer",
                        "player": 0,
                        "source_card": "D129",
                        "decision_id": pending.id,
                        "follow_up_choices": payload.follow_up_choices,
                        "valid_room_sites": payload.valid_room_sites,
                        "valid_stable_sites": payload.valid_stable_sites,
                    })
                }
                PendingKind::HarvestDecisionWindow(payload)
                    if pending.player == 0
                        && payload.offer.card_id == "C113"
                        && payload.offer.stage == HarvestSubStage::PostHarvestPurchase =>
                {
                    json!({"type":"c113_after_harvest_purchase","player":0,
                        "source_card":"C113","decision_id":pending.id})
                }
                PendingKind::HarvestDecisionWindow(payload)
                    if pending.player == 0
                        && crate::round_boundary::is_breeding_optional_buy_offer(pending) =>
                {
                    let rule = crate::harvest::harvest_index_for_round(self.game.public.round)
                        .and_then(|idx| {
                            crate::harvest::breeding_optional_buy_rule(
                                &self.game.card_set,
                                &payload.offer.card_id,
                            )
                            .map(|(costs, gain_good, gain_amount)| {
                                (costs[idx], gain_good, gain_amount)
                            })
                        });
                    match rule {
                        Some((cost, gain_good, gain_amount)) => json!({
                            "type": "breeding_optional_buy",
                            "player": 0,
                            "source_card": &payload.offer.card_id,
                            "decision_id": pending.id,
                            "cost_good": "food",
                            "cost_amount": cost,
                            "gain_good": gain_good,
                            "gain_amount": gain_amount,
                        }),
                        None => json!({"type": "unsupported"}),
                    }
                }
                PendingKind::HarvestDecisionWindow(payload)
                    if pending.player == 0
                        && payload.offer.card_id == "E027"
                        && payload.offer.stage == HarvestSubStage::PostHarvestPurchase =>
                {
                    json!({"type":"e027_after_harvest_food_deposit","player":0,
                        "source_card":"E027","decision_id":pending.id})
                }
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
                PendingKind::Renovate { .. } | PendingKind::RenovationPayment { .. }
                    if pending.player==0 && crate::returning_home::is_archway_b128_child(pending) =>
                {
                    let ordinary = !matches!(
                        &pending.kind,
                        PendingKind::RenovationPayment { ordinary: false, .. }
                    );
                    let wood = matches!(&pending.kind, PendingKind::RenovationPayment { .. });
                    json!({"type":"archway_b128_renovation","decision_id":pending.id,
                        "source_card":"B128","ordinary":ordinary,"wood":wood})
                }
                PendingKind::SpendResource { source_card, options, .. }
                    if pending.player==0 && crate::returning_home::is_archway_c080_child(pending) =>
                {
                    json!({"type":"archway_c080_purchase","decision_id":pending.id,"source_card":source_card,"options":options})
                }
                PendingKind::SpendResource {
                    source_card,
                    options,
                    optional,
                } => json!({
                    "type": "spend_resource",
                    "decision_id": pending.id,
                    "player": pending.player,
                    "source_card": source_card,
                    "options": options,
                    "optional": optional,
                }),
                PendingKind::ChooseGain {
                    source_card,
                    options,
                } if pending.player == 0
                    && matches!(source_card.as_str(), "A086" | "B156" | "E022") =>
                {
                    json!({
                        "type": "choose_gain",
                        "decision_id": pending.id,
                        "player": pending.player,
                        "source_card": source_card,
                        "options": options,
                    })
                }
                PendingKind::ChooseGain {
                    source_card,
                    options,
                } if pending.player == 0
                    && matches!(source_card.as_str(), "E122" | "E163")
                    && !crate::baking_capability::oven_cottar_pending(pending)
                    && !(source_card == "E122"
                        && crate::on_play_real_actions::shelter_preceding_cottar(
                            &self.game,
                            pending,
                        )) =>
                {
                    json!({
                        "type": "choose_gain",
                        "decision_id": pending.id,
                        "player": pending.player,
                        "source_card": source_card,
                        "options": options,
                    })
                }
                PendingKind::ChooseAnimalPlacement {animal,amount,source_card} if
                    c147_animal_options(&self.game,pending).is_some() =>
                {
                    json!({"type":"c147_animal_placement","decision_id":pending.id,
                        "source_card":source_card,"animal":animal,"amount":amount,
                        "options":c147_animal_options(&self.game,pending).unwrap_or_default()})
                }
                PendingKind::ChooseAnimalDouble { .. }
                    if pending.player == 0 && livestock_double_options(pending).is_some() =>
                {
                    livestock_double_view(pending, pending.id).unwrap_or(Value::Null)
                }
                PendingKind::BeforeWorkPhaseWorkerPlacement {source_card,options}
                    if pending.player==0 && crate::round_boundary::is_c125_night_placement(pending) =>
                    json!({"type":"c125_night_placement","decision_id":pending.id,"source_card":source_card,"options":options}),
                _ if b027_workshop_view(pending, pending.id).is_some() =>
                    b027_workshop_view(pending, pending.id).unwrap_or(Value::Null),
                _ if pending.player == 0 && pending.is_c015_market_placement() => c015_market_view(&self.game, pending, pending.id, false),
                _ if c015_fences(pending, 0) => c015_view(&self.game, pending.id, false),
                PendingKind::AfterWorkerPlaceStoneBuildFences { .. } if nail_basket_fences(pending, 0) =>
                    nail_basket_view(&self.game, pending.id, false),
                _ if c016_fences(pending, 0) => c016_view(&self.game, pending.id, false),
                _ if a150_fences_pending(pending, 0) => {
                    a150_fences_view(&self.game, pending.id, false)
                }
                _ if e130_discounted_pending(pending, 0) => e130_discounted_view(
                    &self.game,
                    pending,
                    pending.id,
                    false,
                )
                .unwrap_or(Value::Null),
                _ if b015_pasture_pending(pending, 0) =>
                    b015_pasture_view(&self.game, pending, pending.id, false).unwrap_or(Value::Null),
                _ if after_bake_bread_exchange_pending(pending, 0) =>
                    after_bake_bread_exchange_view(pending, pending.id, false)
                        .unwrap_or(Value::Null),
                PendingKind::AfterWoodDepositThresholdExchange { .. } => {
                    a048_view(pending, pending.id, false).unwrap_or(Value::Null)
                }
                _ if before_bake_bread_exchange_pending(pending, 0) => {
                    before_bake_bread_exchange_view(pending, pending.id, false)
                        .unwrap_or(Value::Null)
                }
                _ if d027_swap_view(pending, pending.id).is_some() =>
                    d027_swap_view(pending, pending.id).unwrap_or(Value::Null),
                _ if c112_exchange_pending(pending, 0) => {
                    c112_exchange_view(pending, pending.id, false).unwrap_or(Value::Null)
                }
                _ if b026_fences(pending, 0) => b026_view(&self.game, pending.id),
                PendingKind::Custom { .. } if pending.is_c022_offer() => {
                    c022_first_person_offer(pending, pending.id).unwrap_or(Value::Null)
                },
                PendingKind::Custom { .. }
                    if pending.player == 0 && pending.is_c003_offer() =>
                {
                    json!({
                        "type": "c003_extra_placement",
                        "decision_id": pending.id,
                        "source_card": "C003",
                        "player": 0,
                    })
                },
                PendingKind::SowOneField { options, .. } if pending.player == 0 => json!({
                    "type": "sow_one_field",
                    "player": 0,
                    "decision_id": pending.id,
                    "options": options,
                }),
                PendingKind::A111RoomBuildRoundFood {
                    source_card,
                    trigger_round,
                    good,
                    amount,
                    rounds,
                } if pending.player == 0 => json!({
                    "type": "a111_round_food",
                    "player": 0,
                    "decision_id": pending.id,
                    "source_card": source_card,
                    "trigger_round": trigger_round,
                    "good": good,
                    "amount": amount,
                    "rounds": rounds,
                }),
            PendingKind::BakeBread { source_card, .. }
                if pending.player == 0 && source_card == "B108" =>
            {
                b108_bake_view(&self.game, pending, pending.id)
            }
            PendingKind::BakeBread { source_card, .. }
                if pending.player == 0 && source_card == "C107" =>
            {
                json!({
                    "type": "c107_bake_bread",
                    "player": 0,
                    "decision_id": pending.id,
                    "source_card": source_card,
                })
            }
            _ if a073_sow(pending, 0) => {
                let source_card = match &pending.kind {
                    PendingKind::GrantedAction { source_card, .. } => source_card.as_str(),
                    _ => "A073",
                };
                a073_view(pending.id, source_card)
            }
                PendingKind::Renovate { .. } | PendingKind::RenovationPayment { .. } => {
                    renovate_offer_view(&self.game, pending, pending.id)
                        .unwrap_or_else(|| json!({"type":"unsupported"}))
                }
                _ if crate::returning_home::is_returning_home_decision(pending) =>
                    returning_home_decision_view(&self.game, pending).unwrap_or_else(|| json!({"type": "unsupported"})),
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
                | PendingHarvest::PlowFields { .. }
                | PendingHarvest::OccupationPurchase { .. },
            ) => Value::Null,
            Some(PendingHarvest::CubeCutter(stage)) => stage.phase().map_or(Value::Null, |phase| {
                let mut view = json!({
                    "phase":phase,"preview":&stage.staged.public,"decision_id":stage.id,
                });
                if !stage.b165_fields.is_empty() {
                    view["b165_fields"] = json!(stage.b165_fields);
                }
                if phase == "breeding"
                    && stage.staged.pending().is_some_and(|pending| {
                        matches!(&pending.continuation,
                        crate::pending::Continuation::HarvestReplan(replan)
                        if replan.e058_skips_breeding(0))
                    })
                {
                    view["e058_skipped"] = json!(true);
                }
                view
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
                let owner = &projected.public.players[0];
                let e073_fields = if projected.card_set.definition("E073").is_some()
                    && owner.played_cards.iter().any(|id| id == "E073")
                    && !owner.c108_next_harvest_skip.armed
                {
                    crate::harvest::e073_planted_fields(owner)
                } else {
                    Vec::new()
                };
                let e058_available = projected.card_set.definition("E058").is_some()
                    && owner.played_cards.iter().any(|id| id == "E058")
                    && !owner.c108_next_harvest_skip.armed;
                let e110_deposit_available = projected.card_set.definition("E110").is_some()
                    && owner.played_cards.iter().any(|id| id == "E110")
                    && !owner.c108_next_harvest_skip.armed
                    && owner.supply.wood >= 1;
                let pre_harvest = projected.public.clone();
                let preview = if action.b165_fields().is_empty() {
                    projected
                        .project_harvest_after_preparation(None)
                        .expect("validated harvest")
                } else {
                    let mut plans = vec![FeedingPlan::default(); self.game.config.players];
                    if let Some(plan) = plans.first_mut() {
                        plan.b165_grain_fields = action.b165_fields().to_vec();
                    }
                    projected
                        .apply_before_harvest_plans(&plans)
                        .expect("validated B165");
                    projected
                        .harvest_fields_for_preview_with_plan(&plans)
                        .expect("validated harvest");
                    projected.public
                };
                let mut view = json!({
                    "phase": "feeding",
                    "preview": &preview,
                });
                if !e112_fields.is_empty() {
                    view["e112_fields"] = json!(e112_fields);
                }
                if !e073_fields.is_empty() {
                    view["e073_fields"] = json!(e073_fields);
                }
                if e058_available {
                    view["e058_skip_available"] = json!(true);
                }
                if e110_deposit_available {
                    view["e110_deposit_available"] = json!(true);
                }
                if !action.b165_fields().is_empty() {
                    view["b165_fields"] = json!(action.b165_fields());
                }
                let owner_before = &pre_harvest.players[0];
                if owner_before.played_cards.iter().any(|id| id == "D070")
                    && owner_before.supply.grain >= 1
                {
                    let fields: Vec<usize> = owner_before
                        .farm
                        .iter()
                        .enumerate()
                        .filter_map(|(cell, slot)| match slot.tile {
                            crate::model::Tile::Field {
                                crop: Some(crate::model::Crop::Vegetable),
                                remaining,
                            } if remaining > 0 => Some(cell),
                            _ => None,
                        })
                        .collect();
                    if !fields.is_empty() {
                        view["d070_fields"] = json!(fields);
                    }
                }
                if owner_before.played_cards.iter().any(|id| id == "D072") {
                    let max =
                        crate::field_crop_batch3_ops::count_unfenced_stables(&owner_before.farm);
                    let fields: Vec<usize> = owner_before
                        .farm
                        .iter()
                        .enumerate()
                        .filter_map(|(cell, slot)| match slot.tile {
                            crate::model::Tile::Field {
                                crop: Some(_),
                                remaining,
                            } if remaining > 0 => Some(cell),
                            _ => None,
                        })
                        .collect();
                    if max > 0 && !fields.is_empty() {
                        view["d072_fields"] = json!(fields);
                        view["d072_max"] = json!(max);
                    }
                }
                if owner_before.played_cards.iter().any(|id| id == "D071") {
                    let fields: Vec<usize> = preview
                        .players
                        .first()
                        .map(|player| {
                            player
                                .farm
                                .iter()
                                .enumerate()
                                .filter_map(|(cell, slot)| match slot.tile {
                                    crate::model::Tile::Field {
                                        crop: Some(_),
                                        remaining: 1,
                                    } => Some(cell),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    if !fields.is_empty() {
                        view["d071_fields"] = json!(fields);
                    }
                }
                view
            }
            Some(PendingHarvest::Breeding(action, feeding)) => json!({
                "phase": "breeding",
                "preview": action.preview(&self.game, Some(feeding)).expect("validated plans"),
                "e058_skipped": feeding.first().is_some_and(|plan| plan.e058_skip_field_and_breeding),
            }),
            Some(PendingHarvest::BreedingBuy { work, feeding, .. }) => json!({
                "phase": "breeding",
                "preview": work.preview(&self.game, Some(feeding)).expect("validated plans"),
            }),
        };
        let decision = match decision {
            None => self
                .harvest_spend_offer()
                .or_else(|| self.c064_plan_offer()),
            other => other,
        };
        let straw_hat_owner = self.game.pending().is_some_and(|pending| {
            pending.player == 0 && crate::returning_home::is_straw_hat_offer(pending)
        });
        let straw_hat_quote = straw_hat_owner.then(|| {
            let mut quote = self.game.search_clone();
            quote.public.active_player = 0;
            quote
        });
        let hint_game = straw_hat_quote.as_ref().unwrap_or(&self.game);
        let detail_hints = if human_turn || straw_hat_owner {
            let mut map = serde_json::Map::new();
            let spaces = if straw_hat_owner {
                crate::returning_home::straw_hat_free_spaces(hint_game, 0)
            } else {
                hint_game.available_spaces()
            };
            for space in spaces {
                if let Ok(Value::String(key)) = serde_json::to_value(space) {
                    let hints = hint_game.detail_hints(space);
                    if let Ok(mut value) = serde_json::to_value(&hints) {
                        let player = &self.game.public.players[0];
                        let set = &self.game.card_set;
                        if space == Space::Collector {
                            if let Some(space_state) =
                                self.game.public.card_action_spaces.get("C104")
                            {
                                if let crate::card_action_space_ops::CardSpaceEffect::Collector {
                                    uses,
                                } = space_state.effect
                                {
                                    let goods = [
                                        "wood",
                                        "clay",
                                        "reed",
                                        "stone",
                                        "food",
                                        "grain",
                                        "vegetable",
                                        "sheep",
                                        "boar",
                                        "cattle",
                                    ];
                                    let mut options = Vec::new();
                                    for index in 0.. {
                                        let Ok(mask) =
                                            crate::cards::per_card_generated::c104::selection(
                                                uses, index,
                                            )
                                        else {
                                            break;
                                        };
                                        let picked: Vec<&str> = goods
                                            .iter()
                                            .enumerate()
                                            .filter(|(bit, _)| mask & (1u16 << bit) != 0)
                                            .map(|(_, name)| *name)
                                            .collect();
                                        options.push(json!(picked));
                                    }
                                    value["uses"] = json!(uses);
                                    value["required"] =
                                        json!(if uses < 4 { 6 + u32::from(uses) } else { 0 });
                                    value["options"] = json!(options);
                                }
                            }
                        }
                        if !straw_hat_owner && hint_game.offers_swagman(0, space) {
                            let build = hint_game.detail_hints(Space::FarmExpansion);
                            if !build.room_cells.is_empty() || !build.stable_cells.is_empty() {
                                value["swagman"] = json!(true);
                                // The second space may already be occupied; its ordinary
                                // construction aids are still needed for the A129 option.
                                if space == Space::GrainSeeds {
                                    value["room_cells"] = json!(build.room_cells);
                                    value["stable_cells"] = json!(build.stable_cells);
                                }
                            }
                        }
                        let quote = match space {
                            Space::FarmExpansion => crate::engine::room_quote(player, 0, set),
                            Space::GrainSeeds if value["swagman"] == true => {
                                crate::engine::room_quote(player, 0, set)
                            }
                            Space::HouseRedevelopment | Space::FarmRedevelopment => {
                                crate::engine::renovation_quote(player, set)
                            }
                            _ => None,
                        };
                        if let Some(quote) = quote {
                            value["payment"] = json!(quote);
                        }
                        if space == Space::FarmExpansion
                            || (space == Space::GrainSeeds && value["swagman"] == true)
                        {
                            if let Some(supports) = crate::engine::clay_supports_room_quote(
                                player,
                                Some(self.game.public.round),
                            ) {
                                value["clay_supports"] = json!(supports);
                            }
                        }
                        if matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment) {
                            value["renovation_payments"] =
                                json!(hint_game.worker_renovation_quotes(space));
                        }
                        if let Some(wood) = self.wood_expert_hints(space) {
                            value["wood_expert"] = wood;
                        }
                        if space == Space::MeetingPlace && !hints.improvements.is_empty() {
                            value["d131_payments"] =
                                json!(self.d131_meeting_place_payments(&hints.improvements));
                        }
                        if matches!(
                            space,
                            Space::MeetingPlace
                                | Space::MajorImprovement
                                | Space::HouseRedevelopment
                        ) {
                            let baking = c140_work_baking_hints(&self.game, space);
                            if !baking.is_empty() {
                                value["c140_substitute_bake_bread"] = json!(true);
                                value["c140_baking_sources"] = json!(baking);
                            }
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
            // D024 is a turn declaration, not a resource exchange.
            // The engine owns all eligibility and remaining-worker checks.
            if let Some(action) = self.game.legal_anytime_actions(0).into_iter().find(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "D024")
            }) {
                hints["d024_simultaneous"] = json!(action);
            }
            let exchanges: Vec<_> = self
                .game
                .legal_anytime_actions(0)
                .into_iter()
                .filter(|action| {
                    let FreeAction::CardAnytime {
                        card_id,
                        effect_index,
                        payload,
                    } = action
                    else {
                        return false;
                    };
                    match payload {
                        crate::engine::AnytimePayload::RateMix(_)
                        | crate::engine::AnytimePayload::FarmAnimalExchange(_)
                        | crate::engine::AnytimePayload::FieldGrainToVegetable { .. }
                        | crate::engine::AnytimePayload::FieldVegetableDiscard { .. }
                        | crate::engine::AnytimePayload::CardFieldVegetableDiscard { .. } => true,
                        crate::engine::AnytimePayload::BuildStables { .. } => card_id == "C094",
                        crate::engine::AnytimePayload::FarmCells(_) => self
                            .game
                            .card_set
                            .definition(card_id)
                            .and_then(|card| card.effects.get(usize::from(*effect_index)))
                            .is_some_and(|effect| {
                                matches!(
                                    effect,
                                    crate::cards::CardEffect::Anytime(spec)
                                        if matches!(
                                            spec.action,
                                            crate::cards::AnytimeActionKind::BuildRoomWithoutPerson { .. }
                                                | crate::cards::AnytimeActionKind::GrantBuildRoomWithoutPerson { .. }
                                        )
                                )
                            }),
                        crate::engine::AnytimePayload::Quantity(_) => self
                            .game
                            .card_set
                            .definition(card_id)
                            .and_then(|card| card.effects.get(usize::from(*effect_index)))
                            .is_some_and(|effect| {
                                matches!(
                                    effect,
                                    crate::cards::CardEffect::Anytime(spec)
                                        if matches!(
                                            spec.action,
                                            crate::cards::AnytimeActionKind::Exchange { .. }
                                                | crate::cards::AnytimeActionKind::ExchangeWithPoints { .. }
                                        )
                                )
                            }),
                        crate::engine::AnytimePayload::Simple
                        | crate::engine::AnytimePayload::PlaceGoodOnCard { .. } => self
                            .game
                            .card_set
                            .definition(card_id)
                            .and_then(|card| card.effects.get(usize::from(*effect_index)))
                            .is_some_and(|effect| {
                                matches!(
                                    effect,
                                    crate::cards::CardEffect::Anytime(spec)
                                        if matches!(
                                            spec.action,
                                            crate::cards::AnytimeActionKind::TakeTopFromCardStack { .. }
                                                | crate::cards::AnytimeActionKind::TakeCardCounterToSupply { .. }
                                                | crate::cards::AnytimeActionKind::GrantCardCounterForSow { .. }
                                                | crate::cards::AnytimeActionKind::FarmExchange(_)
                                                | crate::cards::AnytimeActionKind::PlaceUniqueGoodOnCardForGain { .. }
                                        )
                                )
                            }),
                        _ => false,
                    }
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
            let c018_actions: Vec<_> = self
                .game
                .legal_anytime_actions(0)
                .into_iter()
                .filter(|action| {
                    matches!(
                        action,
                        FreeAction::CardAnytime {
                            card_id,
                            payload: crate::engine::AnytimePayload::FieldClearAndPlow { .. },
                            ..
                        } if card_id == "C018"
                    )
                })
                .collect();
            if !c018_actions.is_empty() {
                hints["c018_clear_field_and_plow"] = json!(c018_actions);
            }
            let future_round_placements: Vec<_> = self
                .game
                .legal_anytime_actions(0)
                .into_iter()
                .filter(|action| {
                    matches!(
                        action,
                        FreeAction::CardAnytime { card_id, .. }
                            if matches!(
                                card_id.as_str(),
                                "B069" | "D046" | "D106" | "C046" | "B157"
                            )
                    )
                })
                .collect();
            if !future_round_placements.is_empty() {
                hints["future_round_placements"] = json!(future_round_placements);
            }
            // E086 already has a canonical, logged free action. Expose
            // precisely one printed deposit for the live human owner; do
            // not change the general anytime/animal accommodation windows.
            if human_player.supply.wood > 0
                && human_player.played_cards.iter().any(|id| id == "E086")
                && human_player.card_animal_holdings.iter().any(|holding| {
                    holding.card_id == "E086"
                        && holding.capacity
                            == crate::card_animal_hold::SlotCapacity::TwoPerWoodOnCard
                })
            {
                hints["e086_place_wood"] = json!(FreeAction::PlaceWoodOnCard {
                    card_id: "E086".to_owned(),
                    quantity: 1,
                });
            }
            if let Some(action) = self.game.legal_anytime_actions(0).into_iter().find(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "B024")
            }) {
                hints["b024_lasso"] = json!(action);
            }
            // D053 passes the current placement turn, not the worker itself.
            // Only expose the engine's existing own-turn, once-per-round offer.
            if let Some(action) = self.game.legal_anytime_actions(0).into_iter().find(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "D053")
            }) {
                hints["d053_skip"] = json!(action);
            }
            // E062's engine offer is the authority for the skip window.
            // The Web sends a typed allocation, never the headless maximum.
            if self.game.can_declare_e062(0) {
                hints["e062_bake_sources"] = json!(crate::baking_capability::owned_baking_sources(
                    &self.game.card_set.definitions,
                    human_player,
                )
                .into_iter()
                .filter_map(|source| source.profile().map(|profile| json!({
                    "source": source,
                    "max_grain": profile.max_grain,
                    "food_per_grain": profile.food_per_grain,
                })))
                .collect::<Vec<_>>());
            }
            let renovation = self.game.legal_anytime_actions(0).into_iter().find(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "E013")
            });
            if let Some(action) = renovation {
                hints["e013_renovation"] = json!(action);
            }
            let trowel = self.game.legal_anytime_actions(0).into_iter().find(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "D013")
            });
            if let Some(action) = trowel {
                hints["d013_renovation"] = json!(action);
            }
            if let Some(action) = self
                .game
                .legal_anytime_actions(0)
                .into_iter()
                .find(|action| {
                    matches!(action, FreeAction::CardAnytime {card_id,effect_index:1,
                    payload:crate::engine::AnytimePayload::Simple} if card_id=="D159")
                })
            {
                hints["d159_sale"] = json!(action);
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
        let feeding_hints_for_owner = |owner: &crate::model::Player| {
            let mut hints = web_feeding_hints(owner, &self.game.card_set);
            let mut choices = Vec::new();
            let mut quote = owner.clone();
            if !owner.c108_next_harvest_skip.armed
                && owner
                    .played_cards
                    .iter()
                    .any(|id| matches!(id.as_str(), "D133" | "D155" | "C110" | "E109"))
            {
                crate::harvest::apply_automatic_feeding_gains(
                    &mut quote,
                    &self.game.card_set.definitions,
                );
                // The live executor traverses the definitions in this order.
                // These options have fixed costs/goods only, so the quote from
                // the automatic gains above is enough to price each one.
                for definition in &self.game.card_set.definitions {
                    if !matches!(definition.id.as_str(), "D133" | "D155" | "C110" | "E109")
                        || !owner.played_cards.contains(&definition.id)
                    {
                        continue;
                    }
                    for effect in &definition.effects {
                        if let crate::cards::CardEffect::SpendResource {
                            trigger:
                                crate::cards::SpendResourceTrigger::HarvestFeeding
                                | crate::cards::SpendResourceTrigger::HarvestFieldPhase,
                            options,
                            optional: true,
                        } = effect
                        {
                            for (index, option) in options.iter().enumerate() {
                                choices.push(json!({
                                    "card_id": definition.id,
                                    "index": index,
                                    "option": option.resolve(&quote, None),
                                }));
                            }
                        }
                    }
                }
            }
            if !choices.is_empty() {
                hints["spend_choices"] = json!(choices);
                hints["spend_supply"] = json!(quote.supply);
            }
            hints
        };
        let feeding_hints = match &self.pending {
            Some(PendingHarvest::CubeCutter(stage)) if stage.phase() == Some("feeding") => {
                let mut hints = feeding_hints_for_owner(&stage.staged.public.players[0]);
                if let Some(pre_field) = stage.work.pre_field_owner(&self.game) {
                    if self.game.card_set.definition("C063").is_some()
                        && pre_field.played_cards.iter().any(|id| id == "C063")
                        && !pre_field.c108_next_harvest_skip.armed
                        && pre_field.supply.grain >= 1
                        && pre_field.farm.iter().any(|cell| {
                            matches!(
                                &cell.tile,
                                crate::model::Tile::Field {
                                    crop: Some(crate::model::Crop::Grain),
                                    remaining
                                } if *remaining > 0
                            )
                        })
                    {
                        hints["c063_brew_available"] = json!(true);
                    }
                }
                hints
            }
            Some(PendingHarvest::Feeding(action)) => {
                let pre_field_owner = action.pre_field_owner(&self.game);
                action
                    .feeding_preview_with_receipts(&self.game)
                    .ok()
                    .map(|(preview, c070_receipt, vegetable_receipt)| {
                        let owner = &preview.players[0];
                        let mut hints = feeding_hints_for_owner(owner);
                        if let Some(pre_field) = pre_field_owner.as_ref() {
                            if let Some(quote) = d113_field_quote(pre_field, &self.game.card_set) {
                                hints["d113_grain_quote"] = quote;
                            }
                            if self.game.card_set.definition("C063").is_some()
                                && pre_field.played_cards.iter().any(|id| id == "C063")
                                && !pre_field.c108_next_harvest_skip.armed
                                && pre_field.supply.grain >= 1
                                && pre_field.farm.iter().any(|cell| {
                                    matches!(
                                        &cell.tile,
                                        crate::model::Tile::Field {
                                            crop: Some(crate::model::Crop::Grain),
                                            remaining
                                        } if *remaining > 0
                                    )
                                })
                            {
                                hints["c063_brew_available"] = json!(true);
                            }
                        }
                        if c070_receipt > 0 {
                            hints["c070_harvested_vegetables"] = json!(c070_receipt);
                        }
                        if self.game.card_set.definition("A059").is_some()
                            && owner.played_cards.iter().any(|id| id == "A059")
                            && !owner.c108_next_harvest_skip.armed
                        {
                            use crate::harvest_conversion_ops::PotatoRidgerDecision;
                            match crate::harvest_conversion_ops::evaluate_a059_potato_ridger(
                                vegetable_receipt,
                                owner.supply.vegetable,
                            ) {
                                PotatoRidgerDecision::Optional { .. } => {
                                    hints["a059_exchange_optional"] = json!(true);
                                }
                                PotatoRidgerDecision::Mandatory { .. } => {
                                    hints["a059_exchange_mandatory"] = json!(true);
                                }
                                PotatoRidgerDecision::NotEligible => {}
                            }
                        }
                        if crate::harvest::a061_winnowing_fan_terms(owner, &self.game.card_set)
                            .is_some()
                        {
                            hints["a061_bake_available"] = json!(true);
                        }
                        // A166's purchase is settled before the field phase,
                        // so quote it against the pre-field owner rather than
                        // the post-harvest preview.
                        if let Some(a166) = pre_field_owner.as_ref().and_then(|owner| {
                            web_a166_cattle_buy_options(owner, &self.game.card_set)
                        }) {
                            hints["a166_cattle_buy_cost"] = a166["cost"].clone();
                            hints["a166_cattle_buy_options"] = a166["options"].clone();
                        }
                        if let Some(owner) = pre_field_owner.as_ref().filter(|owner| {
                            owner.played_cards.iter().any(|id| id == "B165")
                                && !owner.c108_next_harvest_skip.armed
                        }) {
                            let fields: Vec<usize> = owner
                                .farm
                                .iter()
                                .enumerate()
                                .filter(|(_, cell)| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: Some(crate::model::Crop::Grain),
                                            remaining,
                                        } if remaining >= 1
                                    )
                                })
                                .map(|(index, _)| index)
                                .collect();
                            if !fields.is_empty() {
                                hints["b165_grain_fields"] = json!(fields);
                            }
                        }
                        hints
                    })
                    .unwrap_or(Value::Null)
            }
            _ => Value::Null,
        };
        let breeding_hints = match &self.pending {
            _ if harvest["e058_skipped"] == true => Value::Null,
            Some(PendingHarvest::CubeCutter(stage)) if stage.phase() == Some("breeding") => {
                web_breeding_hints(&stage.staged.public.players[0])
            }
            Some(PendingHarvest::Breeding(action, feeding)) => action
                .preview(&self.game, Some(feeding))
                .ok()
                .map(|preview| web_breeding_hints(&preview.players[0]))
                .unwrap_or(Value::Null),
            Some(PendingHarvest::BreedingBuy { work, feeding, .. }) => work
                .preview(&self.game, Some(feeding))
                .ok()
                .map(|preview| web_breeding_hints(&preview.players[0]))
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let mut available = if human_turn {
            self.game.available_spaces()
        } else {
            Vec::new()
        };
        if human_turn {
            // Shared-entry effects (A025 Bassinet, A026 Sleeping Corner,
            // C129, ...) re-open already-used spaces only in `legal_spaces`;
            // keep the action board's `available` list in step with them.
            for space in self.game.legal_spaces() {
                if !available.contains(&space) {
                    available.push(space);
                }
            }
        }
        let mut view = json!(
            {
                "harvest": harvest,
                "decision": decision,
                "hand": &self.game.cards.hands[0],
                "card_definitions": &self.game.card_set.definitions,
                "card_enabled": self.game.card_set.enabled(),
                "public": self.game.public_for_player(0),
                "legal": if human_turn { self.game.legal_spaces() } else { vec![] },
                "available": available,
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
                "last_actions": self.game.log.events.iter().rev().filter(|e| {
                    // A hidden opening decline must not publish the owner's
                    // identity through the abbreviated action history.
                    !(e.player != Some(0)
                        && e.payload["PendingResolution"]["round_space"]["delivery"]["card_id"] == "E096")
                }).take(5).map(|e| json!({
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
        if human_turn {
            let sources = crate::baking_capability::owned_baking_sources(
                &self.game.card_set.definitions,
                &self.game.public.players[0],
            );
            if sources
                .iter()
                .any(|source| matches!(source, crate::baking_capability::BakingSource::Minor(_)))
            {
                view["baking_source_hints"] = json!(sources
                    .into_iter()
                    .filter_map(|source| {
                        source.profile().map(|profile| {
                            json!({
                                "source": source,
                                "max_grain": profile.max_grain,
                                "food_per_grain": profile.food_per_grain,
                            })
                        })
                    })
                    .collect::<Vec<_>>());
            }
        }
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
        if let Some(reason) = self.save_blocker() {
            view["save_blocker"] = json!(reason);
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

    /// C167 uses the same pre-work replay contract as Paper Knife, but the
    /// affected owner can be seat 0 while the final worker belongs to a CPU
    /// seat. The sidecar therefore does not require a human active player.
    fn c167_sidecar(&self) -> Result<Option<Value>, String> {
        let Some(PendingHarvest::PostWorkSequence {
            game,
            action,
            answers,
            offer_id,
        }) = self.pending.as_ref()
        else {
            return Ok(None);
        };
        let Some(decision) = game
            .pending()
            .filter(|pending| c167_offer(game, pending, pending.id).is_some())
        else {
            return Ok(None);
        };
        let offer_id = (*offer_id).ok_or("C167 staged offer has no Web id")?;
        let offer = post_work_sequence_offer(game, offer_id)
            .filter(|offer| offer["type"] == "c167_cattle_buyer")
            .ok_or("C167 staged offer cannot be rendered")?;
        let offer_integrity = c167_offer_integrity(game, offer_id, &offer)?;
        Ok(Some(json!({
            "action":action, "answers":answers, "decision":decision,
            "offer":offer, "offer_id":offer_id, "offer_integrity":offer_integrity,
            "staged_integrity":game.integrity_hash(),
        })))
    }

    fn restore_c167_sidecar(&mut self, value: &Value) -> Result<(), String> {
        if self.game.pending().is_some() || !self.game.will_harvest_after_work() {
            return Err("C167 save does not precede a final harvest worker".into());
        }
        let action: Action =
            serde_json::from_value(value["action"].clone()).map_err(|error| error.to_string())?;
        if action.space != Space::Fencing {
            return Err("C167 save has the wrong triggering action".into());
        }
        let offer_id = value["offer_id"]
            .as_u64()
            .ok_or("C167 save has no valid offer id")?;
        let answers: Vec<PendingResolution> =
            serde_json::from_value(value["answers"].clone()).map_err(|error| error.to_string())?;
        if answers.len() > crate::model::DEFAULT_EVENT_BUDGET as usize {
            return Err("invalid C167 answer count".into());
        }
        let mut staged = self.game.clone();
        staged.apply_with_decisions(action.clone())?;
        for answer in &answers {
            // Replay only the recorded prefix. Each answer must belong to the
            // same post-work action and be an exact CPU default or a supported
            // human choice. Do not resolve the live C167 offer while looking
            // for it below; an unsupported human prefix must fail closed.
            let post_work_prefix = staged.pending().is_some_and(|pending| {
                !(pending.player == 0 && c167_offer(&staged, pending, pending.id).is_some())
                    && matches!(
                        &pending.continuation,
                        crate::pending::Continuation::PostWork { completion, .. }
                            if completion.action.space == action.space
                    )
                    && (optional_tail_cpu_default(pending).as_ref() == Some(answer)
                        || c167_d083_prefix_default(&staged, pending).as_ref() == Some(answer))
            });
            if !post_work_prefix {
                return Err("C167 save crosses an unrelated decision".into());
            }
            preview_resume_post_work_sequence(&mut staged, action.space, answer.clone())?;
        }
        let pending = staged
            .pending()
            .filter(|pending| {
                pending.player == 0 && c167_offer(&staged, pending, pending.id).is_some()
            })
            .ok_or("C167 save has no live owner choice")?;
        let reconstructed_offer = post_work_sequence_offer(&staged, offer_id)
            .filter(|offer| offer["type"] == "c167_cattle_buyer")
            .ok_or("C167 saved offer has the wrong type")?;
        let expected_offer_integrity =
            c167_offer_integrity(&staged, offer_id, &reconstructed_offer)?;
        if reconstructed_offer != value["offer"]
            || reconstructed_offer["decision_id"].as_u64() != Some(offer_id)
            || value["offer_integrity"].as_str() != Some(expected_offer_integrity.as_str())
            || serde_json::to_value(pending).map_err(|error| error.to_string())?
                != value["decision"]
            || value["staged_integrity"].as_str() != Some(staged.integrity_hash().as_str())
        {
            return Err("C167 saved decision differs from replay".into());
        }
        self.pending = Some(PendingHarvest::PostWorkSequence {
            game: Box::new(staged),
            action,
            answers,
            offer_id: Some(offer_id),
        });
        Ok(())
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
        if game.pending().is_some_and(|p| {
            crate::paper_knife::web_offer(p).is_some()
                || c167_offer(game, p, p.id).is_some()
        })) {
            return None;
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| e130_discounted_pending(p, 0)))
        {
            return Some(
                "やり手の割引進歩の選択と収穫を確定するか、手を取り消してから保存してください",
            );
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| c016_fences(p, 0) || b015_pasture_pending(p, 0) || nail_basket_fences(p, 0)))
        {
            return Some("畑の柵の選択と収穫を確定するか、手を取り消してから保存してください");
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| c112_exchange_pending(p, 0)))
        {
            return Some(
                "脱穀者の交換選択と収穫を確定するか、手を取り消してから保存してください。",
            );
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| before_bake_bread_exchange_pending(p, 0)))
        {
            return Some(
                "パン焼き前の交換選択と収穫を確定するか、手を取り消してから保存してください。",
            );
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| after_bake_bread_exchange_pending(p, 0)))
        {
            return Some(
                "パン焼き後の交換選択と収穫を確定するか、手を取り消してから保存してください。",
            );
        }
        if matches!(&self.pending, Some(PendingHarvest::PostWorkSequence { game, .. })
            if game.pending().is_some_and(|p| a048_exchange_pending(p, 0)))
        {
            return Some(
                "削り馬の交換選択と収穫を確定するか、手を取り消してから保存してください。",
            );
        }
        if matches!(self.pending, Some(PendingHarvest::A073Sow { .. })) {
            return Some("農業用肥料の選択と収穫を確定してから保存してください。");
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
            return Some("カードの選択と収穫を確定するか、手を取り消してから保存してください。");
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
            Some(OwnerPlowSource::FieldWatchman) => {
                return Some("畑番の選択を確定してから保存してください。");
            }
            Some(OwnerPlowSource::PlowHero) => {
                return Some("耕作の英雄の選択を確定してから保存してください。");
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
        let game: Value = self.game.save_value()?;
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
        if let Some(sidecar) = self.c167_sidecar()? {
            save["c167"] = sidecar;
            // The engine save is deliberately pre-work while this choice is
            // staged. Remember that fact so removing the sidecar cannot turn
            // a staged C167 save into an ordinary pre-work save on restore.
            save["session"]["c167_staged"] = json!(true);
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
        // Reuses the engine's own validator: version/config/card-set metadata,
        // the initial state snapshot and every event hash are re-checked.
        let game =
            Game::load_value(game).map_err(|error| format!("保存データが不正です: {error}"))?;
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
        self.harvest_spend_done.clear();
        self.harvest_spend_choices.clear();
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
        let c167_staged = match save
            .get("session")
            .and_then(|session| session.get("c167_staged"))
        {
            Some(value) => value.as_bool().ok_or("invalid C167 staged marker")?,
            None => false,
        };
        if c167_staged && save.get("c167").is_none() {
            return Err("C167 staged save is missing its sidecar".into());
        }
        if save.get("paper_knife").is_some() && save.get("c167").is_some() {
            return Err("save contains conflicting staged decision sidecars".into());
        }
        self.pending = None;
        if let Some(sidecar) = save.get("paper_knife") {
            self.restore_paper_knife_sidecar(sidecar)?;
        } else if let Some(sidecar) = save.get("c167") {
            self.restore_c167_sidecar(sidecar)?;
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
            harvest_spend_done: Vec::new(),
            harvest_spend_choices: Vec::new(),
        };
        next.advance_cpu()?;
        *self = next;
        Ok(())
    }
    /// C085 ねぐら作り: the optional 1 grain + 2 food housing payment can be
    /// offered after the printed cost and Lessons fee are payable.
    fn c085_occupation_purchase_available(&self, space: Space) -> bool {
        let player = &self.game.public.players[0];
        if !matches!(
            player.house,
            crate::model::House::Clay | crate::model::House::Stone
        ) || player.supply.get(Good::Grain) < 1
        {
            return false;
        }
        let occupations = player
            .played_cards
            .iter()
            .filter(|id| {
                self.game
                    .card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        let fee = match space {
            Space::Lessons => u32::from(occupations > 0),
            Space::ExtraLessons => {
                if self.game.config.players == 3 || occupations >= 2 {
                    2
                } else {
                    1
                }
            }
            _ => 0,
        };
        player.supply.get(Good::Food) >= 2u32.saturating_add(fee)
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
        if input.get("b113_purchase_resolved").and_then(Value::as_bool) != Some(true)
            && matches!(action.space, Space::Lessons | Space::ExtraLessons)
        {
            let occupation_purchase = match &action.detail {
                Detail::PlayOccupation { card_id } if card_id == "B113" => Some("B113"),
                Detail::PlayOccupation { card_id }
                    if card_id == "C085" && self.c085_occupation_purchase_available(space) =>
                {
                    Some("C085")
                }
                _ => None,
            };
            if let Some(card_id) = occupation_purchase {
                let prior = self.game.clone();
                self.pending = Some(PendingHarvest::OccupationPurchase {
                    prior: Box::new(prior),
                    action,
                    card_id: card_id.to_string(),
                    decision_id: Self::next_stage_id(),
                });
                return Ok(());
            }
        }
        let (probe, projection) = self.game.probe_action(&action)?;
        let optional_card_choice = matches!(&probe, Transition::Paused(p)
            if p.player == 0
                && (matches!(&p.kind, PendingKind::ChooseGain { source_card, .. }
                        if matches!(source_card.as_str(), "A086" | "C073" | "E022" | "E122" | "E163" | "B156"))
                    || matches!(&p.kind, PendingKind::SpendResource { source_card, .. }
                        if matches!(source_card.as_str(), "A040" | "E054" | "D039" | "D073" | "D137"))
                    || matches!(&p.kind, PendingKind::BakeBread { source_card, .. }
                        if source_card == "C107")
                    || p.is_e082_exchange_offer()
                    || matches!(&p.kind, PendingKind::Custom { source_card, payload }
                        if (source_card == "C056" && payload["type"] == "c056_stable_cost_choice")
                            || (source_card == "D138"
                                && payload.get("action").and_then(Value::as_str)
                                    == Some("animal_space_leave_one")))));
        if optional_card_choice {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("任意カード効果の選択を再現できません。".into());
                };
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
                self.bind_stage_id();
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|p| {
            p.player == 0
                && (a096_entry(p).is_some()
                    || p.is_a092_adopt_newborn_offer()
                    || matches!(&p.kind, PendingKind::PlowFields { source_card, .. } if matches!(source_card.as_str(), "A091" | "B091" | "D001" | "D090" | "E019" | "E128" | "E004"))
                    || matches!(&p.kind, PendingKind::NightLoot { source_card, .. } if source_card == "E005"))
        }) {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("任意カード効果の選択を再現できません。".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            self.bind_stage_id();
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| p.player == 0 && p.is_b085_center_stable_offer())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("作手の中心の厩の選択を再現できません。".into());
                };
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
                self.bind_stage_id();
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| d092_growth_offer(p, p.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("児童相談員の選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| a027_oven_offer(p, p.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("窯置き場の選択を再現できません。".into());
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
        if projection.pending().is_some_and(|p| {
            b003_moonshine_view(p, p.id).is_some() || b009_choice_view(p, p.id).is_some()
        }) {
            if self.game.will_harvest_after_work() {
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
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| b027_workshop_view(p, p.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("工具箱の工房選択を再現できません。".into());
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
        if self.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D119")
            && matches!(
                space,
                Space::Fencing
                    | Space::FarmExpansion
                    | Space::FarmRedevelopment
                    | Space::HardworkingMan
            )
        {
            let mut staged = self.game.clone();
            if let Transition::Paused(pending) = staged.apply_with_decisions(action.clone())? {
                if pending.player == 0 && is_before_worker_gain_or_exchange_pending(&pending) {
                    if self.game.will_harvest_after_work() {
                        self.pending = Some(PendingHarvest::PostWorkSequence {
                            game: Box::new(staged),
                            action,
                            answers: Vec::new(),
                            offer_id: None,
                        });
                        self.bind_stage_id();
                    } else {
                        self.game = staged;
                    }
                    return Ok(());
                }
            }
        }
        if projection.pending().is_some_and(|p| {
            c138_offer(p, p.id).is_some()
                || b087_offer(p, p.id).is_some()
                || c146_offer(p, p.id).is_some()
                || c153_offer(p, p.id).is_some()
                || d161_offer(p, p.id).is_some()
                || renovate_offer_view(&projection, p, p.id).is_some()
                || after_worker_occupation_offer(&projection, p, p.id).is_some()
        }) {
            if self.game.will_harvest_after_work() {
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
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|p| {
            e106_offer(p, p.id).is_some()
                || b167_offer(p, p.id).is_some()
                || e148_reserve_stables_offer(p, p.id).is_some()
        }) {
            if self.game.will_harvest_after_work() {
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
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| e146_offer(p, p.id).is_some())
        {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("転売人の選択を再現できません。".into());
            };
            if self.game.will_harvest_after_work() {
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
            } else {
                self.game = staged;
            }
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| e167_offer(p, p.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                if !self.stage_e167_final_worker(&action)? {
                    return Err("酪農家の選択を再現できません。".into());
                }
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| d093_offer(p, p.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("人物帰宅の選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| p.player == 0 && livestock_double_options(p).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("家畜の専門家の選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| e130_discounted_pending(p, 0))
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("やり手の割引進歩選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| after_bake_bread_exchange_pending(p, 0))
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("パン焼き後の交換選択を再現できません。".into());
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
        // A048 and the earlier wood-exchange cards share one logged choice
        // sequence. Otherwise either handler can silently consume the other's
        // owner choice before the next UI screen (including before harvest).
        if self.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A048")
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| matches!(id.as_str(), "A108" | "A164"))
        {
            if let Some(stage) = MushroomSequence::stage(&self.game, &action, &probe)? {
                self.pending = Some(PendingHarvest::MushroomSequence(stage));
                return Ok(());
            }
        }
        if projection
            .pending()
            .is_some_and(|p| a048_exchange_pending(p, 0))
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(p) = staged.apply_with_decisions(action.clone())? else {
                    return Err("削り馬の選択を再現できません。".into());
                };
                if !a048_exchange_pending(&p, 0) {
                    return Err("削り馬の選択を再現できません。".into());
                }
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
        if projection.pending().is_some_and(|p| c015_fences(p, 0)) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("猟師の囲いの選択を再現できません".into());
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
        if projection.pending().is_some_and(|p| {
            before_bake_bread_exchange_pending(p, 0) || c112_exchange_pending(p, 0)
        }) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("パン焼き前の交換選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| b015_pasture_pending(p, 0))
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("工作台の牧場選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| nail_basket_fences(p, 0))
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("釘入れかごの選択を再現できません。".into());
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
                    return Err("畑の柵の選択を再現できません".into());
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
        if projection
            .pending()
            .is_some_and(|p| c042_extra_accumulation_offer(&projection, p.id).is_some())
        {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("C042 の追加配置を再現できません".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| place_on_other_and_extra_worker_offer(&projection, p.id).is_some())
        {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("累積スペース効果を再現できません".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if projection.pending().is_some_and(|p| {
            c072_improvement_offer(p, p.id).is_some() || c057_crudite_offer(p, p.id).is_some()
        }) {
            if self.game.will_harvest_after_work() {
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
                self.bind_stage_id();
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|p| {
            after_worker_optional_offer(p, p.id).is_some()
                || c142_bundle_offer(p, p.id).is_some()
                || a137_take_other_accumulation_offer(p, p.id).is_some()
                || a147_animal_purchase_offer(&projection, p.id).is_some()
                || p.is_c003_offer()
                || p.is_c022_offer()
        }) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("任意効果の選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| p.player == 0 && p.is_e053_boar_spear_offer())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("ボアスピアの選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| p.player == 0 && p.is_e103_wolf_offer())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("狼の選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|p| d151_extra_placement_offer(&projection, p.id).is_some())
        {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("D151 の追加配置を再現できません".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| p.player == 0 && Game::e097_work_offer(p))
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("Beneficiary offer did not recur".into());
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
        if projection
            .pending()
            .is_some_and(|p| a131_offer(&projection, p, 0).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("工芸指南の選択を再現できません。".into());
                };
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
            } else {
                let Transition::Paused(_) = self.game.apply_with_decisions(action)? else {
                    return Err("工芸指南の選択を再現できません。".into());
                };
            }
            return Ok(());
        }
        if projection.pending().is_some_and(a167_d074_order) {
            let mut staged = self.game.clone();
            let Transition::Paused(pending) = staged.apply_with_decisions(action.clone())? else {
                return Err("種畜買い付け人の順番を再現できません。".into());
            };
            if !a167_d074_order(&pending) {
                return Err("種畜買い付け人の順番を再現できません。".into());
            }
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if projection
            .pending()
            .is_some_and(|p| c147_animal_options(&projection, p).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("家畜追加の選択を再現できません。".into());
                };
                self.pending = Some(PendingHarvest::PostWorkSequence {
                    game: Box::new(staged),
                    action,
                    answers: Vec::new(),
                    offer_id: None,
                });
            } else {
                let Transition::Paused(_) = self.game.apply_with_decisions(action)? else {
                    return Err("家畜追加の選択を再現できません。".into());
                };
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|p| a073_sow(p, 0)) {
            if self.game.will_harvest_after_work() {
                let source_card = match projection.pending().map(|p| &p.kind) {
                    Some(PendingKind::GrantedAction { source_card, .. }) => source_card.clone(),
                    _ => "A073".to_owned(),
                };
                self.pending = Some(PendingHarvest::A073Sow {
                    action,
                    id: None,
                    source_card,
                });
            } else {
                self.game.apply_with_decisions(action)?;
            }
            return Ok(());
        }
        if projection.pending().is_some_and(|pending| {
            pending.player == 0
                && matches!(
                    &pending.kind,
                    PendingKind::MajorOrMinorImprovementAction { source_card, .. }
                        if source_card == "C096"
                )
        }) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("販売人の進歩選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|pending| d096_improvement_offer(pending, pending.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("家具調達人の進歩選択を再現できません。".into());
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
        if projection
            .pending()
            .is_some_and(|pending| d027_swap_view(pending, pending.id).is_some())
        {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("再教育の交換選択を再現できません。".into());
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
        if projection.pending().is_some_and(|pending| {
            registered_bake_sequence_offer(&projection, pending, 0).is_some()
                || b152_junior_artist_offer(pending, 0).is_some()
                || b150_move_offer_view(pending, 0).is_some()
                || (pending.player == 0 && pending.context.get("c025_before_bake").is_some())
        }) {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("baking grant could not be reproduced".into());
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
                && matches!(
                    &pending.kind,
                    PendingKind::PlowFields { source_card, .. } if source_card == "D020"
                )
        }) {
            if self.game.will_harvest_after_work() {
                let mut staged = self.game.clone();
                let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                    return Err("折り返し鋤の追加耕作を再現できません。".into());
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
        if projection.pending().is_some_and(|pending| {
            pending.player == 0
                && crate::cards::per_card_generated::c080::web_sequence_pending(
                    &projection,
                    pending,
                )
        }) {
            let mut staged = self.game.clone();
            let Transition::Paused(_) = staged.apply_with_decisions(action.clone())? else {
                return Err("C080 choice could not be reproduced".into());
            };
            self.pending = Some(PendingHarvest::PostWorkSequence {
                game: Box::new(staged),
                action,
                answers: Vec::new(),
                offer_id: None,
            });
            return Ok(());
        }
        if let Some(stage) = MushroomSequence::stage(&self.game, &action, &probe)? {
            self.pending = Some(PendingHarvest::MushroomSequence(stage));
            return Ok(());
        }
        if (animal_purchase_work_space(space)
            || matches!(space, Space::Farmland | Space::Cultivation)
            || projection.pending().is_some_and(|pending| {
                pending.player == 0
                    && (matches!(pending.kind, PendingKind::BuildStable { .. })
                        || pending.is_c147_d164_cattle_order()
                        || (is_renovation_work_choice(pending)
                            && (!matches!(
                                pending.kind,
                                PendingKind::AfterRenovationBuildStable { .. }
                            ) || pending.is_b087_nested_renovation_work_choice())))
            }))
            && post_work_sequence_offer(&projection, 0).is_some_and(|value| {
                matches!(
                    value["type"].as_str(),
                    Some(
                        "build_stable"
                            | "build_stable_before_space"
                            | "b166_trigger_order"
                            | "c147_trigger_order"
                            | "a167_trigger_order"
                            | "e013_trigger_order"
                            | "e013_renovation_stable"
                            | "a037_renovation_exchange"
                            | "a168_animal_purchase"
                            | "a168_b063_exchange"
                            | "a168_d092_growth"
                            | "farmland_trigger_order"
                    )
                ) || (value["type"] == "farmland_plow"
                    && matches!(
                        value["source_card"].as_str(),
                        Some("C019" | "D020" | "A018")
                    ))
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
            && matches!(
                action.space,
                Space::HouseRedevelopment | Space::FarmRedevelopment
            )
            && self.game.public.players[0]
                .played_cards
                .iter()
                .any(|card_id| card_id == "D014")
            && projection.pending().is_some_and(|pending| {
                matches!(&pending.kind,
                    PendingKind::BuildRooms { source_card, .. } if source_card == "D014")
            })
        {
            // D014 Hammer Crusher: keep the pre-renovation Build Rooms
            // choice interactive instead of resolving its headless default.
            self.game.apply_with_decisions(action)?;
            Ok(())
        } else if !self.game.will_harvest_after_work()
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
        // Tea House and Sour Dough pass the owner's turn. Ordinary free
        // actions keep their existing behavior; these accepted declarations
        // need the same CPU continuation as a worker placement.
        if matches!(
            input
                .pointer("/action/CardAnytime/card_id")
                .and_then(Value::as_str),
            Some("D053" | "E062")
        ) {
            next.advance_cpu()?;
        }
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
        let (pending, breeding_buy) = match pending {
            PendingHarvest::BreedingBuy {
                work,
                feeding,
                card_id,
                answer,
                ..
            } => (
                PendingHarvest::Breeding(work, feeding),
                Some((card_id, answer)),
            ),
            other => (other, None),
        };
        match pending {
            PendingHarvest::BreedingBuy { .. } => {
                return Err("繁殖フェイズの購入を確定してください。".into())
            }
            PendingHarvest::CubeCutter(mut stage) => {
                stage.check_id(input)?;
                match stage.phase() {
                    Some("feeding") => {
                        if input.get("breeding").is_some() {
                            return Err("先に給餌を確定してください。".into());
                        }
                        let mut plan: FeedingPlan = serde_json::from_value(
                            input.get("feeding").cloned().ok_or("feeding is required")?,
                        )
                        .map_err(|e| e.to_string())?;
                        if plan.b165_grain_fields.is_empty() && !stage.b165_fields.is_empty() {
                            plan.b165_grain_fields = stage.b165_fields.clone();
                        }
                        let mut plans = vec![FeedingPlan::default(); next.game.config.players];
                        plans[0] = plan;
                        for (chosen_card, chosen_index) in &next.harvest_spend_choices {
                            if chosen_card == "C041" {
                                plans[0]
                                    .spend_choices
                                    .insert(chosen_card.clone(), *chosen_index);
                            }
                        }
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
                        let e058_skipped = stage.staged.pending().is_some_and(|pending| {
                            matches!(&pending.continuation,
                                crate::pending::Continuation::HarvestReplan(replan)
                                if replan.e058_skips_breeding(0))
                        });
                        let mut plans: Vec<_> = stage
                            .staged
                            .public
                            .players
                            .iter()
                            .map(BreedingPlan::simple)
                            .collect();
                        // The engine retains its canonical nominal plan for a skipped
                        // owner; no births from that plan are actually applied.
                        if !e058_skipped {
                            plans[0] = choice;
                        }
                        if let Some(pending) = stage.staged.pending_mut() {
                            if let crate::pending::Continuation::HarvestReplan(replan) =
                                &mut pending.continuation
                            {
                                for (chosen_card, chosen_index) in &next.harvest_spend_choices {
                                    if chosen_card == "C041" {
                                        replan.set_spend_choice(0, chosen_card, *chosen_index);
                                    }
                                }
                            }
                        }
                        let transition = stage.staged.resolve_pending_and_resume(
                            PendingResolution::HarvestBreedingPlans { plans },
                        )?;
                        finish_web_followups_keeping_breeding_buy(&mut stage.staged, transition)?;
                        next.game = *stage.staged;
                        next.harvest_spend_choices.clear();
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
            PendingHarvest::OccupationPurchase { .. } => {
                return Err("先に職業の購入選択を確定してください。".into())
            }
            PendingHarvest::Feeding(action) => {
                let mut plan: FeedingPlan = serde_json::from_value(
                    input.get("feeding").cloned().ok_or("feeding is required")?,
                )
                .map_err(|e| e.to_string())?;
                for (chosen_card, chosen_index) in &next.harvest_spend_choices {
                    if chosen_card == "C054" {
                        plan.spend_choices
                            .insert(chosen_card.clone(), *chosen_index);
                    }
                }
                action.apply_b165_fields(&mut plan);
                plan.validate()?;
                let mut plans = vec![FeedingPlan::default(); next.game.config.players];
                plans[0] = plan;
                let preview = action.preview(&next.game, Some(&plans))?;
                let field_bonus_offer = next.has_cube_cutter_rule()
                    || crate::harvest::field_bonus_exchange_rule(&next.game.card_set, "B101")
                        .is_some()
                    || crate::harvest::field_bonus_exchange_rule(&next.game.card_set, "C029")
                        .is_some();
                let human_work = next.game.public.active_player == 0;
                let pre_field_plan_cards = (human_work
                    && (action.plays_minor_card("C054")
                        || action.plays_minor_card("C063")
                        || action.plays_minor_card("E073")
                        || action.plays_minor_card("E058")))
                    || action.pre_field_owner(&next.game).is_some_and(|owner| {
                        owner.played_cards.iter().any(|id| {
                            matches!(id.as_str(), "C054" | "C063" | "E073" | "E110" | "E058")
                        })
                    });
                if field_bonus_offer && pre_field_plan_cards {
                    if let Some(staged) = next.replay_final_work_to_card_offer_with_feeding(
                        &action,
                        Some(plans.clone()),
                    )? {
                        if CubeCutterHarvest::is_offer(&staged) {
                            next.pending = Some(PendingHarvest::CubeCutter(CubeCutterHarvest {
                                staged,
                                work: action,
                                id: None,
                                feeding: Some(plans),
                                b165_fields: Vec::new(),
                            }));
                            next.bind_stage_id();
                            *self = next;
                            return Ok(());
                        }
                    }
                }
                let action = action.into_base();
                let buy_offer = (!plans[0].e058_skip_field_and_breeding)
                    .then(|| breeding_buy_stage_offer(&next.game, &preview))
                    .flatten();
                next.pending = Some(match buy_offer {
                    Some((card_id, cost, gain_good, gain_amount)) => PendingHarvest::BreedingBuy {
                        work: action,
                        feeding: plans,
                        card_id,
                        cost,
                        gain_good,
                        gain_amount,
                        answer: None,
                        id: Self::next_stage_id(),
                    },
                    None => PendingHarvest::Breeding(action, plans),
                });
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
                let e058_skipped = feeding
                    .first()
                    .is_some_and(|plan| plan.e058_skip_field_and_breeding);
                if !e058_skipped {
                    choice.apply(&mut preview.players[0].clone())?;
                }
                // A skipped phase still has a canonical nominal breeding plan in
                // the engine's policy/replay contract. The harvest executor
                // ignores it for this owner; it must not contain UI choices.
                let breeding: Vec<BreedingPlan> = preview
                    .players
                    .iter()
                    .enumerate()
                    .map(|(i, player)| {
                        if i == 0 && !e058_skipped {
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
                        finish_web_followups_keeping_breeding_buy(&mut next.game, transition)?;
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
                    | HarvestWork::Construction { .. }
                    | HarvestWork::B165GrainFields { .. }) => {
                        let first = next.game.apply_with_plans(
                            work.action().clone(),
                            Some(feeding),
                            Some(breeding),
                            &policy,
                        )?;
                        let step = work.answer_cards(&mut next.game, first)?;
                        finish_web_followups_with_breeding_choice(&mut next.game, step, true)?;
                        next.game
                            .pending()
                            .filter(|pending| {
                                pending.player == 0
                                    && crate::round_boundary::is_breeding_optional_buy_offer(
                                        pending,
                                    )
                            })
                            .map_or(Transition::Completed, |pending| {
                                Transition::Paused(Box::new(pending.clone()))
                            })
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
                next.harvest_spend_choices.clear();
                match transition {
                    Transition::Completed => next.advance_cpu()?,
                    Transition::Paused(_)
                        if next.game.pending().is_some_and(|p| {
                            crate::round_boundary::keep_live_web_round_boundary(p)
                                || crate::returning_home::is_ale_benches_offer(p)
                                || crate::returning_home::is_straw_hat_offer(p)
                        }) =>
                    {
                        next.advance_cpu()?
                    }
                    Transition::Paused(_) if !next.game.has_pending() => next.advance_cpu()?,
                    Transition::Paused(_) => {}
                }
            }
        }
        if let Some((card_id, answer)) = breeding_buy {
            if next.pending.is_none() {
                let confirmed = answer.ok_or_else(|| {
                    format!("先に {card_id} の繁殖フェイズの購入を適用するか辞退してください。")
                })?;
                let offer = next.game.pending().filter(|pending| {
                    pending.player == 0
                        && matches!(
                            &pending.kind,
                            PendingKind::HarvestDecisionWindow(payload)
                                if payload.offer.card_id == card_id
                                    && payload.offer.stage
                                        == crate::harvest_window_and_adjacency::HarvestSubStage::BreedingPhase
                        )
                });
                if offer.is_none() {
                    return Err(format!("{card_id} の繁殖フェイズの購入を確認できません。"));
                }
                let choice = if confirmed {
                    crate::harvest_window_and_adjacency::HarvestDecisionChoice::Accept
                } else {
                    crate::harvest_window_and_adjacency::HarvestDecisionChoice::Decline
                };
                let transition = next.game.resolve_pending_and_resume(
                    PendingResolution::HarvestDecisionWindow {
                        choice,
                        chosen_follow_up: None,
                        sites: Vec::new(),
                    },
                )?;
                finish_web_followups(&mut next.game, transition)?;
                finish_cpu_final_bonus(&mut next.game)?;
                next.advance_cpu()?;
            }
        }
        *self = next;
        Ok(())
    }

    /// E073/E110/E058 use the existing early full-plan path. Once submitted,
    /// their pre-field decisions (including declines) are frozen together;
    /// never reopen E112/B165 against that staged receipt.
    fn early_field_plan_frozen(stage: &CubeCutterHarvest) -> bool {
        stage.feeding.is_some()
            && stage.staged.public.players[0]
                .played_cards
                .iter()
                .any(|id| matches!(id.as_str(), "E073" | "E110" | "E058"))
    }

    /// A C098 stage has already projected the fields. For ordinary work,
    /// recompute the pre-field board before accepting an E112 selection.
    fn cube_cutter_e112_fields(&self, stage: &CubeCutterHarvest) -> Result<Vec<usize>, String> {
        if Self::early_field_plan_frozen(stage)
            || !matches!(stage.work, HarvestWork::Ordinary(_))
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

    fn cube_cutter_b165_fields(&self, stage: &CubeCutterHarvest) -> Result<Vec<usize>, String> {
        if Self::early_field_plan_frozen(stage)
            || !CubeCutterHarvest::is_offer(&stage.staged)
            || matches!(stage.work, HarvestWork::NightSchool(_))
        {
            return Ok(Vec::new());
        }
        let mut projected = stage.work.final_work_projection(&self.game)?;
        projected.prepare_pre_harvest()?;
        let owner = &projected.public.players[0];
        if owner.c108_next_harvest_skip.armed
            || !owner.played_cards.iter().any(|id| id == "B165")
            || projected.card_set.definition("B165").is_none()
        {
            return Ok(Vec::new());
        }
        Ok(owner
            .farm
            .iter()
            .enumerate()
            .filter(|(_, cell)| {
                matches!(
                    cell.tile,
                    crate::model::Tile::Field {
                        crop: Some(crate::model::Crop::Grain),
                        remaining,
                    } if remaining >= 1
                )
            })
            .map(|(index, _)| index)
            .collect())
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
                    let feeding = stage.feeding.clone();
                    stage.staged = next
                        .replay_final_work_to_card_offer_with_feeding(&stage.work, feeding)?
                        .filter(|game| CubeCutterHarvest::is_offer(game))
                        .ok_or("サイコロ彫りの選択を再現できません。")?;
                    stage.id = None;
                    next.pending = Some(PendingHarvest::CubeCutter(stage));
                }
            }
            (None, Some(Value::Bool(confirmed))) if CubeCutterHarvest::is_offer(&stage.staged) => {
                let e112_fields: Vec<usize> = match input.get("e112_leave_crop_fields") {
                    Some(raw) => serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?,
                    None => Vec::new(),
                };
                let b165_fields: Vec<usize> = match input.get("b165_grain_fields") {
                    Some(raw) => serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?,
                    None => stage.b165_fields.clone(),
                };
                if Self::early_field_plan_frozen(&stage)
                    && (input.get("e058_skip_field_and_breeding").is_some()
                        || input.get("e110_deposit_wood").is_some()
                        || input.get("e073_full_harvest_field").is_some()
                        || input.get("e112_leave_crop_fields").is_some()
                        || input.get("b165_grain_fields").is_some())
                {
                    return Err("収穫前に確定した畑の指定は変更できません。".into());
                }
                if !e112_fields.is_empty() {
                    let candidates = next.cube_cutter_e112_fields(&stage)?;
                    if e112_fields.iter().any(|field| !candidates.contains(field)) {
                        return Err("小麦を残せる畑を指定してください。".into());
                    }
                }
                if !b165_fields.is_empty() {
                    let candidates = next.cube_cutter_b165_fields(&stage)?;
                    if b165_fields.iter().any(|field| !candidates.contains(field)) {
                        return Err("B165 で小麦を捨てる畑を指定してください。".into());
                    }
                }
                if !e112_fields.is_empty()
                    || !b165_fields.is_empty()
                    || input.get("b165_grain_fields").is_some()
                {
                    let mut feeding = vec![FeedingPlan::default(); next.game.config.players];
                    feeding[0].e112_leave_crop_fields = e112_fields.clone();
                    feeding[0].b165_grain_fields = b165_fields.clone();
                    let plans = if e112_fields.is_empty() && b165_fields.is_empty() {
                        None
                    } else {
                        Some(feeding)
                    };
                    let replayed = next
                        .replay_final_work_to_card_offer_with_feeding(&stage.work, plans)?
                        .filter(|game| CubeCutterHarvest::is_offer(game));
                    if let Some(replayed) = replayed {
                        stage.staged = replayed;
                        stage.b165_fields = b165_fields;
                    } else if !b165_fields.is_empty() {
                        next.pending =
                            Some(PendingHarvest::Feeding(HarvestWork::B165GrainFields {
                                work: Box::new(stage.work),
                                fields: b165_fields,
                            }));
                        *self = next;
                        return Ok(());
                    } else {
                        return Err("収穫前の指定ではサイコロ彫りの選択を再現できません。".into());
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
                // Keep the early field/feeding plan until the actual
                // feeding checkpoint, even if another field offer follows.
                if matches!(
                    stage.staged.pending().map(|pending| &pending.kind),
                    Some(PendingKind::HarvestFeedingPlans)
                ) {
                    if let Some(feeding) = stage.feeding.take() {
                        stage.staged.resolve_pending_and_resume(
                            PendingResolution::HarvestFeedingPlans { plans: feeding },
                        )?;
                    }
                }
                if !matches!(stage.phase(), Some("feeding" | "breeding"))
                    && !CubeCutterHarvest::is_offer(&stage.staged)
                {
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
        if let Some(pay) = input.get("c064_pay").and_then(Value::as_bool) {
            if self.pending.is_some() {
                return Err("現在の穀物蒸留酒製造所の選択ではありません。".into());
            }
            let offer = self
                .c064_plan_offer()
                .ok_or("現在の穀物蒸留酒製造所の選択ではありません。")?;
            let round = offer["decision_id"].as_u64().unwrap_or(0) as u8;
            if input.get("decision_id").and_then(Value::as_u64) != Some(u64::from(round)) {
                return Err("現在の穀物蒸留酒製造所の選択ではありません。".into());
            }
            use crate::future_delivery_ops::RoundStartPlanChoice;
            let choice = if pay {
                RoundStartPlanChoice::Pay
            } else {
                RoundStartPlanChoice::Skip
            };
            self.game.public.players[0].record_round_start_plan("C064", round, choice);
            return Ok(());
        }
        if let Some(offer) = self.harvest_spend_offer() {
            if input.get("decision_id").and_then(Value::as_u64)
                == offer.get("decision_id").and_then(Value::as_u64)
            {
                let Some((card_id, options, optional)) = self.harvest_spend_offer_resolved() else {
                    return Err("現在の収穫の資源交換ではありません。".into());
                };
                let option_index: Option<usize> = match input.get("option_index") {
                    None => return Err("提示された資源交換を選ぶか、辞退してください。".into()),
                    Some(Value::Null) => None,
                    Some(value) => Some(
                        value
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                            .ok_or("提示された資源交換を選んでください。")?,
                    ),
                };
                if option_index.is_some_and(|index| index >= options.len()) {
                    return Err("提示された資源交換を選んでください。".into());
                }
                if option_index.is_none() && !optional {
                    return Err("この資源交換は辞退できません。".into());
                }
                if let Some(index) = option_index {
                    if let Some(PendingHarvest::Breeding(_, plans)) = &mut self.pending {
                        if let Some(plan) = plans.first_mut() {
                            plan.spend_choices.insert(card_id.clone(), index);
                        }
                    } else {
                        self.harvest_spend_choices.push((card_id.clone(), index));
                    }
                }
                self.harvest_spend_done
                    .push((card_id, self.game.public.round));
                return Ok(());
            }
        }
        if let Some(PendingHarvest::OccupationPurchase {
            prior,
            action,
            card_id,
            decision_id,
        }) = self.pending.clone()
        {
            if self.game.public.finished {
                return Err("the game is already finished".into());
            }
            check_construction_id(input, decision_id)?;
            let option: Option<usize> = match input.get("option") {
                None => return Err("購入する作物を選ぶか、辞退してください。".into()),
                Some(Value::Null) => None,
                Some(value) => Some(
                    value
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .filter(|index| *index <= 1)
                        .ok_or("提示された購入を選んでください。")?,
                ),
            };
            let detail = match option {
                Some(index) => Detail::PlayOccupationChoice {
                    card_id,
                    option: index,
                },
                None => Detail::PlayOccupation { card_id },
            };
            let work_input = json!({
                "space": serde_json::to_value(action.space).map_err(|e| e.to_string())?,
                "detail": serde_json::to_value(&detail).map_err(|e| e.to_string())?,
                "b113_purchase_resolved": true,
            });
            let mut next = self.clone();
            next.game = *prior;
            next.pending = None;
            next.stage_human_work(&work_input)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(PendingHarvest::BreedingBuy {
            card_id,
            answer,
            id,
            ..
        }) = &mut self.pending
        {
            if input.get("decision_id").and_then(Value::as_u64) != Some(*id) {
                return Err("現在の繁殖フェイズの購入ではありません。".into());
            }
            if answer.is_some() {
                return Err("この繁殖フェイズの購入は確定済みです。".into());
            }
            let confirmed = input
                .get("confirmed")
                .and_then(Value::as_bool)
                .ok_or(format!("{} の購入を適用するか辞退してください。", card_id))?;
            *answer = Some(confirmed);
            return Ok(());
        }
        if let Some(value) = input.get("c147_animal_option") {
            if !input.as_object().is_some_and(|input| input.len() == 2) {
                return Err("現在の家畜追加選択ではありません。".into());
            }
            if let Some(PendingHarvest::PostWorkSequence { game, .. }) = &self.pending {
                if game
                    .pending()
                    .is_some_and(|p| c147_animal_options(game, p).is_some())
                {
                    return self.resolve_post_work_sequence(input);
                }
            }
            if self.pending.is_some() {
                return Err("現在の家畜追加選択ではありません。".into());
            }
            let pending = self
                .game
                .pending()
                .filter(|p| input["decision_id"].as_u64() == Some(p.id))
                .ok_or("現在の家畜追加選択ではありません。")?;
            let plans = c147_animal_options(&self.game, pending)
                .ok_or("現在の家畜追加選択ではありません。")?;
            let plan = value
                .as_u64()
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| plans.get(index))
                .cloned()
                .ok_or("家畜の置き先を指定してください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement { plan })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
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
            ..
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
        if let Some(value) = input.get("c140_baking") {
            if !input.as_object().is_some_and(|object| object.len() == 2) {
                return Err("現在のC140のパン焼き選択ではありません。".into());
            }
            let entry = self
                .game
                .pending()
                .filter(|pending| {
                    pending.player == 0 && input["decision_id"].as_u64() == Some(pending.id)
                })
                .and_then(|pending| b097_entry(pending).or_else(|| e152_entry(pending)))
                .ok_or("現在のC140のパン焼き選択ではありません。")?;
            if c140_round_space_baking_hints(&self.game, entry).is_empty() {
                return Err("C140のパン焼きができません。".into());
            }
            let baking =
                serde_json::from_value(value.clone()).map_err(|_| "窯と小麦の配分が不正です。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace {
                    entry,
                    detail: Some(Detail::BakeWithSources { baking }),
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(value) = input.get("e096_play") {
            let entry = self
                .game
                .pending()
                .filter(|pending| input["decision_id"].as_u64() == Some(pending.id))
                .and_then(e096_entry)
                .ok_or("現在の長老の選択ではありません。")?;
            if !input.as_object().is_some_and(|object| object.len() == 2) {
                return Err("長老を出すか辞退してください。".into());
            }
            let accept = value.as_bool().ok_or("長老を出すか辞退してください。")?;
            let detail = accept.then(|| Detail::PlayOccupation {
                card_id: "E096".to_owned(),
            });
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(value) = input.get("b097_play") {
            let entry = self
                .game
                .pending()
                .filter(|p| input["decision_id"].as_u64() == Some(p.id))
                .and_then(b097_entry)
                .ok_or("current scholar play choice is not active")?;
            let detail = if value.is_null() {
                None
            } else {
                let index = value
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("select a card to play")?;
                let (_, detail) = b097_options(&self.game, entry)
                    .into_iter()
                    .nth(index)
                    .ok_or("card cannot be played")?;
                Some(detail)
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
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
        if let Some(value) = input.get("b093_action") {
            let pending = self
                .game
                .pending()
                .ok_or("現在の腹心の友の選択ではありません。")?;
            check_construction_id(input, pending.id)?;
            let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
                return Err("現在の腹心の友の選択ではありません。".into());
            };
            let entry = entries
                .iter()
                .position(|entry| entry.card_id == "B093" && entry.action.is_some())
                .ok_or("現在の腹心の友の選択ではありません。")?;
            let detail = match value.as_str() {
                Some("decline") => None,
                Some("sow") => {
                    let plantings: Vec<crate::engine::Plant> = serde_json::from_value(
                        input.get("plantings").cloned().unwrap_or(Value::Null),
                    )
                    .map_err(|_| "種まきする畑と作物を指定してください。")?;
                    if plantings.is_empty() {
                        return Err("種まきする畑と作物を指定してください。".into());
                    }
                    Some(Detail::Sow { plantings, bake: 0 })
                }
                Some("fence") => {
                    let detail: Detail = serde_json::from_value(
                        input
                            .get("detail")
                            .cloned()
                            .ok_or("柵を建てる牧場を指定してください。")?,
                    )
                    .map_err(|_| "柵を建てる牧場を指定してください。")?;
                    if !matches!(
                        detail,
                        Detail::Fence { .. }
                            | Detail::FenceDetailed { .. }
                            | Detail::WithCostSubstitution { .. }
                    ) {
                        return Err("柵を建てる牧場を指定してください。".into());
                    }
                    Some(detail)
                }
                _ => return Err("腹心の友のアクションを選んでください。".into()),
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(value) = input.get("round_space_minor") {
            let entry = self
                .game
                .pending()
                .filter(|p| input["decision_id"].as_u64() == Some(p.id))
                .and_then(|p| round_space_minor_entry(p, "B096"))
                .ok_or("現在の小進歩アクションの選択ではありません。")?;
            let detail = if value.is_null() {
                None
            } else {
                let index = value
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("小進歩を指定してください。")?;
                let (_, detail) = a096_options(&self.game, entry)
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
        if let Some(value) = input.get("a096_minor") {
            if let Some(PendingHarvest::PostWorkSequence { game, .. }) = &self.pending {
                if game.pending().is_some_and(|p| a096_entry(p).is_some()) {
                    return self.resolve_post_work_sequence(input);
                }
            }
            let entry = self
                .game
                .pending()
                .filter(|p| input["decision_id"].as_u64() == Some(p.id))
                .and_then(a096_entry)
                .ok_or("現在の受注生産職人の選択ではありません。")?;
            let detail = if value.is_null() {
                None
            } else {
                let index = value
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("小進歩を指定してください。")?;
                let (_, detail) = a096_options(&self.game, entry)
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
        if input.get("a158_choice").is_some() {
            if matches!(self.pending, Some(PendingHarvest::PostWorkSequence { .. })) {
                return self.resolve_post_work_sequence(input);
            }
            let pending = self
                .game
                .pending()
                .ok_or("現在の台所の芸術家の選択ではありません。")?;
            let answer = a158_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if input.get("a156_accept").is_some() {
            if matches!(self.pending, Some(PendingHarvest::PostWorkSequence { .. })) {
                return self.resolve_post_work_sequence(input);
            }
            let pending = self
                .game
                .pending()
                .ok_or("現在の買い付け人の選択ではありません。")?;
            let answer = a156_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if input.get("build_stable_site").is_some()
            && !matches!(self.pending, Some(PendingHarvest::PostWorkSequence { .. }))
        {
            let pending = self
                .game
                .pending()
                .ok_or("現在の厩建設の選択ではありません。")?;
            if input.get("decision_id").and_then(Value::as_u64) != Some(pending.id) {
                return Err("現在の厩建設の選択ではありません。".into());
            }
            let answer = build_stable_answer(input, pending)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if input.get("renovate_confirmed").is_some() || input.get("renovation_payment").is_some() {
            if let Some(PendingHarvest::PostWorkSequence { game, .. }) = &self.pending {
                if game
                    .pending()
                    .is_some_and(|p| renovate_offer_view(game, p, p.id).is_some())
                {
                    return self.resolve_post_work_sequence(input);
                }
            }
            if self.pending.is_some() {
                return Err("現在の改築の選択ではありません。".into());
            }
            let pending = self
                .game
                .pending()
                .filter(|pending| {
                    pending.player == 0
                        && input.get("decision_id").and_then(Value::as_u64) == Some(pending.id)
                })
                .ok_or("現在の改築の選択ではありません。")?;
            if !matches!(
                &pending.kind,
                PendingKind::Renovate { .. } | PendingKind::RenovationPayment { .. }
            ) || crate::on_play_real_actions::is_dwelling_plan_pending(&self.game, pending, 0)
            {
                return Err("現在の改築の選択ではありません。".into());
            }
            let answer = renovate_answer(&self.game, input, pending)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if input.get("e148_reserve_stables").is_some() {
            if let Some(PendingHarvest::PostWorkSequence { game, .. }) = &self.pending {
                if game
                    .pending()
                    .is_some_and(|p| e148_reserve_stables_offer(p, p.id).is_some())
                {
                    return self.resolve_post_work_sequence(input);
                }
            }
            if self.pending.is_some() {
                return Err("現在の怠け者の予約選択ではありません。".into());
            }
            let pending = self
                .game
                .pending()
                .ok_or("現在の怠け者の予約選択ではありません。")?;
            let answer = e148_reserve_stables_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if !matches!(self.pending, Some(PendingHarvest::PostWorkSequence { .. })) {
            if let Some(answer) = c060_answer(input, self.game.pending())? {
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(answer)?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
        }
        if input.get("b014_build").is_some() {
            let (id, entry) =
                b014_offer(&self.game).ok_or("現在の鷹の塔の部屋建設選択ではありません。")?;
            if input["decision_id"].as_u64() != Some(id) {
                return Err("現在の鷹の塔の部屋建設選択ではありません。".into());
            }
            let build = input["b014_build"]
                .as_bool()
                .ok_or("部屋を建てるか辞退するかを指定してください。")?;
            let detail = if build {
                let cell = input
                    .get("b014_cell")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|cell| b014_room_cells(&self.game, entry).contains(cell))
                    .ok_or("部屋を建てるマスを指定してください。")?;
                Some(Detail::Build {
                    rooms: vec![cell],
                    stables: vec![],
                })
            } else {
                None
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some((id, entry)) = b014_discard_offer(&self.game) {
            if input.get("b014_discard").is_some() {
                if input["decision_id"].as_u64() != Some(id) {
                    return Err("現在の鷹の塔の予約選択ではありません。".into());
                }
                if input["b014_discard"].as_bool() != Some(true) {
                    return Err("鷹の塔の予約を破棄してください。".into());
                }
                let mut next = self.clone();
                next.game
                    .resolve_pending_and_resume(PendingResolution::RoundSpace {
                        entry,
                        detail: None,
                    })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
        }
        if input.get("d069_buy").is_some() {
            let (id, entry, _, _) =
                d069_offer(&self.game).ok_or("現在の小温室の購入選択ではありません。")?;
            if input["decision_id"].as_u64() != Some(id) {
                return Err("現在の小温室の購入選択ではありません。".into());
            }
            let buy = input["d069_buy"]
                .as_bool()
                .ok_or("小温室の購入か辞退かを指定してください。")?;
            let detail = if buy { Some(Detail::None) } else { None };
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
        if let Some(offer) = paid_round_plow_offer(&self.game) {
            let name = match offer.source {
                PaidRoundPlowSource::D091 => "鋤手",
                PaidRoundPlowSource::A090 => "鋤職人",
            };
            if input["decision_id"].as_u64() != Some(offer.id) {
                return Err(format!("現在の{name}の選択ではありません。"));
            }
            let detail = match input.get("d091_cell") {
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
                .resolve_pending_and_resume(PendingResolution::RoundSpace {
                    entry: offer.entry,
                    detail,
                })?;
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
        if let Some(PendingHarvest::PlowFields {
            decision_id,
            valid_sites,
            amount,
            source_card,
            cost,
        }) = &self.pending
        {
            if self.game.public.active_player != 0 || self.game.public.finished {
                return Err("the pending decision does not belong to the human player".into());
            }
            check_construction_id(input, *decision_id)?;
            if input.get("cancel").and_then(Value::as_bool) == Some(true) {
                return Err("この手の取消はできません。".into());
            }
            let offer = json!({
                "valid_sites": valid_sites,
                "amount": amount,
                "source_card": source_card,
                "cost": cost,
            });
            let resolution = farmland_plow_resolution(input, &offer)?;
            let mut next = self.clone();
            next.pending = None;
            let transition = next.game.resolve_pending_and_resume(resolution)?;
            finish_web_followups(&mut next.game, transition)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if self.pending.is_some() || self.game.public.finished {
            return Err("no card decision can be resolved right now".into());
        }
        let pending = self.game.pending().ok_or("no card decision is pending")?;
        if nail_basket_fences(pending, 0) {
            let answer = nail_basket_answer(input, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.is_d159_reed_seller_offer() {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の葦売りの選択ではありません。".into());
            }
            let answer = input
                .get("d159_sale")
                .and_then(Value::as_object)
                .ok_or("葦売りの選択を指定してください。")?;
            let phase = pending.context["phase"].as_str();
            let action = answer.get("action").and_then(Value::as_str);
            let valid = match (phase, action) {
                (Some("offer_reed"), Some("offer_reed" | "decline"))
                | (Some("volunteer"), Some("volunteer" | "decline")) => answer.len() == 1,
                (Some("choose_buyer"), Some("choose_buyer")) => {
                    answer.len() == 2 && answer.get("buyer").and_then(Value::as_u64).is_some()
                }
                _ => false,
            };
            if !valid {
                return Err("葦売りで提示された選択を指定してください。".into());
            }
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: Value::Object(answer.clone()),
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.c071_sow_options().is_some() {
            if pending.player != 0
                || input["decision_id"].as_u64() != Some(pending.id)
                || !input
                    .as_object()
                    .is_some_and(|object| object.len() == 2 && object.contains_key("plantings"))
            {
                return Err("現在の液体肥料の種まき選択ではありません。".into());
            }
            let plantings: Option<Vec<Plant>> =
                serde_json::from_value(input["plantings"].clone()).map_err(|e| e.to_string())?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"plantings":plantings}),
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.d115_sow_options().is_some() {
            if pending.player != 0
                || input["decision_id"].as_u64() != Some(pending.id)
                || !input
                    .as_object()
                    .is_some_and(|object| object.len() == 2 && object.contains_key("plantings"))
            {
                return Err("現在の飼い葉の栽培人の種まき選択ではありません。".into());
            }
            let plantings: Option<Vec<Plant>> =
                serde_json::from_value(input["plantings"].clone()).map_err(|e| e.to_string())?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"plantings":plantings}),
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
            if payload.offer.card_id == "D129"
                && payload.offer.stage == HarvestSubStage::FieldPhase)
        {
            use crate::harvest_window_and_adjacency::{
                HarvestDecisionChoice, HarvestFollowUpAction,
            };
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の材木の名手の選択ではありません。".into());
            }
            let accept = input
                .get("d129_accept")
                .and_then(Value::as_bool)
                .ok_or("木材を捨てて建設するか、辞退してください。")?;
            let (chosen_follow_up, sites) = if accept {
                let follow_up = match input.get("d129_follow_up").and_then(Value::as_str) {
                    Some("build_stables") => HarvestFollowUpAction::BuildStables,
                    Some("build_room") => HarvestFollowUpAction::BuildRoom,
                    _ => return Err("厩または木の部屋の建設を選んでください。".into()),
                };
                let sites: Vec<usize> = serde_json::from_value(
                    input.get("sites").cloned().unwrap_or_else(|| json!([])),
                )
                .map_err(|e| format!("invalid sites: {e}"))?;
                (Some(follow_up), sites)
            } else {
                (None, Vec::new())
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                    choice: if accept {
                        HarvestDecisionChoice::Accept
                    } else {
                        HarvestDecisionChoice::Decline
                    },
                    chosen_follow_up,
                    sites,
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
            if payload.offer.card_id == "E027"
                && payload.offer.stage == HarvestSubStage::PostHarvestPurchase)
        {
            use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の貯金箱の選択ではありません。".into());
            }
            let deposit = input
                .get("e027_deposit")
                .and_then(Value::as_bool)
                .ok_or("食料1をカード上に置くか、辞退してください。")?;
            let choice = if deposit {
                HarvestDecisionChoice::Accept
            } else {
                HarvestDecisionChoice::Decline
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
            if payload.offer.card_id == "C113"
                && payload.offer.stage == HarvestSubStage::PostHarvestPurchase)
        {
            use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の冬場の管理人の選択ではありません。".into());
            }
            let buy = input
                .get("c113_buy")
                .and_then(Value::as_bool)
                .ok_or("野菜を購入するか、辞退してください。")?;
            let choice = if buy {
                HarvestDecisionChoice::Accept
            } else {
                HarvestDecisionChoice::Decline
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.player == 0 && crate::round_boundary::is_breeding_optional_buy_offer(pending) {
            use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
            check_construction_id(input, pending.id)?;
            let buy = input
                .get("confirmed")
                .and_then(Value::as_bool)
                .ok_or("繁殖フェイズの購入を適用するか辞退してください。")?;
            let choice = if buy {
                HarvestDecisionChoice::Accept
            } else {
                HarvestDecisionChoice::Decline
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                })?;
            finish_cpu_final_bonus(&mut next.game)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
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
        if crate::cards::per_card_generated::e087::is_offer(pending)
            || crate::cards::per_card_generated::e087::is_order_offer(pending)
        {
            let answer = e087_end_answer(&self.game, pending, input)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::e026_sundial::is_offer(pending) {
            let answer = e026_sow_answer(pending, input)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.is_work_phase_rooms() {
            if pending.player != 0 {
                return Err("not the human player's room offer".into());
            }
            check_construction_id(input, pending.id)?;
            let sites =
                serde_json::from_value(input["sites"].clone()).map_err(|e| e.to_string())?;
            let wood_sites = input
                .get("wood_sites")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::WorkPhaseRoomsManual {
                    sites,
                    wood_sites,
                })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_night_school_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の夜学生の選択ではありません。".into());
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
        if crate::returning_home::is_archway_c080_child(pending) {
            if pending.player != 0
                || input["decision_id"].as_u64() != Some(pending.id)
                || input.as_object().is_none_or(|obj| obj.len() != 2)
            {
                return Err("現在の門の岩石地帯の選択ではありません。".into());
            }
            let option_index: Option<usize> = serde_json::from_value(
                input
                    .get("option_index")
                    .cloned()
                    .ok_or("購入か辞退を選んでください。")?,
            )
            .map_err(|_| "現在の購入を選んでください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::SpendResource { option_index })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_archway_b128_child(pending) {
            if pending.player != 0
                || input["decision_id"].as_u64() != Some(pending.id)
                || input.as_object().is_none_or(|obj| obj.len() != 2)
            {
                return Err("現在の門の改築選択ではありません。".into());
            }
            let answer = match input["payment"].as_str() {
                Some("decline") => PendingResolution::Renovate { confirmed: false },
                Some("ordinary") => PendingResolution::Renovate { confirmed: true },
                Some("wood") => PendingResolution::RenovateWithWood,
                _ => return Err("改築の支払いか辞退を選んでください。".into()),
            };
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_archway_b063_child(pending) {
            if pending.player != 0
                || input["decision_id"].as_u64() != Some(pending.id)
                || input.as_object().is_none_or(|obj| obj.len() != 2)
            {
                return Err("現在の門の味見ではありません。".into());
            }
            let take = input["confirmed"]
                .as_bool()
                .ok_or("交換するか辞退を選んでください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_archway_b091_child(pending) {
            if pending.player != 0
                || input["decision_id"].as_u64() != Some(pending.id)
                || input.as_object().is_none_or(|obj| obj.len() != 2)
            {
                return Err("現在の門の追加耕しではありません。".into());
            }
            let PendingKind::PlowFields { valid_sites, .. } = &pending.kind else {
                unreachable!()
            };
            let site_indices = match input.get("cell") {
                Some(Value::Null) => vec![],
                Some(value) => {
                    let cell = value
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .ok_or("畑を指定してください。")?;
                    vec![valid_sites
                        .iter()
                        .position(|site| *site == cell)
                        .ok_or("この場所には畑を作れません。")?]
                }
                None => return Err("畑を選ぶか、辞退してください。".into()),
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_archway_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の門の移動選択ではありません。".into());
            }
            if [
                "d051_archway",
                "d051_archway_build",
                "d051_archway_animal",
                "d051_archway_fence",
                "d051_archway_sow",
                "d051_archway_bake",
                "d051_archway_sow_and_bake",
                "d051_archway_redevelopment",
            ]
            .iter()
            .filter(|key| input.get(**key).is_some())
            .count()
                != 1
            {
                return Err("移動先は一つだけ指定してください。".into());
            }
            if let Some(raw) = input.get("d051_archway_sow_and_bake") {
                if !d051_archway_sow_and_bake_available(&self.game, pending) {
                    return Err("現在の門の種まき・パン焼き選択ではありません。".into());
                }
                let detail: Detail =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !matches!(&detail, Detail::SowDetailed {plantings,baking} if !plantings.is_empty()&&!baking.is_empty())
                {
                    return Err("種まき先とパンを焼く改善を両方指定してください。".into());
                }
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":Space::GrainUtilization,"detail":detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            if let Some(raw) = input.get("d051_archway_bake") {
                if !d051_archway_bake_available(&self.game, pending) {
                    return Err("現在の門のパン焼き選択ではありません。".into());
                }
                let detail: Detail =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !matches!(&detail,Detail::SowDetailed {plantings,baking} if plantings.is_empty()&&!baking.is_empty())
                {
                    return Err("パンを焼く改善と麦の個数を指定してください。".into());
                }
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":Space::GrainUtilization,"detail":detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            if let Some(raw) = input.get("d051_archway_sow") {
                if !d051_archway_sow_available(&self.game, pending) {
                    return Err("現在の門の種まき選択ではありません。".into());
                }
                let detail: Detail =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !matches!(&detail, Detail::Sow { plantings, bake: 0 } if !plantings.is_empty()) {
                    return Err("種をまく畑を指定してください。".into());
                }
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":Space::GrainUtilization,"detail":detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            if let Some(raw) = input.get("d051_archway_redevelopment") {
                if d051_archway_redevelopment_hints(&self.game, pending).is_none() {
                    return Err("現在の門の農場再開発選択ではありません。".into());
                }
                let fence: Detail =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                let detail = d051_archway_redevelopment_detail(fence)
                    .ok_or("建てる牧場を指定してください。")?;
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":Space::FarmRedevelopment,"detail":detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            if let Some(raw) = input.get("d051_archway_fence") {
                if d051_archway_fence_hints(&self.game, pending).is_none() {
                    return Err("現在の門の柵建設選択ではありません。".into());
                }
                let detail: Detail =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !matches!(&detail, Detail::Fence { pastures } | Detail::FenceDetailed { pastures, .. } if !pastures.is_empty())
                {
                    return Err("建てる牧場を指定してください。".into());
                }
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":Space::Fencing,"detail":detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            if let Some(raw) = input.get("d051_archway_animal") {
                if input.get("d051_archway").is_some() || input.get("d051_archway_build").is_some()
                {
                    return Err("移動先は一つだけ指定してください。".into());
                }
                let action: Action =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !d051_archway_animal_markets(&self.game, pending).contains(&action.space)
                    || !matches!(&action.detail, Detail::Animals(_))
                {
                    return Err("現在の門の家畜市場選択ではありません。".into());
                }
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":action.space,"detail":action.detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            if let Some(raw) = input.get("d051_archway_build") {
                if input.get("d051_archway").is_some()
                    || d051_archway_build_hints(&self.game, pending).is_none()
                {
                    return Err("現在の門の建築選択ではありません。".into());
                }
                let detail: Detail =
                    serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
                if !matches!(&detail, Detail::Build { rooms, stables } if !rooms.is_empty() || !stables.is_empty())
                {
                    return Err("建てる部屋または厩を指定してください。".into());
                }
                let mut next = self.clone();
                next.game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload:json!({"action":"accept","space":Space::FarmExpansion,"detail":detail,"manual_harvest":true}),
                })?;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
            let option = input
                .get("d051_archway")
                .ok_or("移動先を選ぶか、辞退してください。")?;
            let payload = if option.is_null() {
                json!({"action":"decline","manual_harvest":true})
            } else {
                let index = option
                    .as_u64()
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or("この移動先は選択できません。")?;
                let options = d051_archway_web_options(&self.game, pending);
                let selected = options.get(index).ok_or("この移動先は選択できません。")?;
                json!({"action":"accept","space":selected["space"],"detail":selected["detail"],"manual_harvest":true})
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom { payload })?;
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
        if crate::returning_home::is_apiary_sow_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("apiary sow is not the current decision".into());
            }
            let planting: Option<crate::engine::Plant> = serde_json::from_value(
                input
                    .get("apiary_sow")
                    .cloned()
                    .ok_or("choose a field to sow or decline")?,
            )
            .map_err(|_| "this field cannot be chosen")?;
            let payload = match planting {
                None => json!({"action":"decline", "manual_harvest":true}),
                Some(plant) => {
                    json!({"action":"accept", "detail":plant, "manual_harvest":true})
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
        if crate::returning_home::is_curator_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の後見人の選択ではありません。".into());
            }
            let accept = input["curator"]
                .as_bool()
                .ok_or("食料1を支払うか、辞退してください。")?;
            let action = if accept { "accept" } else { "decline" };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"action":action, "manual_harvest":true}),
                })?;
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
        if crate::returning_home::is_d102_return_stable_offer(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の厩返却の選択ではありません。".into());
            }
            use crate::returning_home::ReturningHomeResolution;
            let choice = match input.get("return_stable_cell") {
                Some(cell) => {
                    let cell = cell.as_u64().ok_or("返却する厩を選んでください。")?;
                    let cells: Vec<usize> = pending.context["effect"]["op"]["options"]
                        .as_array()
                        .map(|options| {
                            options
                                .iter()
                                .filter_map(|option| {
                                    option["extra_action"]["cell"]
                                        .as_u64()
                                        .and_then(|c| usize::try_from(c).ok())
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let index = cells
                        .iter()
                        .position(|&c| c as u64 == cell)
                        .ok_or("その厩は返却できません。")?;
                    ReturningHomeResolution::ChooseOption { index }
                }
                None => ReturningHomeResolution::Decline,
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
        if crate::returning_home::is_d102_minor_child(pending) {
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の小進歩の選択ではありません。".into());
            }
            let PendingKind::MajorOrMinorImprovementAction {
                options,
                declinable,
                ..
            } = &pending.kind
            else {
                return Err("小進歩の選択がありません。".into());
            };
            let option = match input.get("option") {
                Some(Value::Null) if *declinable => None,
                Some(value) => {
                    let index = value
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or("小進歩を選ぶか、辞退してください。")?;
                    if !matches!(
                        options.get(index),
                        Some(crate::pending::MajorOrMinorOption::Minor { .. })
                    ) {
                        return Err("その小進歩は選択できません。".into());
                    }
                    Some(index)
                }
                None => return Err("小進歩を選ぶか、辞退してください。".into()),
            };
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(
                PendingResolution::MajorOrMinorImprovementAction { option },
            )?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::returning_home::is_returning_home_decision(pending)
            && input.get("returning_home_response").is_some()
        {
            use crate::returning_home::{ReturningHomeOp, ReturningHomeResolution};
            if pending.player != 0 || input["decision_id"].as_u64() != Some(pending.id) {
                return Err("現在の帰宅フェイズ選択ではありません。".into());
            }
            let effect = crate::returning_home::returning_home_effect(pending)
                .ok_or("帰宅フェイズ選択を確認できません。")?;
            let response = input
                .get("returning_home_response")
                .cloned()
                .unwrap_or(Value::Null);
            let payload = match &effect.op {
                ReturningHomeOp::Choice {
                    options,
                    allow_decline,
                } => {
                    if response.is_null() {
                        if !*allow_decline {
                            return Err("この選択は辞退できません。".into());
                        }
                        serde_json::to_value(ReturningHomeResolution::Decline)
                            .map_err(|e| e.to_string())?
                    } else if let Some(index) =
                        response.as_u64().and_then(|n| usize::try_from(n).ok())
                    {
                        if index >= options.len() {
                            return Err("選べない選択です。".into());
                        }
                        serde_json::to_value(ReturningHomeResolution::ChooseOption { index })
                            .map_err(|e| e.to_string())?
                    } else {
                        return Err("選択肢を選ぶか、辞退してください。".into());
                    }
                }
                ReturningHomeOp::NightSchoolOccupation { choices, .. } => {
                    if response.is_null() {
                        serde_json::to_value(ReturningHomeResolution::Decline)
                            .map_err(|e| e.to_string())?
                    } else if let Some(index) =
                        response.as_u64().and_then(|n| usize::try_from(n).ok())
                    {
                        if index >= choices.len() {
                            return Err("選べない職業です。".into());
                        }
                        serde_json::to_value(ReturningHomeResolution::ChooseOption { index })
                            .map_err(|e| e.to_string())?
                    } else {
                        return Err("職業を選ぶか、辞退してください。".into());
                    }
                }
                ReturningHomeOp::RelocateArchwayWorker { candidate_spaces } => {
                    if response.is_null() {
                        serde_json::to_value(ReturningHomeResolution::Decline)
                            .map_err(|e| e.to_string())?
                    } else {
                        let target: Space = serde_json::from_value(response.clone())
                            .map_err(|_| "移動先を選んでください。".to_string())?;
                        if !candidate_spaces.contains(&target) {
                            return Err("そのマスへは移動できません。".into());
                        }
                        let mut p = serde_json::to_value(ReturningHomeResolution::Accept)
                            .map_err(|e| e.to_string())?;
                        p["space"] = serde_json::to_value(target).map_err(|e| e.to_string())?;
                        p
                    }
                }
                ReturningHomeOp::RelocateFarmlandWorkerOrFood { candidate_spaces } => {
                    if response.is_null() {
                        serde_json::to_value(ReturningHomeResolution::Decline)
                            .map_err(|e| e.to_string())?
                    } else if response.as_str() == Some("food") {
                        serde_json::to_value(ReturningHomeResolution::ChooseOption { index: 0 })
                            .map_err(|e| e.to_string())?
                    } else {
                        let (space_value, detail) = match response.as_object() {
                            Some(object) if object.len() == 2 => (
                                object
                                    .get("space")
                                    .cloned()
                                    .ok_or("移動先を選んでください。")?,
                                Some(
                                    serde_json::from_value::<Detail>(
                                        object
                                            .get("detail")
                                            .cloned()
                                            .ok_or("行動の詳細を指定してください。")?,
                                    )
                                    .map_err(|_| "移動先の詳細が不正です。")?,
                                ),
                            ),
                            None => (response.clone(), None),
                            _ => return Err("移動先の詳細が不正です。".into()),
                        };
                        let target: Space = serde_json::from_value(space_value).map_err(|_| {
                            "移動先を選ぶか、食料1を得るか、辞退してください。".to_string()
                        })?;
                        if !candidate_spaces.contains(&target) {
                            return Err("そのマスへは移動できません。".into());
                        }
                        let mut p = serde_json::to_value(ReturningHomeResolution::Accept)
                            .map_err(|e| e.to_string())?;
                        p["space"] = serde_json::to_value(target).map_err(|e| e.to_string())?;
                        if let Some(detail) = detail {
                            p["detail"] =
                                serde_json::to_value(detail).map_err(|e| e.to_string())?;
                        }
                        p
                    }
                }
                ReturningHomeOp::CopyRoundSpace { .. } => {
                    let mut choice = if response.is_null() {
                        serde_json::to_value(ReturningHomeResolution::Decline)
                            .map_err(|e| e.to_string())?
                    } else {
                        let detail: crate::engine::Detail =
                            serde_json::from_value(response.clone()).map_err(|_| {
                                "複製するスペースの詳細を選んでください。".to_string()
                            })?;
                        let mut p = serde_json::to_value(ReturningHomeResolution::Accept)
                            .map_err(|e| e.to_string())?;
                        p["detail"] = serde_json::to_value(detail).map_err(|e| e.to_string())?;
                        p
                    };
                    // A151 answers before the harvest. Keep the Web user's
                    // manual feeding/breeding just as for C092's home offer.
                    choice["manual_harvest"] = json!(true);
                    choice
                }
                ReturningHomeOp::OptionalPayment { .. } => {
                    let accept = response.as_bool().ok_or("支払うか、辞退してください。")?;
                    let mut payment = serde_json::to_value(if accept {
                        ReturningHomeResolution::Accept
                    } else {
                        ReturningHomeResolution::Decline
                    })
                    .map_err(|e| e.to_string())?;
                    if crate::returning_home::is_c092_family_growth_offer(pending) {
                        payment["manual_harvest"] = json!(true);
                    }
                    payment
                }
                ReturningHomeOp::PaidFarmlandUse { .. }
                | ReturningHomeOp::ApiarySowOneField { .. }
                | ReturningHomeOp::Gain { .. }
                | ReturningHomeOp::GainIf { .. }
                | ReturningHomeOp::GrantToOthers { .. }
                | ReturningHomeOp::ExtraAction { .. }
                | ReturningHomeOp::WorkerlessSpaceUse { .. }
                | ReturningHomeOp::GainPointsPerNewbornFromSpace { .. } => {
                    return Err("この帰宅フェイズ選択は専用UIで回答してください。".into());
                }
            };
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::Custom { payload })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let Some(offer) = crate::round_boundary::opening_offer(pending) {
            use crate::round_boundary::{AcquirerPurchase, RoundBoundaryResolution};
            if pending.player != 0
                || input.get("decision_id").and_then(Value::as_u64) != Some(pending.id)
            {
                return Err("現在の購入選択ではありません。".into());
            }
            let choice = if offer.card_id == "E162" {
                let action = input
                    .get("e162_action")
                    .and_then(Value::as_str)
                    .ok_or("食料を預ける、破棄する、または辞退してください。")?;
                if action == "decline" {
                    RoundBoundaryResolution::Decline
                } else if matches!(action, "deposit" | "discard") {
                    let good = serde_json::from_value::<Option<Good>>(
                        input.get("good").cloned().ok_or("資材を選んでください。")?,
                    )
                    .map_err(|_| "資材の選択が不正です。")?;
                    RoundBoundaryResolution::AcceptEntrepreneur {
                        deposit: action == "deposit",
                        good,
                    }
                } else {
                    return Err("起業家の選択が不正です。".into());
                }
            } else if offer.card_id == "C143" {
                let buy = input
                    .get("c143_buy")
                    .and_then(Value::as_bool)
                    .ok_or("石を購入するか、辞退してください。")?;
                if buy {
                    RoundBoundaryResolution::AcceptExchange
                } else {
                    RoundBoundaryResolution::Decline
                }
            } else if offer.card_id == "B135" {
                if input.get("decline").and_then(Value::as_bool) == Some(true) {
                    RoundBoundaryResolution::Decline
                } else {
                    let option_index = input
                        .get("option_index")
                        .and_then(Value::as_u64)
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or("交換する家畜を選ぶか、辞退してください。")?;
                    RoundBoundaryResolution::AcceptAnimalChoice { option_index }
                }
            } else if matches!(offer.card_id.as_str(), "B114" | "E126") {
                let option_index = input
                    .get("option_index")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("提示された資源を選んでください。")?;
                RoundBoundaryResolution::AcceptResourceChoice { option_index }
            } else if offer.card_id == "B070" {
                let buy = input
                    .get("b070_buy")
                    .and_then(Value::as_bool)
                    .ok_or("穀物を購入するか、辞退してください。")?;
                if buy {
                    RoundBoundaryResolution::AcceptExchange
                } else {
                    RoundBoundaryResolution::Decline
                }
            } else if offer.card_id == "B081" {
                let space = input
                    .get("b081_space")
                    .ok_or("取得する累積スペースを選ぶか、辞退してください。")?;
                if space.is_null() {
                    RoundBoundaryResolution::Decline
                } else {
                    let space: Space = serde_json::from_value(space.clone())
                        .map_err(|_| "提示された累積スペースを選んでください。")?;
                    RoundBoundaryResolution::AcceptAccumulationTake { space }
                }
            } else if offer.card_id == "B089" {
                let cell = input
                    .get("b089_cell")
                    .ok_or("厩を建てる土地を選ぶか、辞退してください。")?;
                if cell.is_null() {
                    RoundBoundaryResolution::Decline
                } else {
                    let cell: usize = serde_json::from_value(cell.clone())
                        .map_err(|_| "提示された土地を選んでください。")?;
                    RoundBoundaryResolution::BuildStoneHouseStable { cell }
                }
            } else if offer.card_id == "E088" {
                fence_master_answer(input)?
            } else {
                let purchase: Option<AcquirerPurchase> = serde_json::from_value(
                    input
                        .get("purchase")
                        .cloned()
                        .ok_or("品物を選ぶか、辞退してください。")?,
                )
                .map_err(|_| "この品物は選択できません。")?;
                purchase.map_or(RoundBoundaryResolution::Decline, |purchase| {
                    RoundBoundaryResolution::AcceptAcquirerPurchase { purchase }
                })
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
        if matches!(
            &pending.kind,
            PendingKind::AfterCraftImprovementPlayOccupation { .. }
        ) {
            let answer = a131_answer(&self.game, input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if matches!(
            &pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
        ) {
            let answer = after_worker_occupation_answer(&self.game, input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if let PendingKind::PlaceTriggeredReservedStable { valid_sites, .. } = &pending.kind {
            if pending.player != 0 {
                return Err("the pending decision does not belong to the human player".into());
            }
            let answer = e148_place_triggered_answer(input, pending.id, valid_sites)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if matches!(&pending.kind, PendingKind::C152PuppeteerInterrupt { .. }) {
            let answer = c152_answer(&self.game, input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if c146_offer(pending, pending.id).is_some() {
            let answer = c146_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.is_e167_dairy_offer() {
            // The affected human is not necessarily the active worker.
            let answer = e167_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if crate::round_boundary::is_c125_night_placement(pending) {
            check_construction_id(input, pending.id)?;
            if pending.player != 0 || !input.as_object().is_some_and(|input| input.len() == 2) {
                return Err("現在の夜間労働者の選択ではありません。".into());
            }
            let space: Option<Space> = serde_json::from_value(
                input
                    .get("space")
                    .cloned()
                    .ok_or("場所または辞退を選んでください。")?,
            )
            .map_err(|_| "提示された場所を選んでください。")?;
            let PendingKind::BeforeWorkPhaseWorkerPlacement { options, .. } = &pending.kind else {
                unreachable!()
            };
            if space.is_some_and(|space| !options.contains(&space)) {
                return Err("提示された場所ではありません。".into());
            }
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(
                PendingResolution::BeforeWorkPhaseWorkerPlacement { space },
            )?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if c153_offer(pending, pending.id).is_some() {
            let answer = c153_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if d161_offer(pending, pending.id).is_some() {
            let answer = d161_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.c167_cattle_buyer_offer().is_some() {
            let answer = c167_answer(&self.game, input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.d149_casual_worker_offer().is_some() {
            let answer = d149_answer(&self.game, input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.a159_joiner_offer().is_some() {
            let answer = a159_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.a128_riparian_builder_offer().is_some() {
            let answer = a128_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.a132_publican_offer().is_some() {
            let answer = a132_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.a154_paymaster_offer().is_some() {
            let answer = a154_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.a156_buyer_offer().is_some() {
            let answer = a156_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.a150_stagehand_offer().is_some() {
            let answer = a150_answer(input, pending, pending.id)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.player == 0 && pending.is_a150_stagehand_child() {
            // The human owner's granted sub-action (Build Fences / Build
            // Stables / Build Rooms) is answered while the rival's turn is
            // still active, so it routes here ahead of the active-player
            // gate below, exactly like the branch choice above.
            let answer = match &pending.kind {
                PendingKind::BuildStable { .. } => build_stable_answer(input, pending)?,
                PendingKind::BuildRooms { .. } => a150_rooms_answer(input, pending, pending.id)?,
                PendingKind::GrantedAction { .. } => a150_fences_answer(input, pending.id)?,
                _ => return Err("現在の舞台の裏方（A150）の選択ではありません。".into()),
            };
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(answer)?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.player == 0
            && self.game.public.active_player == 0
            && matches!(&pending.kind, PendingKind::BakeBread { source_card, .. } if source_card == "C107")
        {
            check_construction_id(input, pending.id)?;
            let confirmed = input
                .get("confirmed")
                .and_then(Value::as_bool)
                .ok_or("パンを焼くか辞退するかを指定してください。")?;
            let mut next = self.clone();
            next.game
                .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed })?;
            next.advance_cpu()?;
            *self = next;
            return Ok(());
        }
        if pending.player != 0 || self.game.public.active_player != 0 {
            return Err("the pending decision does not belong to the human player".into());
        }
        if matches!(&pending.kind, PendingKind::NightLoot { source_card, .. } if source_card == "E005")
        {
            check_construction_id(input, pending.id)?;
            if input.get("cancel").and_then(Value::as_bool) == Some(true) {
                return Err("この手の取消はできません。".into());
            }
            let offer = e005_night_loot_view(pending, pending.id)
                .ok_or("現在の夜の戦利品の選択ではありません。")?;
            let resolution = e005_night_loot_resolution(input, &offer)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(resolution)?;
            finish_cpu_final_bonus(&mut next.game)?;
            if next.game.has_pending() {
                next.bind_stage_id();
            } else {
                next.advance_cpu()?;
            }
            *self = next;
            return Ok(());
        }
        if matches!(&pending.kind, PendingKind::PlowFields { source_card, .. }
            if matches!(source_card.as_str(), "A091" | "B091" | "D001" | "D020" | "D090" | "E019" | "E128" | "E004"))
        {
            check_construction_id(input, pending.id)?;
            let PendingKind::PlowFields {
                source_card,
                valid_sites,
                amount,
                cost,
                ..
            } = &pending.kind
            else {
                return Err("現在の追加耕作の選択ではありません。".into());
            };
            let offer = json!({
                "valid_sites": valid_sites,
                "amount": amount,
                "source_card": source_card,
                "cost": cost,
            });
            let resolution = farmland_plow_resolution(input, &offer)?;
            let mut next = self.clone();
            next.game.resolve_pending_and_resume(resolution)?;
            finish_cpu_final_bonus(&mut next.game)?;
            if next.game.has_pending() {
                next.bind_stage_id();
            } else {
                next.advance_cpu()?;
            }
            *self = next;
            return Ok(());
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
            PendingKind::MajorOrMinorImprovementAction { .. } => {
                major_or_minor_improvement_answer(input, pending)?
            }
            PendingKind::ChooseAnimalDouble { .. }
                if livestock_double_options(pending).is_some() =>
            {
                livestock_double_answer(input, pending, pending.id)?
            }
            _ if b027_workshop_view(pending, pending.id).is_some() => {
                b027_workshop_answer(input, pending.id)?
            }
            PendingKind::AfterTurnRetrainingSwapOffer { .. } => {
                d027_swap_answer(input, pending, pending.id)?
            }
            _ if pending.player == 0 && pending.is_c015_market_placement() => {
                c015_market_answer(input, pending.id)?
            }
            _ if c015_fences(pending, 0) => c015_answer(input, pending.id)?,
            _ if c016_fences(pending, 0) => c016_answer(input, pending.id)?,
            _ if e130_discounted_pending(pending, 0) => {
                e130_discounted_answer(input, pending, pending.id)?
            }
            _ if nail_basket_fences(pending, 0) => nail_basket_answer(input, pending.id)?,
            _ if b015_pasture_pending(pending, 0) => b015_pasture_answer(input, pending.id)?,
            _ if after_bake_bread_exchange_pending(pending, 0) => {
                after_bake_bread_exchange_answer(input, pending.id)?
            }
            PendingKind::AfterWoodDepositThresholdExchange { .. } => {
                a048_answer(input, pending, pending.id)?
            }
            _ if before_bake_bread_exchange_pending(pending, 0) => {
                before_bake_bread_exchange_answer(input, pending, pending.id)?
            }
            _ if c112_exchange_pending(pending, 0) => {
                c112_exchange_answer(input, pending, pending.id)?
            }
            _ if b026_fences(pending, 0) => b026_answer(input, pending.id)?,
            PendingKind::AfterImprovementPrintedCostGain { .. } => {
                e146_answer(input, pending, pending.id)?
            }
            PendingKind::BakeBread { source_card, .. } if source_card == "B108" => {
                check_construction_id(input, pending.id)?;
                if let Some(value) = input.get("baking_sources") {
                    if value.is_null() {
                        PendingResolution::BakeBread { confirmed: false }
                    } else {
                        let baking = serde_json::from_value::<
                            Vec<crate::baking_capability::BakingSourceAllocation>,
                        >(value.clone())
                        .map_err(|_| "invalid baking allocation")?;
                        if baking.is_empty() {
                            return Err("choose grain to bake or decline".into());
                        }
                        PendingResolution::BakeBreadWithSources { baking }
                    }
                } else {
                    let confirmed = input["confirmed"]
                        .as_bool()
                        .ok_or("製パンまたは辞退を指定してください。")?;
                    PendingResolution::BakeBread { confirmed }
                }
            }
            _ if pending.is_c138_day_laborer_offer() => c138_answer(input, pending, pending.id)?,
            _ if pending.is_b087_build_or_renovate_offer() => {
                b087_answer(input, pending, pending.id)?
            }
            _ if pending.is_e082_exchange_offer() => e082_answer(input, pending, pending.id)?,
            _ if pending.is_d093_return_placed_person_home_offer() => {
                d093_answer(input, pending, pending.id)?
            }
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
            PendingKind::Custom {
                source_card,
                payload,
            } if source_card == "C056" && payload["type"] == "c056_stable_cost_choice" => {
                check_construction_id(input, pending.id)?;
                let use_clay = input
                    .get("use_clay")
                    .and_then(Value::as_bool)
                    .ok_or("厩の支払い方法を選んでください。")?;
                if use_clay && payload["can_clay"] != true {
                    return Err("粘土が足りないため、粘土払いを選べません。".into());
                }
                if !use_clay && payload["can_wood"] != true {
                    return Err("木材が足りないため、木材払いを選べません。".into());
                }
                PendingResolution::Custom {
                    payload: json!({"use_clay": use_clay}),
                }
            }
            PendingKind::Custom { source_card, .. }
                if source_card == "E106" && pending.player == 0 =>
            {
                e106_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { source_card, .. }
                if source_card == "B167"
                    && pending.player == 0
                    && input["decision_id"].as_u64() == Some(pending.id) =>
            {
                b167_answer(input, pending.id)?
            }
            PendingKind::Custom { source_card, .. } if source_card == "E097" => {
                let offer = e097_web_offer(&self.game, pending, pending.id)
                    .ok_or("not the current Beneficiary choice")?;
                e097_web_answer(input, &offer)?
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
            PendingKind::RenovationExchange { .. }
                if matches!(
                    &pending.continuation,
                    crate::pending::Continuation::FreeRenovation { .. }
                ) =>
            {
                check_construction_id(input, pending.id)?;
                PendingResolution::RenovationExchange {
                    confirmed: input["confirmed"]
                        .as_bool()
                        .ok_or("confirmed is required")?,
                }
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
            } if (source_card == "A149" && *trigger_space == Space::TravelingPlayers)
                || source_card == "D014" =>
            {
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
            PendingKind::Custom { payload, .. }
                if payload["type"] == "before_worker_gain_or_exchange" =>
            {
                before_worker_gain_or_exchange_answer(input, pending.id)?
            }
            PendingKind::Custom { .. } if a092_offer(pending, pending.id).is_some() => {
                a092_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if a076_offer(pending, pending.id).is_some() => {
                a076_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. }
                if c103_round_start_exchange_offer(pending, pending.id).is_some() =>
            {
                c103_round_start_exchange_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. }
                if b085_center_stable_offer(pending, pending.id).is_some() =>
            {
                b085_center_stable_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if d092_growth_offer(pending, pending.id).is_some() => {
                check_construction_id(input, pending.id)?;
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("追加効果を受諾するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
                }
            }
            PendingKind::Custom { .. } if a027_oven_offer(pending, pending.id).is_some() => {
                a027_oven_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if b003_moonshine_view(pending, pending.id).is_some() => {
                b003_moonshine_answer(input, pending.id)?
            }
            PendingKind::Custom { .. } if b009_choice_view(pending, pending.id).is_some() => {
                b009_choice_answer(input, pending.id)?
            }
            PendingKind::Custom { .. }
                if after_worker_optional_offer(pending, pending.id).is_some() =>
            {
                after_worker_optional_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if e053_boar_spear_offer(pending, pending.id).is_some() => {
                e053_boar_spear_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if e103_wolf_take_offer(pending, pending.id).is_some() => {
                e103_wolf_take_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if c142_bundle_offer(pending, pending.id).is_some() => {
                check_construction_id(input, pending.id)?;
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("てき屋の受諾か辞退を選んでください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
                }
            }
            PendingKind::Custom { .. }
                if b152_junior_artist_offer(pending, pending.id).is_some() =>
            {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("B152 の移動を行うか辞退してください。")?;
                if !confirmed {
                    PendingResolution::Custom {
                        payload: json!({"confirmed": false}),
                    }
                } else {
                    let offer = b152_junior_artist_offer(pending, pending.id)
                        .ok_or("B152 の選択を確認できません。")?;
                    let target = input
                        .get("target_space")
                        .cloned()
                        .or_else(|| {
                            offer["targets"]
                                .as_array()
                                .and_then(|targets| targets.first().cloned())
                        })
                        .ok_or("移動先のスペースを選んでください。")?;
                    let mut payload = json!({"confirmed": true, "target_space": target});
                    if let Some(detail) = input.get("detail").filter(|value| !value.is_null()) {
                        payload["detail"] = detail.clone();
                    }
                    PendingResolution::Custom { payload }
                }
            }
            PendingKind::Custom { .. } if b150_move_offer_view(pending, pending.id).is_some() => {
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("B150 の移動を行うか辞退してください。")?;
                let mut payload = json!({"confirmed": confirmed});
                if confirmed {
                    if let Some(detail) = input.get("detail").filter(|value| !value.is_null()) {
                        payload["detail"] = detail.clone();
                    }
                }
                PendingResolution::Custom { payload }
            }
            PendingKind::Custom { .. }
                if animal_teacher_offer(&self.game, pending.id).is_some() =>
            {
                check_construction_id(input, pending.id)?;
                let offer = animal_teacher_offer(&self.game, pending.id)
                    .ok_or("現在の動物訓練士の選択ではありません。")?;
                let payload = match input.get("option") {
                    Some(Value::Null) => json!({"confirmed": false}),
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
            PendingKind::Custom { .. }
                if a137_take_other_accumulation_offer(pending, pending.id).is_some() =>
            {
                a137_take_other_accumulation_answer(input, pending, pending.id)?
            }
            PendingKind::Custom { .. }
                if a147_animal_purchase_offer(&self.game, pending.id).is_some() =>
            {
                a147_animal_purchase_answer(&self.game, input, pending, pending.id)?
            }
            PendingKind::Custom { .. } if pending.is_c003_offer() => {
                if input.get("decision_id").and_then(Value::as_u64) != Some(pending.id) {
                    return Err(
                        "現在の追加配置選択ではありません。画面を再表示してください。".into(),
                    );
                }
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("馬車旅行の追加配置を受諾するか辞退します。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
                }
            }
            // C022 籠椅子 (Basket Chair): the live work-phase offer of the
            // first-person move. `apply_c022_basket_chair` (inside the resume
            // transaction) re-validates the owner, the played card and the
            // offered origin space, so this arm only parses the answer for
            // the human owner's own offer.
            PendingKind::Custom { .. } if pending.is_c022_offer() && pending.player == 0 => {
                check_construction_id(input, pending.id)?;
                let confirmed = input
                    .get("confirmed")
                    .and_then(Value::as_bool)
                    .ok_or("籠椅子の移動を受諾するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({"confirmed": confirmed}),
                }
            }
            PendingKind::SpendResource {
                options, optional, ..
            } => {
                check_construction_id(input, pending.id)?;
                let option_index: Option<usize> = match input.get("option_index") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(
                        serde_json::from_value(v.clone())
                            .map_err(|e| format!("invalid spend_resource option_index: {e}"))?,
                    ),
                };
                if option_index.is_some_and(|index| index >= options.len()) {
                    return Err("提示された資源交換を選んでください。".into());
                }
                if option_index.is_none() && !*optional {
                    return Err("この資源交換は辞退できません。".into());
                }
                PendingResolution::SpendResource { option_index }
            }
            PendingKind::ChooseGain { options, .. } if input.get("gain_index").is_some() => {
                check_construction_id(input, pending.id)?;
                let index = input["gain_index"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("得る品物を選んでください。")?;
                let chosen = options
                    .get(index)
                    .cloned()
                    .ok_or("提示された品物を選んでください。")?;
                PendingResolution::ChooseGain { chosen }
            }
            PendingKind::A097ReplaceBakeBreadWithFreeOccupation { .. } => {
                // A097 has no Web presentation yet; the Web submit path
                // declines the replacement (the Bake Bread proceeds),
                // mirroring the headless default resolution.
                PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail: None }
            }
            PendingKind::SowOneField { options, .. } => {
                check_construction_id(input, pending.id)?;
                let option = input
                    .get("sow_one_field_option")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or("種まきする畑と作物を選んでください。")?;
                if option >= options.len() {
                    return Err("提示された畑と作物を選んでください。".into());
                }
                PendingResolution::SowOneField { option }
            }
            PendingKind::A111RoomBuildRoundFood { .. } => {
                check_construction_id(input, pending.id)?;
                let accept = input
                    .get("a111_place_food")
                    .and_then(Value::as_bool)
                    .ok_or("食料を置くか辞退するかを選んでください。")?;
                PendingResolution::A111RoomBuildRoundFood { accept }
            }
            PendingKind::GrantedAction {
                source_card,
                action: crate::turn_flow_ops::GrantedActionKind::PlayMinorImprovement,
                ..
            } if pending.player == 0 && source_card == "B131" => {
                b131_minor_answer(&self.game, input, pending.id)?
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
mod tests;

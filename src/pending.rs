//! PendingDecision — interruptible player choices with save/restore/resume integrity.
//!
//! When an effect requires a player decision (e.g., choose gain, choose payment),
//! the engine creates a PendingDecision, pauses execution, and waits for the
//! player (or AI) to resolve it. The decision context is serialized so that
//! save/load/resume produces identical state hashes.

use crate::breeding::BreedingPlan;
use crate::card_events::TriggerPhase;
use crate::engine::Action;
use crate::harvest::FeedingPlan;
use crate::model::{Good, Player, Space};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Unique ID for a pending decision (monotonically increasing).
pub type DecisionId = u64;

/// Outcome of one engine transition (Issue #268: a pause is a distinct
/// outcome, not an `Err("pending decision")` sentinel).
///
/// `apply` returns [`Transition::Completed`] when the whole action —
/// including its card-effect chain — is applied and committed. It returns
/// [`Transition::Paused`] when a card effect interrupted the chain: the
/// mid-action state IS committed (with the decision stored in
/// `Game::pending`), and the remainder runs after `resolve_pending`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transition {
    /// Fully applied; no decision outstanding.
    Completed,
    /// Paused: the carried decision is stored on the game and awaits
    /// `resolve_pending`.
    Paused(Box<PendingDecision>),
}

/// Where in a card's effect list a pause occurred, so the resumed scan can
/// skip everything up to and including this position (Issue #268). The
/// indices address the same scan order the dispatcher used: `card_index`
/// over the acting player's `played_cards`, `effect_index` over that
/// card's `effects`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChainPosition {
    pub card_index: usize,
    pub effect_index: usize,
}

/// One dispatcher of the post-work effect chain. The pause/resume contract
/// in this issue covers the post-work chain; other dispatch sites surface
/// typed errors instead (they never half-commit a decision).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChainStep {
    AfterHarvestBake,
    AfterBakeBread,
    AfterClayConstruction,
    AfterWorker,
    AfterCardPlay,
    AfterMinorFromHand,
    /// All card dispatch has finished; commit the placement and continue the round.
    FinishPlacement,
}

/// Which stage of the pre-work interruption chain (`Continuation::BeforeWork`)
/// will run next after the current pre-work pending decision resolves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeforeWorkStage {
    /// Acting player's own space-based pre-work triggers.
    #[default]
    Actor,
    /// Acting player's own `before_bake_bread` optional triggers (e.g., D066 陶磁器).
    ActorBake,
    /// Other players' pre-work triggers, scanned in seat order starting from `next_owner`.
    OtherPlayers,
}

/// Where the post-work chain paused: which dispatcher step, which phase
/// inside that step, and the effect position to resume strictly after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostWorkResume {
    pub step: ChainStep,
    pub phase: TriggerPhase,
    pub after: ChainPosition,
    /// Explicit resume state (PR #352 Round 2 P0-2/P1-1): when `true`, this
    /// continuation was created by a SECOND pause during `resume_post_work`,
    /// i.e. the action's space is already in `used` and its worker already
    /// counted by the first segment of the same logical move. The resume then
    /// (a) passes the space guard through this explicit state instead of a
    /// blanket "used" bypass and (b) does not re-apply the space/worker
    /// bookkeeping. `false` (the default for pre-existing saves) means the
    /// first segment: the space must still be revealed/unused and the
    /// bookkeeping happens here.
    #[serde(default)]
    pub space_applied: bool,
}

/// Public board inputs to worker effects, captured before placement collects goods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementSnapshot {
    pub ordinal: u8,
    pub accumulations: BTreeMap<crate::model::Space, u32>,
    pub animal_accumulations: BTreeMap<crate::model::Space, u32>,
}

// The internally tagged Continuation buffers the player's map keys as
// strings. Let JSON decode the snapshot again so numeric keys (notably
// round_space_deliveries) get the same validation as on the live board.
fn deserialize_previous_player<'de, D>(deserializer: D) -> Result<Player, D::Error>
where
    D: serde::Deserializer<'de>,
{
    if !deserializer.is_human_readable() {
        return Player::deserialize(deserializer);
    }
    let snapshot = serde_json::Value::deserialize(deserializer)?;
    serde_json::from_value(snapshot).map_err(serde::de::Error::custom)
}

fn deserialize_boxed_previous_player<'de, D>(deserializer: D) -> Result<Box<Player>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_previous_player(deserializer).map(Box::new)
}

/// The remainder of a work action interrupted by a pending decision
/// (Issue #268). Everything the resumed execution needs is frozen here
/// because the committed pause state no longer contains it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkCompletion {
    /// The action whose effect chain paused. Its space is not yet in
    /// `used` and its worker not yet counted: both happen at completion.
    pub action: Action,
    /// Pre-action snapshot of the acting player. The clay-construction
    /// trigger compares against it, so it must survive the pause.
    #[serde(deserialize_with = "deserialize_previous_player")]
    pub previous_player: Player,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementSnapshot>,
    /// Explicit feeding plans supplied to the original apply. `None` means
    /// the resumed completion generates plans with the default policy
    /// (`SimpleHarvestDetails`); the policy object itself is not
    /// serialized.
    pub harvest_plans: Option<Vec<FeedingPlan>>,
    /// Explicit breeding plans, same contract as `harvest_plans`.
    pub breeding_plans: Option<Vec<BreedingPlan>>,
    /// The worker detail did not contain the D095 oven purchase's baking plan:
    /// retain just the fact that it baked before any later card pause.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub site_manager_baked: bool,
    /// Pre-action state hash for the work event's `before` field when the
    /// game records events; empty string otherwise.
    pub logged_before: String,
}

/// What to execute after the decision resolves (Issue #268 typed
/// continuation). `None` covers decisions created outside the transactional
/// action path (direct injection, legacy saves): resolving them applies the
/// choice and nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Continuation {
    /// No engine chain to resume.
    #[default]
    None,
    /// Resume the post-work card chain from `resume`, then finish the
    /// paused work action described by `completion`.
    PostWork {
        player: usize,
        resume: PostWorkResume,
        completion: Box<WorkCompletion>,
    },
    /// Continue resolving reservations due at this round's start.
    RoundSpace,
    /// Resume queued round-boundary optional choices / action grants (Issue #712).
    RoundBoundary(Box<crate::round_boundary::RoundBoundaryContinuation>),
    /// Resume before-work card triggers from `next_card_index`, then execute
    /// the paused work action (`completion.action`) and its post-work chain.
    BeforeWork {
        player: usize,
        #[serde(default)]
        stage: BeforeWorkStage,
        #[serde(default)]
        next_owner: usize,
        #[serde(default)]
        next_card_index: usize,
        completion: Box<WorkCompletion>,
    },
    /// Resume a paused returning-home / round-end effect queue (Issues #633 & #685).
    ReturningHome(Box<crate::returning_home::ReturningHomeContinuation>),
    /// Resume queued harvest-phase decision windows and finish the remaining
    /// harvest, round-end dispatch, and round transition (Issue #871).
    HarvestWindow(Box<crate::harvest_window_and_adjacency::HarvestWindowContinuation>),
    /// The field phase is settled; obtain new inputs before resuming the harvest.
    HarvestReplan(Box<crate::harvest::HarvestReplanContinuation>),
    /// Complete the ordinary renovation effect phases without consuming a worker.
    FreeRenovation {
        player: usize,
        #[serde(deserialize_with = "deserialize_boxed_previous_player")]
        previous: Box<Player>,
        resume_interrupt: bool,
    },
}

/// The kind of decision pending.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PendingKind {
    /// E148 怠け者 (Lazybones): on play, choose up to `max_stables` distinct
    /// spaces from `candidate_spaces` (`GrainSeeds`, `Farmland`, `DayLaborer`,
    /// `FarmExpansion`) on which to place unbuilt stables from personal supply.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    ReserveStablesOnActionSpaces {
        source_card: String,
        candidate_spaces: Vec<Space>,
        max_stables: usize,
    },
    /// E148 怠け者 (Lazybones): when another player uses one of the reserved
    /// action spaces while the owner has at least one legal stable site
    /// (`Empty` or unstabled `Pasture`), place that stable onto a chosen site
    /// in `valid_sites` at 0 wood cost (mandatory).
    PlaceTriggeredReservedStable {
        source_card: String,
        trigger_space: Space,
        valid_sites: Vec<usize>,
    },
    /// Choose which good to gain and how much (e.g., "gain 1 food or 1 wood").
    ChooseGain {
        /// Source card ID that triggered this decision.
        source_card: String,
        /// Available options.
        options: Vec<GainOption>,
    },
    /// Choose how to pay a cost (e.g., "pay 3 wood or 2 wood + 1 stone").
    ChoosePayment {
        /// Card ID being played/purchased.
        card_id: String,
        /// Payment options.
        options: Vec<PaymentOption>,
    },
    /// Delayed well relief choice (public information per rules).
    /// Finding A from PR #265: delayed_well is hidden ledger but well purchases
    /// are PUBLIC actions. The schedule is mirrored in Observation.
    DelayedWellRelief {
        /// Round when food is granted.
        round: u8,
        /// Players who receive food (public knowledge).
        recipients: Vec<usize>,
    },
    /// Choose the order of simultaneous trigger resolution (2016 Lookout p.8).
    /// When multiple card effects trigger simultaneously in After/Interrupt phase,
    /// the active player chooses the resolution order.
    ChooseTriggerOrder {
        /// The phase in which triggers fire.
        phase: TriggerPhase,
        /// The trigger site (event kind) where the triggers originated.
        /// Defaults to WorkerPlaced for backward compatibility with saves
        /// that lack this field; resume-time validation ensures the site
        /// matches the actual execution context.
        #[serde(default = "EventKind::default")]
        site: EventKind,
        /// The triggerable effects: (card_id, effect_index, effect_description).
        triggers: Vec<(String, usize, String)>,
    },
    /// Generic extensible decision for future effects.
    Custom {
        source_card: String,
        /// Opaque payload for the specific effect.
        payload: serde_json::Value,
    },
    /// Choose how to place animals gained from a card effect (C083/C147).
    /// The player provides an AnimalPlan for exact placement.
    ChooseAnimalPlacement {
        /// Source card ID that triggered this decision.
        source_card: String,
        /// The animal type being placed.
        animal: crate::model::Animal,
        /// Total amount of animals to place.
        amount: u32,
    },
    /// A015 Carpenter's Axe: choose where to build a stable (costs 1 wood).
    BuildStable {
        /// Source card ID (always "A015").
        source_card: String,
        /// Valid farm indices where a stable can be built.
        valid_sites: Vec<usize>,
        /// Wood cost to build the stable.
        wood_cost: u32,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
    },
    /// A018 Wheel Plow: choose which fields to plow.
    PlowFields {
        /// Source card ID (always "A018").
        source_card: String,
        /// Valid farm indices where fields can be plowed.
        valid_sites: Vec<usize>,
        /// Number of fields to plow.
        amount: u32,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
        /// Whether this is the first (and only) use this game.
        once_per_game: bool,
        /// Optional resource cost charged only when the player accepts and plows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<(Good, u32)>,
    },
    /// Choose a payable improvement offered by a card (A023 or A139).
    ImprovementAction {
        /// Source card ID.
        source_card: String,
        /// Available major improvements with their market indices and costs.
        available_improvements: Vec<ImprovementOption>,
        /// Available minor improvements in the owner's hand. A023 grants the
        /// printed Major or Minor Improvement action; these follow the major
        /// candidates in the shared `improvement_index` choice space.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        available_minors: Vec<MinorImprovementOption>,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
        /// Whether the improvement must cost at least 1 stone.
        must_spend_stone: bool,
    },
    /// A024 Threshing Board: additional Bake Bread action.
    BakeBread {
        /// Source card ID (always "A024").
        source_card: String,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
    },
    /// B016 解体ハンマー (Mining Hammer): after a renovation the owner MAY build
    /// `free_stables` stables without paying wood. The decision carries the farm
    /// cells that were legal stable sites when the renovation resolved; the
    /// player answers with one cell or declines. Appended at the enum tail so
    /// pre-B016 saves keep loading.
    AfterRenovationBuildStable {
        /// Source card ID that triggered this decision.
        source_card: String,
        /// Stable constructions the printed effect still owes the owner.
        free_stables: u32,
        /// Legal stable sites computed when the decision was created.
        cells: Vec<usize>,
    },
    /// The owner chooses which of their simultaneous reservations resolves.
    RoundSpace {
        round: u8,
        entries: Vec<crate::model::RoundSpaceDelivery>,
    },
    /// Immediately before executing a work/bake action, the actor may pay
    /// `pay_amount` of `pay_good` to gain `gain_amount` of `gain_good`
    /// (e.g., D066 陶磁器).
    BeforeWorkerExchange {
        source_card: String,
        pay_good: Good,
        pay_amount: u32,
        gain_good: Good,
        gain_amount: u32,
        /// Headless one-shot `apply` default: true only when the actor needs
        /// the bought grain to execute Grain Utilization with 0 grain in hand.
        #[serde(default)]
        auto_take: bool,
    },
    /// A149 House Artist: choose an ordered sequence of room sites for the
    /// additional Build Rooms action. `valid_sites` includes cells reachable
    /// during one sequential action; the resolver re-checks adjacency and
    /// affordability after every room. An empty sequence declines the
    /// optional action. `default_sites` is the legal deterministic one-shot
    /// default recorded when the pending decision is created.
    BuildRooms {
        source_card: String,
        valid_sites: Vec<usize>,
        default_sites: Vec<usize>,
        reed_discount_per_room: u32,
        trigger_space: crate::model::Space,
    },
    /// Card-triggered optional `operation: renovate` (e.g., A013 Renovation
    /// Company): owner chooses whether to renovate under `cost` (and optional
    /// `target_house` constraint). Appended at the enum tail for save
    /// compatibility.
    Renovate {
        source_card: String,
        cost: crate::cards::RenovateCost,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_house: Option<crate::model::House>,
    },
    /// D066: before baking, choose whether to make one printed exchange.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    BeforeBakeBreadOptionalExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// C061: after baking, choose whether to make one printed exchange.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    AfterBakeBreadOptionalExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// Harvest-phase optional decision window (Issue #871, e.g. D129 Lumber
    /// Virtuoso): optionally discard resources down to `keep_max` and/or take
    /// an exclusive follow-up action at normal cost.
    HarvestDecisionWindow(Box<crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload>),
    /// D003: legal choices for one optional planting.
    FurrowsSow {
        options: Vec<crate::engine::Plant>,
    },
    /// A wood-for-reed option is affordable. Never spend wood as a default.
    RenovationPayment {
        source_card: String,
        cost: crate::cards::RenovateCost,
        target_house: Option<crate::model::House>,
        ordinary: bool,
    },
    /// Confirm feeding plans for the actual post-exchange board.
    HarvestFeedingPlans,
    /// Confirm birth destinations for the actual post-feeding board.
    HarvestBreedingPlans,
    /// E138 家畜の専門家 (Livestock Expert): choose 1 livestock species and
    /// immediately gain animals of that species equal to its pre-effect
    /// count. Appended at the enum tail so existing saves keep their
    /// variant bytes.
    ChooseAnimalDouble {
        source_card: String,
        options: Vec<(crate::model::Animal, u32)>,
    },
    /// D095: the purchase is required when an option exists.
    SiteManagerPurchase {
        options: Vec<SiteManagerOption>,
    },
    FinalHarvestBonus {
        card_id: String,
        maximum: u32,
    },
    /// A095 釣り師 (Angler): the granted "Major or Minor Improvement" action.
    /// Like [`PendingKind::ImprovementAction`] (A023), this decision offers
    /// majors standing in the improvement market and minor improvements in
    /// the owner's hand (minors are `CardDefinition`s, not market entries).
    /// A023 additionally filters either kind by its required stone payment.
    /// `None` (an explicit decline) is a legal answer only when
    /// `declinable` is set — the spec's `optional: false` action is
    /// mandatory, but an action with no legal candidate must still resolve
    /// without pausing (A023 precedent). Appended at the enum tail so
    /// pre-A095 saves keep loading.
    MajorOrMinorImprovementAction {
        /// Source card ID (`"A095"`, or `"C072"` for its play-time grant).
        source_card: String,
        /// Majors from the market and minors from the owner's hand, in offer
        /// order. The chosen position addresses this list; the entry itself
        /// names its improvement by stable ID / hand card ID, so a stale
        /// decision can never play a different improvement.
        options: Vec<MajorOrMinorOption>,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
        /// Whether an empty answer (decline) is accepted.
        declinable: bool,
    },
    /// A115 森林官 (Chief Forester): the granted "Sow" action for exactly one
    /// field. `options` lists every legal (field, crop) planting the owner
    /// can pay for at offer time, each named by its farm cell; the resolver
    /// re-runs the canonical `engine::sow` on the named cell, so a stale or
    /// tampered decision is refused instead of silently planting elsewhere.
    /// The printed action is mandatory (spec `optional: false`) and an action
    /// with no legal candidate resolves without pausing (A023/A095
    /// precedent), so there is no decline channel. Appended at the enum tail
    /// so pre-A115 saves keep loading.
    SowOneField {
        /// Source card ID (always `"A115"`).
        source_card: String,
        /// Offered plantings in offer order. The resolution addresses this
        /// list by position, so a stale decision can never plant something
        /// the offer did not contain.
        options: Vec<crate::engine::Plant>,
        /// The wood accumulation space that triggered the effect.
        trigger_space: crate::model::Space,
    },
    /// Optional return of built farm stables back to supply (e.g., E076 Timber
    /// Pile; `docs/vocab-design/fence-stable-livestock-six-cards.md` D-4 / §5.5).
    /// `valid_sites` holds the farm cell indices carrying stables when the
    /// decision was created; an empty resolution declines the effect.
    /// Appended at the enum tail so pre-existing saves keep loading.
    ReturnStables {
        source_card: String,
        valid_sites: Vec<usize>,
        max: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gain_per_stable: Option<(Good, u32)>,
    },
    /// Reusable `operation: spend_resource` decision: the owner may choose one
    /// of the pre-evaluated affordable `options` (by index) or decline (`None`
    /// when `optional == true`). Appended at the enum tail so pre-SpendResource
    /// saves keep loading.
    SpendResource {
        source_card: String,
        options: Vec<crate::cards::ResolvedSpendOption>,
        optional: bool,
    },
    /// E115 種の下僕 (Seed Servant): an additional Bake Bread / Sow action
    /// granted after the owner uses a matching action space
    /// (`CardEffect::GrantActionAfterSpace`). The handler only opens this
    /// decision when the granted action is currently performable; the
    /// owner accepts it with a matching `Detail` or declines it when
    /// `optional`. Appended at the enum tail so pre-E115 saves keep loading.
    GrantedAction {
        /// Source card ID that granted the action (e.g. `"E115"`).
        source_card: String,
        /// The granted action kind.
        action: crate::turn_flow_ops::GrantedActionKind,
        /// The action space whose use triggered this decision.
        trigger_space: crate::model::Space,
        /// Whether the owner may decline the granted action.
        optional: bool,
    },
    /// E015 釘入れかご (Nail Basket): after the owner uses one of the
    /// printed wood accumulation spaces, the owner may pay 1 stone from
    /// supply onto that space and take a Build Fences action
    /// (`CardEffect::AfterWorkerSpacePlaceStoneBuildFences`). The handler
    /// only opens this decision when the stone is payable and the farm is
    /// fenceable; the owner answers with a Build Fences `Detail` or
    /// declines (`detail: None` — the printed "may"). Appended at the
    /// enum tail so pre-E015 saves keep loading.
    AfterWorkerPlaceStoneBuildFences {
        /// Source card ID that opened this decision (always `"E015"`).
        source_card: String,
        /// The wood accumulation space whose use triggered the decision;
        /// the stone is placed onto this space.
        trigger_space: crate::model::Space,
    },
    /// B026 耕地の垣根 (Agrarian Fences): after the owner uses Grain
    /// Utilization, they may take a Build Fences action at the normal cost
    /// in place of one of the space's two printed actions
    /// (`CardEffect::AfterWorkerSpaceBuildFencesReplacement`). The handler
    /// only opens this decision when the use still had an action to
    /// replace (it did not sow AND bake) and the farm is fenceable; the
    /// owner answers with a Build Fences `Detail` or declines (`detail:
    /// None` — the printed "may"). No stone is paid; the fences cost their
    /// normal wood. Appended at the enum tail so pre-B026 saves keep
    /// loading.
    AfterWorkerBuildFencesReplacement {
        /// Source card ID that opened this decision (always `"B026"`).
        source_card: String,
        /// The action space whose use triggered the decision (always
        /// `Space::GrainUtilization` for the printed card).
        trigger_space: crate::model::Space,
    },
    /// E146 転売人 (Reseller): the once-per-game offer to gain the printed
    /// cost of the improvement that was just played or built, from the
    /// general supply. `gains` lists the confirmed printable components
    /// (building resources and food) at offer time.
    AfterImprovementPrintedCostGain {
        /// Source card ID that triggered this decision (always "E146").
        source_card: String,
        /// Identifier of the triggering improvement: a major improvement id
        /// (e.g. "Hearth5") or the minor improvement card id (e.g. "A015").
        improvement: String,
        /// Confirmed printable cost components offered from the general
        /// supply. Empty never occurs (offers with nothing to gain are not
        /// created).
        gains: Vec<(Good, u32)>,
    },
    /// C125 夜間労働者 (Nightworker): offered at the start of each work phase
    /// to the first owner (in seat order) of
    /// `PassiveRule::BeforeWorkPhaseWorkerPlacement` who has a free worker
    /// and at least one eligible accumulation space. `options` lists the
    /// spaces eligible at creation time: accumulation spaces of a building
    /// material (wood/clay/reed/stone) whose count in the owner's personal
    /// supply is 0, that are free to enter. Resolving with `Some(space)`
    /// takes that space's whole accumulation into the owner's supply and
    /// places one person there against the normal worker quota; `None`
    /// declines and changes nothing. Appended at the enum tail so saves
    /// written before C125 keep loading.
    BeforeWorkPhaseWorkerPlacement {
        /// Source card ID (always "C125").
        source_card: String,
        /// Eligible accumulation spaces when the offer was created.
        options: Vec<crate::model::Space>,
    },
    /// B015 工作台 (Carpenter's Bench): after the owner uses one of the
    /// printed wood accumulation spaces, they may build exactly one NEW
    /// pasture paying only with the wood that use paid out, one fence
    /// segment free
    /// (`CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood`). The
    /// handler only opens this decision when at least one legal new
    /// single-cell pasture fits the gained-wood budget; the owner answers
    /// with a one-region Build Fences `Detail` or declines (`detail: None`
    /// — the printed "may"). Appended at the enum tail so pre-B015 saves
    /// keep loading.
    AfterWorkerBuildPastureFromGainedWood {
        /// Source card ID that opened this decision (always `"B015"`).
        source_card: String,
        /// The wood accumulation space whose use triggered the decision.
        trigger_space: crate::model::Space,
        /// Wood the trigger use paid out to the owner (pre-placement
        /// snapshot delta); the accepted build may not spend more.
        wood_budget: u32,
        /// Free fence segments the printed text grants (1).
        free_fence_segments: u32,
    },
    /// B027 工具箱 (Toolbox): after the owner's work-phase turn in which at
    /// least 1 room, stable or fence was built, the owner MAY build one of
    /// the market's Joinery / Pottery / Basketmaker's Workshop at its normal
    /// cost (`CardEffect::AfterTurnBuildWorkshopGrant`). The decision carries
    /// the printed workshops that stood in the improvement market when the
    /// offer opened (each is a single copy); the owner answers with one
    /// position or declines. Appended at the enum tail so pre-B027 saves
    /// keep loading.
    AfterTurnBuildWorkshop {
        /// Source card ID (always "B027").
        source_card: String,
        /// Workshops offered from the improvement market at decision
        /// creation, in the printed closed-list order.
        options: Vec<crate::model::Improvement>,
    },
    /// D027 再教育 (Retraining): at the end of the owner's work-phase turn in
    /// which their house material changed, the owner MAY exchange their
    /// 家具製作所 (Joinery) for the market's 製陶所 (Pottery), or their
    /// 製陶所 (Pottery) for the market's カゴ製作所 (Basketmaker's Workshop)
    /// (`CardEffect::AfterTurnRetrainingSwapOffer`). The decision carries the
    /// printed swaps whose source the owner held and whose target stood in
    /// the improvement market when the offer opened (each is a single copy);
    /// the owner answers with one position or declines. Appended at the enum
    /// tail so pre-D027 saves keep loading.
    AfterTurnRetrainingSwapOffer {
        /// Source card ID (always `\"D027\"`).
        source_card: String,
        /// Offered exchanges at decision creation, in the printed order
        /// (Joinery→Pottery before Pottery→Basketry).
        options: Vec<crate::anytime_free_action_ops::RetrainingSwap>,
    },
    /// B028 林学教育 (Forestry Studies): after the owner uses the printed
    /// Forest accumulation space, the owner may return 2 wood from supply
    /// onto that space and play 1 occupation from hand without paying its
    /// occupation cost (`CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation`).
    /// The handler only opens this decision when the wood is payable and an
    /// occupation from hand is playable; the owner answers with an
    /// occupation-play `Detail` or declines (`detail: None` — the printed
    /// 「木材2をそのスペースに戻せば…出せる」 "may"). Appended at the enum
    /// tail so pre-B028 saves keep loading.
    AfterWorkerPlaceWoodPlayOccupation {
        /// Source card ID that opened this decision (always `"B028"`).
        source_card: String,
        /// The Forest accumulation space whose use triggered the decision;
        /// the returned wood is placed onto this space.
        trigger_space: crate::model::Space,
    },
    /// A131 工芸指南 (Craft Teacher): each time the owner builds one of the
    /// printed 家具製作所 (Joinery) / 製陶所 (Pottery) / カゴ製作所
    /// (Basketmaker's Workshop) major improvements, the owner MAY play up to
    /// 2 occupations from hand without paying the occupation cost
    /// (`CardEffect::AfterCraftMajorImprovementPlayOccupations`). The
    /// handler only opens this decision when a hand occupation is playable
    /// at fee 0; the owner answers with an occupation-play `Detail` or
    /// declines (`detail: None` — the printed 「〜出せる」 may).
    /// `plays_remaining` counts the plays this build still owes INCLUDING
    /// the play this decision offers (2 on the first offer of one build): a
    /// confirmed play queues the follow-up offer while plays remain and a
    /// playable hand occupation exists (E167 酪農家 queue pattern). Appended
    /// at the enum tail so pre-A131 saves keep loading.
    AfterCraftImprovementPlayOccupation {
        /// Source card ID that opened this decision (always `"A131"`).
        source_card: String,
        /// Free occupation plays this build still owes, including the play
        /// this decision offers.
        plays_remaining: u32,
    },
    /// A048 削り馬 (Shaving Horse): after depositing 1 or more wood into the
    /// owner's supply leaving 5..=6 wood, the owner MAY exchange 1 wood for
    /// 3 food (`CardEffect::AfterWoodDepositThresholdExchange`). At 7+ wood
    /// the exchange is mandatory and resolves immediately without opening
    /// this decision. Appended at the enum tail so pre-A048 saves keep
    /// loading.
    AfterWoodDepositThresholdExchange {
        /// Source card ID (always `"A048"`).
        source_card: String,
        /// Amount of wood deposited by the triggering event.
        wood_deposited: u32,
        /// Owner's wood stock immediately after the deposit.
        wood_after: u32,
    },
    /// Work phase end optional-action offer (Issue #2168 / old Issue #1949
    /// split 1/2): the player chooses whether to execute the granted free
    /// action at the end of the work phase. The decision carries only the
    /// free action; presentation and application wiring are split 2/2.
    /// Appended at the enum tail so pre-existing saves keep loading.
    WorkPhaseEndOptionalAction {
        source_card: String,
        action: crate::work_phase_end_triggers::FreeWorkPhaseEndAction,
    },
    /// C152 人形使い (Puppeteer): when another player uses Traveling Players,
    /// the owner may pay that player 1 food to immediately play an occupation
    /// without paying its occupation cost. `detail: None` declines (the
    /// printed optional); an occupation-play `Detail` accepts. Appended at
    /// the enum tail so pre-C152 saves keep loading.
    C152PuppeteerInterrupt {
        /// Source card ID (always `"C152"`).
        source_card: String,
        /// The seat of the player whose Traveling Players use triggered the
        /// interrupt; they receive the 1 food.
        actor_seat: usize,
    },
}

/// A single gain option.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GainOption {
    pub good: Good,
    pub amount: u32,
}

/// A single payment option (multiset of goods).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentOption {
    pub cost: BTreeMap<Good, u32>,
}

/// An available improvement option for a card-triggered purchase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprovementOption {
    /// Index in the improvement market.
    pub index: usize,
    /// Name/ID of the improvement.
    pub improvement_id: String,
    /// Cost of the improvement.
    pub cost: BTreeMap<Good, u32>,
    /// Whether this improvement costs at least 1 stone.
    pub costs_stone: bool,
}

/// An affordable minor improvement in the owner's hand, offered by A023.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinorImprovementOption {
    /// ID of the card in the owner's hand.
    pub card_id: String,
    /// Effective cost at the time the action was offered.
    pub cost: BTreeMap<Good, u32>,
}

/// A legal D095 market purchase and its exact payment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteManagerOption {
    pub improvement: crate::model::Improvement,
    pub mode: crate::engine::PurchaseMode,
    pub plan: crate::model::CostSubstitutionPlan,
    pub cost: BTreeMap<Good, u32>,
}

/// One candidate of a [`PendingKind::MajorOrMinorImprovementAction`] (A095).
/// A major improvement names the market entry by its STABLE `Improvement::id()`
/// (never by a market position: the market shrinks as improvements are bought,
/// so a stored position could name a different card); a minor improvement names
/// the hand card by ID. The engine re-resolves both against the live state at
/// resolution time, so a tampered or stale decision is refused instead of
/// silently playing something else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MajorOrMinorOption {
    /// A major improvement standing in the market, with the cost the owner
    /// would pay right now (discounts applied).
    Major {
        improvement_id: String,
        cost: BTreeMap<Good, u32>,
    },
    /// A minor improvement in the owner's hand, with the cost the owner would
    /// pay right now (discounts applied).
    Minor {
        card_id: String,
        cost: BTreeMap<Good, u32>,
    },
}

/// A pending decision awaiting resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDecision {
    pub id: DecisionId,
    pub player: usize,
    pub kind: PendingKind,
    /// State hash BEFORE the decision was created. Must match on resume.
    pub state_hash_before: String,
    /// Additional context for the resolver (e.g., which space triggered it).
    pub context: serde_json::Value,
    /// How to continue after resolution (Issue #268). Defaults to `None`
    /// so pre-#268 saves keep loading.
    #[serde(default)]
    pub continuation: Continuation,
}

/// Resolution provided by the player/AI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PendingResolution {
    /// Resolution for `ReserveStablesOnActionSpaces` (E148): subset of distinct
    /// spaces from `candidate_spaces` (size `0..=max_stables`).
    ReserveStablesOnActionSpaces {
        spaces: Vec<Space>,
    },
    /// Resolution for `PlaceTriggeredReservedStable` (E148): position into
    /// `valid_sites` where the free stable is placed (mandatory).
    PlaceTriggeredReservedStable {
        site_index: usize,
    },
    ChooseGain {
        chosen: GainOption,
    },
    ChoosePayment {
        chosen: PaymentOption,
    },
    DelayedWellRelief {
        confirmed: bool,
    },
    ChooseTriggerOrder {
        chosen_order: Vec<usize>,
    },
    Custom {
        payload: serde_json::Value,
    },
    ChooseAnimalPlacement {
        plan: crate::engine::AnimalPlan,
    },
    /// A015: chosen site index to build a stable, or `None` to decline the
    /// optional effect (spec A015 is `optional: true`).
    BuildStable {
        site_index: Option<usize>,
    },
    /// A018: chosen site indices to plow. Empty = decline the optional effect
    /// (spec A018 is `optional: true`); otherwise exactly `amount` sites.
    PlowFields {
        site_indices: Vec<usize>,
    },
    /// A023: chosen improvement index.
    ImprovementAction {
        improvement_index: usize,
    },
    /// A095: chosen candidate position in the offered `options` list, or
    /// `None` to decline (legal only for a declinable decision).
    MajorOrMinorImprovementAction {
        option: Option<usize>,
    },
    /// A115: chosen planting position in the offered `options` list. The
    /// granted one-field sow is mandatory and the handler only offers payable
    /// candidates, so there is no decline position.
    SowOneField {
        option: usize,
    },
    /// A024: confirmed to take the bake bread action.
    BakeBread {
        confirmed: bool,
    },
    /// B016 解体ハンマー stable placement: one of the offered farm cells, or
    /// `None` to decline the optional (printed "may") construction.
    AfterRenovationBuildStable {
        cell: Option<usize>,
    },
    /// `None` declines the optional action (goods are still collected).
    RoundSpace {
        entry: usize,
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for `BeforeWorkerExchange`: whether to perform the exchange
    /// before the action executes.
    BeforeWorkerExchange {
        take: bool,
    },
    /// A149 House Artist: ordered farm-cell indices for rooms built during the
    /// additional action. Empty declines the optional action; sites are
    /// revalidated against the evolving farm and resources at resolution time.
    BuildRooms {
        sites: Vec<usize>,
    },
    /// Card-triggered optional `operation: renovate`: `true` renovates,
    /// `false` declines.
    Renovate {
        confirmed: bool,
    },
    BeforeBakeBreadOptionalExchange {
        confirmed: bool,
    },
    AfterBakeBreadOptionalExchange {
        confirmed: bool,
    },
    /// Resolution for `PendingKind::ChooseAnimalDouble` (E138): the chosen
    /// species and an optional explicit `AnimalPlan` (defaults to the
    /// derived auto plan when `None`).
    ChooseAnimalDouble {
        animal: crate::model::Animal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        animal_plan: Option<crate::engine::AnimalPlan>,
    },
    /// Resolution for `PendingKind::HarvestDecisionWindow` (Issue #871).
    HarvestDecisionWindow {
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chosen_follow_up: Option<crate::harvest_window_and_adjacency::HarvestFollowUpAction>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sites: Vec<usize>,
    },
    /// Choose one offered planting or decline Furrows without spending seed.
    FurrowsSow {
        planting: Option<crate::engine::Plant>,
    },
    BuildRoomsWithWood {
        sites: Vec<usize>,
        wood_sites: Vec<usize>,
    },
    RenovateWithWood,
    /// Resolve a field bonus offer and explicitly request fresh harvest inputs.
    /// The old HarvestDecisionWindow response keeps the previously fixed plans.
    HarvestBonusAndRefreshPlans {
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    },
    HarvestFeedingPlans {
        plans: Vec<crate::harvest::FeedingPlan>,
    },
    HarvestBreedingPlans {
        plans: Vec<crate::breeding::BreedingPlan>,
    },
    SiteManagerPurchase {
        option_index: usize,
        baking: Vec<crate::engine::BakeAllocation>,
    },
    FinalHarvestBonus {
        count: u32,
    },
    /// Optional return of built farm stables back to supply (D-4 / §5.5).
    ReturnStables {
        site_indices: Vec<usize>,
    },
    /// Resolution for [`PendingKind::SpendResource`]: `Some(i)` executes
    /// `options[i]`; `None` declines when `optional == true`.
    SpendResource {
        option_index: Option<usize>,
    },
    /// Resolution for [`PendingKind::GrantedAction`]: `None` declines the
    /// optional granted action, `Some(detail)` executes it through the
    /// canonical engine baking / sow helpers.
    GrantedAction {
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::AfterWorkerPlaceStoneBuildFences`]:
    /// `None` declines the optional effect (nothing is paid or built);
    /// `Some(detail)` pays 1 stone onto the trigger space and executes the
    /// Build Fences construction through the canonical fencing helpers.
    AfterWorkerPlaceStoneBuildFences {
        /// `None` declines; a `Detail::Fence` / `Detail::FenceDetailed`
        /// (optionally wrapped in `Detail::WithCostSubstitution`) builds.
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::AfterWorkerBuildFencesReplacement`]:
    /// `None` declines the optional replacement (nothing is built);
    /// `Some(detail)` executes the Build Fences construction at the normal
    /// cost through the canonical fencing helpers (no stone payment).
    AfterWorkerBuildFencesReplacement {
        /// `None` declines; a `Detail::Fence` / `Detail::FenceDetailed`
        /// (optionally wrapped in `Detail::WithCostSubstitution`) builds.
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::AfterImprovementPrintedCostGain`]:
    /// `confirmed: true` gains every offered component from the general
    /// supply; `confirmed: false` declines. The once-per-game use is
    /// consumed when the offer is created, so declining gains nothing.
    AfterImprovementPrintedCostGain {
        confirmed: bool,
    },
    /// Resolution for [`PendingKind::BeforeWorkPhaseWorkerPlacement`]
    /// (C125 夜間労働者): `Some(space)` takes the offered placement,
    /// `None` declines.
    BeforeWorkPhaseWorkerPlacement {
        /// The offered space to place on, or `None` to decline.
        space: Option<crate::model::Space>,
    },
    /// Resolution for [`PendingKind::AfterWorkerBuildPastureFromGainedWood`]:
    /// `None` declines the optional effect (nothing is built or paid);
    /// `Some(detail)` builds exactly one new pasture from empty cells
    /// through the canonical fencing builder, with the printed free
    /// segment applied and the wood spend capped at the trigger use's
    /// payout.
    AfterWorkerBuildPastureFromGainedWood {
        /// `None` declines; a `Detail::Fence` / `Detail::FenceDetailed`
        /// carrying exactly one all-empty region builds.
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::AfterTurnBuildWorkshop`]: the chosen
    /// position builds that offered workshop at its normal cost through the
    /// canonical purchase; `None` declines the printed 「〜できる」.
    AfterTurnBuildWorkshop {
        /// `None` declines; `Some(i)` addresses the offered options.
        option: Option<usize>,
    },
    /// Resolution for [`PendingKind::AfterTurnRetrainingSwapOffer`]: the
    /// chosen position exchanges the offered source improvement for its
    /// printed target against the market; `None` declines the printed
    /// 「〜できる」.
    AfterTurnRetrainingSwapOffer {
        /// `None` declines; `Some(i)` addresses the offered swaps.
        option: Option<usize>,
    },
    /// Resolution for [`PendingKind::AfterWorkerPlaceWoodPlayOccupation`]:
    /// `None` declines the optional effect (nothing is returned or played);
    /// `Some(detail)` returns 2 wood onto the trigger space and plays the
    /// chosen occupation through the canonical occupation-play helper at
    /// fee 0.
    AfterWorkerPlaceWoodPlayOccupation {
        /// `None` declines; a `Detail::PlayOccupation` /
        /// `Detail::PlayOccupationChoice` plays the chosen occupation.
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::AfterCraftImprovementPlayOccupation`]
    /// (A131 工芸指南): `None` declines the optional effect (nothing is
    /// played); `Some(detail)` plays the chosen occupation through the
    /// canonical occupation-play helper at fee 0.
    AfterCraftImprovementPlayOccupation {
        /// `None` declines; a `Detail::PlayOccupation` /
        /// `Detail::PlayOccupationChoice` plays the chosen occupation.
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::AfterWoodDepositThresholdExchange`]:
    /// `true` exchanges 1 wood for 3 food; `false` declines (only legal when
    /// `wood_after < 7`).
    AfterWoodDepositThresholdExchange {
        exchange: bool,
    },
    /// Resolution for `PendingKind::WorkPhaseEndOptionalAction`: `true` means
    /// the player accepted the optional action; `false` declines.
    WorkPhaseEndOptionalAction {
        accepted: bool,
    },
    /// Resolution for [`PendingKind::C152PuppeteerInterrupt`] (C152
    /// 人形使い): `None` declines the printed optional; a `Detail::PlayOccupation`
    /// / `Detail::PlayOccupationChoice` accepts and plays the chosen
    /// occupation at fee 0 after the 1-food transfer.
    C152PuppeteerInterrupt {
        /// `None` declines; an occupation-play `Detail` accepts.
        detail: Option<crate::engine::Detail>,
    },
}

/// Optional single-field offers this Web editor can present. The formal engine
/// still validates the selected farm cell and payment at resolution time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OwnerPlowSource {
    SeedAlmanac,
    MolePlow,
    ReclamationPlow,
    MoldboardPlow,
}

impl OwnerPlowSource {
    pub(crate) fn offer(pending: &PendingDecision) -> Option<(Self, &[usize])> {
        let PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            once_per_game,
            trigger_space,
            cost,
        } = &pending.kind
        else {
            return None;
        };
        if valid_sites.is_empty() {
            return None;
        }
        let source = match (source_card.as_str(), cost, trigger_space, once_per_game) {
            ("E018", Some(crate::field_sow_special_ops::SEED_ALMANAC_PAYMENT), _, false) => {
                Self::SeedAlmanac
            }
            ("C020", None, Space::Farmland | Space::Cultivation, false) => Self::MolePlow,
            ("B019", None, Space::Farmland, false) => Self::MoldboardPlow,
            ("A017", None, Space::SheepMarket | Space::PigMarket | Space::CattleMarket, true) => {
                Self::ReclamationPlow
            }
            _ => return None,
        };
        Some((source, valid_sites))
    }
}

impl PendingDecision {
    /// A B109 occupation hook produces its offer while executing the action,
    /// before the engine has a completed action and state hash to stamp it.
    pub(crate) fn is_b109_occupation_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "B109"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("after_worker_optional")
                    && payload.get("action").and_then(serde_json::Value::as_str)
                        == Some("optional_food_per_occupation")
        )
    }

    /// The batch policy may decline C142's voluntary bundle. Check both the
    /// source and the dispatch context; an unrelated custom choice still has
    /// no default. Interactive callers continue to receive the decision.
    pub(crate) fn b166_purchase(&self) -> Option<(u32, Vec<crate::engine::AnimalPlan>)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card != "B166" || payload.get("type")?.as_str()? != "b166_cattle_purchase" {
            return None;
        }
        let cost = u32::try_from(payload.get("cost")?.as_u64()?).ok()?;
        let options = serde_json::from_value(payload.get("options")?.clone()).ok()?;
        Some((cost, options))
    }

    pub(crate) fn is_stock_protector_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B094" && payload["type"] == "b094_followup")
    }

    pub(crate) fn is_cord_maker_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "A142")
    }

    pub(crate) fn wares_salesman_options(&self) -> Option<&[GainOption]> {
        match &self.kind {
            PendingKind::ChooseGain {
                source_card,
                options,
            } if source_card == "E144" && self.context.get("converter").is_some() => Some(options),
            _ => None,
        }
    }

    /// E167 酪農家 (Dairy Crier): one affected player's independent
    /// sheep/food choice in the on-play queue stamped by `dispatch_play`.
    /// The decision belongs to the affected player (`pending.player`),
    /// never to the card owner acting for the table.
    pub(crate) fn is_e167_dairy_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "E167")
            && self.context.get("type").and_then(serde_json::Value::as_str)
                == Some("e167_dairy_crier")
    }

    /// A131 工芸指南 (Craft Teacher): one free-occupation-play offer of a
    /// build's up-to-2 grant. A confirmed play queues the follow-up offer
    /// (plays remaining), which suspends the owner's work step the same way
    /// the E167 queue does.
    pub(crate) fn is_a131_craft_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::AfterCraftImprovementPlayOccupation { source_card, .. }
                if source_card == "A131"
        )
    }

    pub(crate) fn headless_default_resolution(&self) -> Option<PendingResolution> {
        if let Some(payload) = crate::paper_knife::default_answer(self) {
            return Some(PendingResolution::Custom { payload });
        }
        if self.context["paper_knife_gain"] == true {
            if let PendingKind::ChooseGain {
                source_card,
                options,
            } = &self.kind
            {
                if source_card == "E122" {
                    return options
                        .first()
                        .cloned()
                        .map(|chosen| PendingResolution::ChooseGain { chosen });
                }
            }
        }
        if crate::returning_home::is_pre_harvest_offer(self)
            || crate::returning_home::is_copy_offer(self)
        {
            return Some(crate::returning_home::night_school_decline());
        }
        if crate::returning_home::is_returning_home_optional_payment_offer(self) {
            // A029 ビールベンチ family: the printed 「may」 payment is DECLINED
            // on the one-shot headless path (the B017 "never spend without a
            // decision" precedent), so simulations never spend the grain
            // without a decision. The decline travels as a real
            // `pending_resolution` event, so replay stays exact. Interactive
            // callers still receive the Accept/Decline choice.
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "action": "decline" }),
            });
        }
        if crate::returning_home::is_returning_home_choice_offer(self) {
            // D107 釣鐘鋳造師 family: the printed
            // discard-all-clay choice is DECLINED on the one-shot headless
            // path, so simulations never discard the clay without a
            // decision (the A029 precedent above). The decline travels as
            // a real `pending_resolution` event, so replay stays exact.
            // Interactive callers still receive the food/points/decline
            // choice.
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "action": "decline" }),
            });
        }
        // E144 is mandatory. CPU/headless play can pick a real offered
        // resource; interactive callers still get the original decision.
        if let Some(options) = self.wares_salesman_options() {
            return options
                .first()
                .cloned()
                .map(|chosen| PendingResolution::ChooseGain { chosen });
        }
        // E167: each affected player's sheep/food choice is mandatory, so
        // the one-shot headless path takes the first offered option for
        // every queued player in turn order (the E144 precedent);
        // interactive callers still receive each player's own decision.
        if self.is_e167_dairy_offer() {
            if let PendingKind::Custom { payload, .. } = &self.kind {
                // First offered option, matching the legacy projection:
                // the animal option when present (printed order), else
                // the first good option.
                if let Some(animal) = payload
                    .get("animal_option")
                    .filter(|value| !value.is_null())
                {
                    return Some(PendingResolution::Custom {
                        payload: serde_json::json!({
                            "animal": animal["animal"].clone(),
                            "amount": animal["amount"].clone(),
                        }),
                    });
                }
                if let Some(first) = payload
                    .get("good_options")
                    .and_then(serde_json::Value::as_array)
                    .and_then(|options| options.first())
                {
                    return Some(PendingResolution::Custom {
                        payload: serde_json::json!({
                            "good": first["good"].clone(),
                            "amount": first["amount"].clone(),
                        }),
                    });
                }
            }
        }
        if self.is_stock_protector_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }

        if self.b166_purchase().is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"option":null}),
            });
        }

        if crate::round_boundary::acquirer_offer(self).is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "choice": "decline" }),
            });
        }
        if self.is_b109_occupation_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        if matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "C142")
            && self.context.get("type").and_then(serde_json::Value::as_str)
                == Some("after_worker_optional_bundle_gain")
        {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        // A019 手押し鋤 / B020 鎖状農具: the free round-start plow offer keeps
        // the engine's deterministic auto-placement on the one-shot headless
        // path. `queue_due_round_space` freezes the first legal cell into the
        // decision context (`a019_default_cell`, a name both cards share so
        // saved A019 decisions stay valid), so the default accepts the free
        // offer exactly where the former action-less delivery plowed.
        // Without the stored cell (no legal cell at queue time) the decision
        // falls through to the shared decline default below; the reservation
        // is consumed once either way. Interactive callers never reach this
        // method.
        if let PendingKind::RoundSpace { entries, .. } = &self.kind {
            let cell = self
                .context
                .get("a019_default_cell")
                .and_then(serde_json::Value::as_u64)
                .and_then(|cell| usize::try_from(cell).ok());
            if let Some(cell) = cell {
                let entry = entries
                    .iter()
                    .position(crate::round_boundary::is_free_plow_reservation);
                if let Some(entry) = entry {
                    return Some(PendingResolution::RoundSpace {
                        entry,
                        detail: Some(crate::engine::Detail::Plow { cell }),
                    });
                }
            }
        }
        // Animal-placement decisions carry a fully derived `auto_plan` in
        // their context (see `auto_animal_plan`); the one-shot headless path
        // takes it, so simulations and the seeded benchmarks never stall on
        // a mandatory animal placement. Interactive callers still receive
        // the decision.
        if matches!(&self.kind, PendingKind::ChooseAnimalPlacement { .. }) {
            if let Some(plan) = self
                .context
                .get("auto_plan")
                .cloned()
                .and_then(|v| serde_json::from_value::<crate::engine::AnimalPlan>(v).ok())
            {
                return Some(PendingResolution::ChooseAnimalPlacement { plan });
            }
        }
        match &self.kind {
            PendingKind::ChooseGain {
                source_card,
                options,
            } if source_card == "E122"
                && self.context.get("shelter_followup") == Some(&serde_json::Value::Bool(true)) =>
            {
                options
                    .first()
                    .cloned()
                    .map(|chosen| PendingResolution::ChooseGain { chosen })
            }
            _ => self.kind.default_resolution(),
        }
    }

    pub(crate) fn is_d132_exemption_offer(&self) -> bool {
        use crate::harvest_window_and_adjacency::{HarvestFollowUpAction, HarvestSubStage};
        matches!(&self.continuation, Continuation::HarvestWindow(window)
            if window.round == 14 && window.paused_stage == HarvestSubStage::EndOfHarvest)
            && matches!(&self.kind, PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id == "D132" && payload.offer.player == self.player
                    && matches!(&payload.offer.follow_up, Some(HarvestFollowUpAction::Custom(action))
                        if action == "d132_unused_space_exemption"))
    }

    pub(crate) fn asset_value_options(&self) -> Option<&serde_json::Value> {
        if matches!(&self.continuation, Continuation::HarvestWindow(cont)
            if cont.paused_stage == crate::harvest_window_and_adjacency::HarvestSubStage::PostHarvestPurchase)
        {
            if let PendingKind::Custom {
                source_card,
                payload,
            } = &self.kind
            {
                if source_card == "B082" && payload["type"] == "asset_value_purchase" {
                    return payload.get("options");
                }
            }
        }
        None
    }

    pub(crate) fn is_b060_fishing_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B060"
                && payload.get("type").and_then(serde_json::Value::as_str) == Some("after_worker_optional")
                && payload.get("action").and_then(serde_json::Value::as_str) == Some("pay_to_schedule_food")
                && payload.get("space").and_then(serde_json::Value::as_str) == Some("fishing"))
    }

    pub(crate) fn is_a149_room_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::BuildRooms {
                source_card,
                trigger_space: Space::TravelingPlayers,
                ..
            } if source_card == "A149"
        )
    }

    /// A committed grant belongs to the actor of its real work continuation.
    pub(crate) fn is_a149_room_grant(&self) -> bool {
        self.is_a149_room_offer()
            && matches!(
                &self.continuation,
                Continuation::PostWork { player, completion, .. }
                    if *player == self.player
                        && completion.action.space == Space::TravelingPlayers
            )
    }
}

impl PendingKind {
    /// Deterministic headless default for a decision (PR #392).
    ///
    /// The one-shot `apply` API (`apply` / `apply_with_harvest_policy`,
    /// which the AI, headless runners and batch simulations use) cannot
    /// represent a paused state. Decisions that have an obvious *legal*
    /// default — the A-deck `after_worker_space` cards, whose handlers only
    /// ever offer legal options — are resolved with that default inside the
    /// same transaction, so a headless game never stalls on them. The
    /// default is recorded as a real `pending_resolution` event, so replay
    /// and the re-run hash stay exact.
    ///
    /// Returns `None` for decisions that genuinely need a player choice
    /// (payment selection, animal placement): those keep the precise
    /// "cannot represent an interrupt" error on the one-shot path.
    /// Choose-gain decisions have a default since PR #1892: their options are
    /// the printed free gains, so the first one is always a legal answer.
    /// ChooseTriggerOrder has a default since the m7 seeded-benchmark fix: a
    /// resumed post-work chain can re-derive a simultaneous-trigger group
    /// (e.g. A024 + C058 after Farmland) mid-transaction, and the one-shot
    /// path resolves it in offer order — the same order the dispatcher's own
    /// non-interactive fallback uses — instead of aborting the run.
    pub fn default_resolution(&self) -> Option<PendingResolution> {
        match self {
            Self::ChooseGain {
                source_card,
                options,
            } if source_card == "A142" => options
                .last()
                .cloned()
                .map(|chosen| PendingResolution::ChooseGain { chosen }),
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B082" && payload["type"] == "asset_value_purchase" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"purchase":null}),
                })
            }
            // A015: the handler only lists legal stable sites; take the first.
            Self::BuildStable { .. } => Some(PendingResolution::BuildStable {
                site_index: Some(0),
            }),
            // A018: take the first `amount` offered candidate POSITIONS, in offer
            // order. The resolution addresses the offered list by position
            // (the engine maps positions back to farm sites), so the default
            // must be positions, not the farm indices themselves.
            Self::PlowFields { amount, .. } => Some(PendingResolution::PlowFields {
                site_indices: (0..*amount as usize).collect(),
            }),
            // A023/A139: only currently payable improvements are offered
            // (A023's hand minors follow its market-major candidates);
            // choose the first in headless play.
            Self::ImprovementAction { .. } => Some(PendingResolution::ImprovementAction {
                improvement_index: 0,
            }),
            Self::SiteManagerPurchase { options } if !options.is_empty() => {
                Some(PendingResolution::SiteManagerPurchase {
                    option_index: 0,
                    baking: Vec::new(),
                })
            }
            // A024: the granted action is baking; take it.
            Self::BakeBread { .. } => Some(PendingResolution::BakeBread { confirmed: true }),
            // E115: the granted Bake Bread / Sow action is optional
            // (spec `optional: true`), so the one-shot headless path
            // declines it and headless runs never stall — or spend grain /
            // a field — on a granted action. The decline travels as a real
            // `pending_resolution` event, so replay stays exact.
            Self::GrantedAction { optional: true, .. } => {
                Some(PendingResolution::GrantedAction { detail: None })
            }
            // E015 釘入れかご: the printed "may" is DECLINED on the
            // one-shot headless path (E115/B016 precedent), so simulations
            // never pay stone or build fences without a decision. When a
            // decision was opened interactively, the decline travels as a
            // real `pending_resolution` event, so replay stays exact.
            Self::AfterWorkerPlaceStoneBuildFences { .. } => {
                Some(PendingResolution::AfterWorkerPlaceStoneBuildFences { detail: None })
            }
            // B026 耕地の垣根: the printed "may" is DECLINED on the
            // one-shot headless path (E115/E015 precedent), so simulations
            // never build fences without a decision. When a decision was
            // opened interactively, the decline travels as a real
            // `pending_resolution` event, so replay stays exact.
            Self::AfterWorkerBuildFencesReplacement { .. } => {
                Some(PendingResolution::AfterWorkerBuildFencesReplacement { detail: None })
            }
            // B028 林学教育: the printed "may" is DECLINED on the one-shot
            // headless path (E115/B016/E015 precedent), so simulations never
            // return wood or play an occupation without a decision. When a
            // decision was opened interactively, the decline travels as a
            // real `pending_resolution` event, so replay stays exact.
            Self::AfterWorkerPlaceWoodPlayOccupation { .. } => {
                Some(PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail: None })
            }
            // A131 工芸指南: the printed 「〜出せる」 is DECLINED on the
            // one-shot headless path (E115/B016/E015/B028 precedent), so
            // simulations never play an occupation without a decision. When
            // a decision was opened interactively, the decline travels as a
            // real `pending_resolution` event, so replay stays exact.
            Self::AfterCraftImprovementPlayOccupation { .. } => {
                Some(PendingResolution::AfterCraftImprovementPlayOccupation { detail: None })
            }
            // C125 夜間労働者: the optional (printed "may") night placement is
            // DECLINED on the one-shot headless path, matching the B016
            // convention: an AI that wants the placement resolves the offer
            // explicitly (the decline travels as a real `pending_resolution`
            // event, so replay and the re-run hash stay exact).
            Self::BeforeWorkPhaseWorkerPlacement { .. } => {
                Some(PendingResolution::BeforeWorkPhaseWorkerPlacement { space: None })
            }
            // B015 工作台: the printed "may" is DECLINED on the one-shot
            // headless path (E115/E015/B016 precedent), so simulations
            // never build a pasture without a decision. When a decision
            // was opened interactively, the decline travels as a real
            // `pending_resolution` event, so replay stays exact.
            Self::AfterWorkerBuildPastureFromGainedWood { .. } => {
                Some(PendingResolution::AfterWorkerBuildPastureFromGainedWood { detail: None })
            }
            // B027 工具箱: the printed 「〜できる」 is DECLINED on the
            // one-shot headless path (E115/E015/B026 precedent), so
            // simulations never spend on a workshop without a decision. When
            // a decision was opened interactively, the decline travels as a
            // real `pending_resolution` event, so replay stays exact.
            Self::AfterTurnBuildWorkshop { .. } => {
                Some(PendingResolution::AfterTurnBuildWorkshop { option: None })
            }
            // D027 再教育: the printed 「〜できる」 is DECLINED on the
            // one-shot headless path (E115/E015/B026/B027 precedent), so
            // simulations never move an improvement without a decision. When
            // a decision was opened interactively, the decline travels as a
            // real `pending_resolution` event, so replay stays exact.
            Self::AfterTurnRetrainingSwapOffer { .. } => {
                Some(PendingResolution::AfterTurnRetrainingSwapOffer { option: None })
            }
            // A048 削り馬: optional (5..=6 wood) declines on the one-shot
            // headless path; if a decision ever carried 7+ wood it must still
            // exchange.
            Self::AfterWoodDepositThresholdExchange { wood_after, .. } => {
                Some(PendingResolution::AfterWoodDepositThresholdExchange {
                    exchange: *wood_after >= 7,
                })
            }
            // B016: the optional (printed "may") stable build is DECLINED on
            // the one-shot headless path, matching the pre-split
            // `pause_permitted = false` dispatcher behavior. The decline
            // travels as a real `pending_resolution` event, so replay and the
            // re-run hash stay exact.
            Self::AfterRenovationBuildStable { .. } => {
                Some(PendingResolution::AfterRenovationBuildStable { cell: None })
            }
            Self::RoundSpace { .. } => Some(PendingResolution::RoundSpace {
                entry: 0,
                detail: None,
            }),
            Self::BeforeWorkerExchange { auto_take, .. } => {
                Some(PendingResolution::BeforeWorkerExchange { take: *auto_take })
            }
            // The headless policy can decline these known optional payments
            // without choosing a resource or spending anything. Other cards sharing these
            // payload shapes keep their interactive interrupt contract.
            // A108 キノコ探し (Mushroom Collector) rides the same optional
            // after-worker exchange shape (C126 vocabulary); the
            // one-shot headless path declines the printed "may" exchange so
            // simulations never spend wood without a decision (B017
            // precedent). Interactive callers confirm the exchange and the
            // A108 resolution arm returns the wood to the used space.
            // A056 かご joins the decline list like B017/B060: it is an
            // optional wood-accumulation-space exchange, so headless one-shot
            // `apply` / AI simulations must never stall on it (the interactive
            // path still offers the owner the choice).
            Self::Custom {
                source_card,
                payload,
            } if matches!(
                (
                    source_card.as_str(),
                    payload.get("type").and_then(serde_json::Value::as_str)
                ),
                (
                    "B017"
                        | "B060"
                        | "B147"
                        | "A108"
                        | "A056"
                        | "A034"
                        | "C082"
                        | "A138"
                        | "B028"
                        | "C036"
                        | "C093"
                        | "C102"
                        | "C114"
                        | "C130",
                    Some("after_worker_optional")
                ) | ("D092", Some("optional_family_growth_penalty"))
                    | ("A093", Some("optional_family_growth_after_room"))
                    // A164 柴刈り and E166 肉焼き名人: optional resource-for-animal
                    // exchanges are DECLINED on the one-shot headless path,
                    // matching the B017/B060 "may pay" family above.
                    | ("A164", Some("after_worker_optional_animal_exchange"))
                    | ("E166", Some("e166_roastmaster"))
                    | ("D125", Some("buy_building_resource"))
                    | ("A168" | "A147", Some("optional_buy_animal"))
            ) =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
            }
            // A137 川辺の羊飼い (Riverside Shepherd): the take costs nothing and
            // moves one standing item to the owner, so the one-shot headless
            // path takes it — like the free renovation default below.
            // Interactive and search policies still receive the optional
            // decision and may decline.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A137"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("after_worker_optional_take_other_accumulation") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": true }),
                })
            }
            // A082 労働証明書 (Work Certificate): the take also costs nothing,
            // so the one-shot headless path confirms it; the resolver falls
            // back to the deterministic default choice recorded in the
            // decision context (fullest pile, canonical-order tie-break).
            // Interactive and search policies still receive the optional
            // decision and may decline or name another qualifying space.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A082"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("after_worker_optional_take_building_resource") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": true }),
                })
            }
            // D125 リソース購入 (optional building-resource buy): the printed
            // 「may」 purchase spends food, so the one-shot headless path
            // DECLINES it — the B017 "never spend without a decision"
            // precedent. `good: "none"` is the resolution arm's explicit
            // no-op (model.rs `buy_building_resource`). Without this default
            // the m7 seeded benchmark aborts a ClayPit/Forest/Copse/Grove/
            // Hollow work action with "action paused on a pending decision".
            Self::Custom { payload, .. }
                if payload.get("type").and_then(|v| v.as_str())
                    == Some("buy_building_resource") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "good": "none" }),
                })
            }
            // Optional bakery exchanges decline on the one-shot AI path.
            Self::BeforeBakeBreadOptionalExchange { .. } => {
                Some(PendingResolution::BeforeBakeBreadOptionalExchange { confirmed: false })
            }
            Self::AfterBakeBreadOptionalExchange { .. } => {
                Some(PendingResolution::AfterBakeBreadOptionalExchange { confirmed: false })
            }
            Self::BuildRooms { default_sites, .. } => Some(PendingResolution::BuildRooms {
                sites: default_sites.clone(),
            }),
            // Optional card renovation (e.g., A013): confirm on the one-shot
            // headless path so the AI/simulations take the free renovation.
            // E148: on the headless one-shot path, reserve up to `max_stables`
            // candidate spaces in canonical order.
            Self::ReserveStablesOnActionSpaces {
                candidate_spaces,
                max_stables,
                ..
            } => Some(PendingResolution::ReserveStablesOnActionSpaces {
                spaces: candidate_spaces
                    .iter()
                    .copied()
                    .take(*max_stables)
                    .collect(),
            }),
            // E148: mandatory free stable placement when legal sites exist;
            // default to the first legal site.
            Self::PlaceTriggeredReservedStable { .. } => {
                Some(PendingResolution::PlaceTriggeredReservedStable { site_index: 0 })
            }
            Self::Renovate { .. } => Some(PendingResolution::Renovate { confirmed: true }),
            Self::RenovationPayment { ordinary, .. } => Some(PendingResolution::Renovate {
                confirmed: *ordinary,
            }),
            // No player input: decline rather than choose a crop or field.
            Self::FurrowsSow { .. } => Some(PendingResolution::FurrowsSow { planting: None }),
            Self::FinalHarvestBonus { .. } => {
                Some(PendingResolution::FinalHarvestBonus { count: 0 })
            }
            // Optional stable return (e.g., E076): decline on the one-shot
            // headless path (matches B016's decline default per §5.5).
            Self::ReturnStables { .. } => Some(PendingResolution::ReturnStables {
                site_indices: Vec::new(),
            }),
            Self::HarvestDecisionWindow(payload) if payload.offer.optional => {
                Some(PendingResolution::HarvestDecisionWindow {
                    choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice::Decline,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                })
            }
            // E138: on the one-shot headless path, pick the offered species
            // yielding the highest immediate value (cattle > boar > sheep per
            // head), breaking ties in canonical species order.
            Self::ChooseAnimalDouble { options, .. } => options
                .iter()
                .enumerate()
                .max_by_key(|(idx, (animal, count))| {
                    let per_head = match animal {
                        crate::model::Animal::Sheep => 4u64,
                        crate::model::Animal::Boar => 5u64,
                        crate::model::Animal::Cattle => 6u64,
                    };
                    (u64::from(*count) * per_head, std::cmp::Reverse(*idx))
                })
                .map(|(_, (animal, _))| PendingResolution::ChooseAnimalDouble {
                    animal: *animal,
                    animal_plan: None,
                }),
            // A095: the mandatory "Major or Minor Improvement" action grants
            // one improvement. The handler only ever offers candidates the
            // owner can actually pay for, so the ONE-SHOT headless path takes
            // the first candidate (the A023 precedent). A decline is not the
            // headless default: the printed action is not optional, so a
            // legal candidate must be taken. An empty list never reaches this
            // method (the handler resolves it without pausing).
            Self::MajorOrMinorImprovementAction { .. } => {
                Some(PendingResolution::MajorOrMinorImprovementAction { option: Some(0) })
            }
            // A115: the mandatory one-field sow has no decline channel and
            // the handler only ever offers payable plantings, so the ONE-SHOT
            // headless path takes the first candidate in offer order (the
            // A095/A023 precedent). An empty list never reaches this method
            // (the handler resolves it without pausing).
            Self::SowOneField { .. } => Some(PendingResolution::SowOneField { option: 0 }),
            // Optional spend_resource defaults to decline on the one-shot
            // headless path so MCTS/headless simulations never spend resources
            // unexpectedly or stall; mandatory spend takes option 0.
            Self::SpendResource {
                options, optional, ..
            } => {
                if *optional {
                    Some(PendingResolution::SpendResource { option_index: None })
                } else if !options.is_empty() {
                    Some(PendingResolution::SpendResource {
                        option_index: Some(0),
                    })
                } else {
                    None
                }
            }
            // #270 simultaneous card triggers (e.g. A024 + C058 firing together
            // after Farmland): the one-shot headless path resolves them in the
            // canonical offer order (the A023/A095 first-candidate precedent),
            // so the m7 seeded benchmark never aborts on a trigger-order
            // interrupt. Interactive callers still receive the choice, and the
            // chosen order travels as a real `pending_resolution` event.
            Self::ChooseTriggerOrder { triggers, .. } => {
                Some(PendingResolution::ChooseTriggerOrder {
                    chosen_order: (0..triggers.len()).collect(),
                })
            }
            // E146 転売人: take the offered printed cost. The once-per-game
            // use is consumed when the offer is created (declining would
            // waste it), and the goods come from the general supply, so the
            // headless default accepts — the same "take the offer"
            // convention as A015/A023.
            Self::AfterImprovementPrintedCostGain { .. } => {
                Some(PendingResolution::AfterImprovementPrintedCostGain { confirmed: true })
            }
            // C152 人形使い: the printed optional is DECLINED on the one-shot
            // headless path (B016/B028/E115 precedent), so simulations never
            // transfer food or play an occupation without a decision.
            Self::C152PuppeteerInterrupt { .. } => {
                Some(PendingResolution::C152PuppeteerInterrupt { detail: None })
            }
            _ => None,
        }
    }
}

impl PendingDecision {
    /// Create a new pending decision with the current state hash.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: DecisionId,
        player: usize,
        kind: PendingKind,
        state_hash_before: String,
        context: serde_json::Value,
    ) -> Self {
        Self {
            id,
            player,
            kind,
            state_hash_before,
            context,
            continuation: Continuation::None,
        }
    }

    /// Validate that the provided resolution matches this decision's kind.
    pub fn validate_resolution(&self, resolution: &PendingResolution) -> Result<(), String> {
        match (&self.kind, resolution) {
            (
                PendingKind::BeforeWorkerExchange { .. },
                PendingResolution::BeforeWorkerExchange { .. },
            ) => Ok(()),
            (
                PendingKind::RoundSpace { entries, .. },
                PendingResolution::RoundSpace { entry, .. },
            ) => {
                if *entry < entries.len() {
                    Ok(())
                } else {
                    Err("invalid reservation index".into())
                }
            }
            (PendingKind::ChooseGain { options, .. }, PendingResolution::ChooseGain { chosen }) => {
                if options.iter().any(|o| o == chosen) {
                    Ok(())
                } else {
                    Err("chosen gain option not in available options".into())
                }
            }
            (
                PendingKind::ChoosePayment { options, .. },
                PendingResolution::ChoosePayment { chosen },
            ) => {
                if options.iter().any(|o| o == chosen) {
                    Ok(())
                } else {
                    Err("chosen payment option not in available options".into())
                }
            }
            (
                PendingKind::DelayedWellRelief { .. },
                PendingResolution::DelayedWellRelief { .. },
            ) => Ok(()),
            (
                PendingKind::ChooseTriggerOrder { triggers, .. },
                PendingResolution::ChooseTriggerOrder { chosen_order },
            ) => {
                // Validate that chosen_order is a permutation of 0..triggers.len()
                if chosen_order.len() != triggers.len() {
                    return Err("chosen order length must match number of triggers".into());
                }
                let mut seen = vec![false; triggers.len()];
                for &idx in chosen_order {
                    if idx >= triggers.len() || seen[idx] {
                        return Err("chosen order must be a valid permutation".into());
                    }
                    seen[idx] = true;
                }
                Ok(())
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { .. }) => Ok(()),
            (
                PendingKind::ChooseAnimalPlacement { .. },
                PendingResolution::ChooseAnimalPlacement { .. },
            ) => Ok(()),
            (
                PendingKind::BuildStable { valid_sites, .. },
                PendingResolution::BuildStable { site_index },
            ) => {
                // `None` declines the optional effect (spec A015 is
                // `optional: true`); a chosen site must be an offered one.
                match site_index {
                    None => Ok(()),
                    Some(i) if *i < valid_sites.len() => Ok(()),
                    Some(_) => Err("invalid site index for stable".into()),
                }
            }
            (
                PendingKind::PlowFields {
                    valid_sites,
                    amount,
                    ..
                },
                PendingResolution::PlowFields { site_indices },
            ) => {
                // An empty choice declines the optional effect (spec A018 is
                // `optional: true`). Otherwise exactly `amount` sites must be
                // chosen, all offered and without duplicates.
                if site_indices.is_empty() {
                    return Ok(());
                }
                if site_indices.len() != *amount as usize {
                    return Err("must choose exactly the required number of fields to plow".into());
                }
                // Check all chosen sites are in valid_sites
                for &idx in site_indices {
                    if idx >= valid_sites.len() {
                        return Err("invalid site index for plow".into());
                    }
                }
                // Check no duplicates
                let mut seen = vec![false; valid_sites.len()];
                for &idx in site_indices {
                    if seen[idx] {
                        return Err("duplicate site index for plow".into());
                    }
                    seen[idx] = true;
                }
                Ok(())
            }
            (
                PendingKind::ImprovementAction {
                    available_improvements,
                    available_minors,
                    ..
                },
                PendingResolution::ImprovementAction { improvement_index },
            ) => {
                if *improvement_index < available_improvements.len() + available_minors.len() {
                    Ok(())
                } else {
                    Err("invalid improvement index".into())
                }
            }
            (
                PendingKind::MajorOrMinorImprovementAction {
                    options,
                    declinable,
                    ..
                },
                PendingResolution::MajorOrMinorImprovementAction { option },
            ) => {
                // A chosen candidate must be one the decision offered (the
                // engine maps the position back to the market entry / hand card
                // it was built from, so the list is never stale by index).
                // Declining is legal only when the decision says so: A095's
                // printed action is mandatory, but an action with no legal
                // candidate resolves without a decision at all.
                match option {
                    None if *declinable => Ok(()),
                    None => Err("this improvement action must be taken, not declined".into()),
                    Some(i) if *i < options.len() => Ok(()),
                    Some(_) => Err("invalid major-or-minor improvement index".into()),
                }
            }
            (
                PendingKind::SowOneField { options, .. },
                PendingResolution::SowOneField { option },
            ) => {
                // A115: the chosen planting must be one the decision offered.
                // The engine maps the position back to the named farm cell and
                // re-validates the empty-field and payment checks through the
                // canonical sow at resolution time.
                if *option < options.len() {
                    Ok(())
                } else {
                    Err("invalid sow option index".into())
                }
            }
            (
                PendingKind::SiteManagerPurchase { options },
                PendingResolution::SiteManagerPurchase { option_index, .. },
            ) if *option_index < options.len() => Ok(()),
            (PendingKind::BakeBread { .. }, PendingResolution::BakeBread { .. }) => Ok(()),
            (
                PendingKind::GrantedAction { optional, .. },
                PendingResolution::GrantedAction { detail },
            ) => {
                if detail.is_none() && !*optional {
                    Err("mandatory granted action cannot be declined".into())
                } else {
                    Ok(())
                }
            }
            (PendingKind::Renovate { .. }, PendingResolution::Renovate { .. }) => Ok(()),
            (
                PendingKind::RenovationPayment { .. },
                PendingResolution::RenovateWithWood
                | PendingResolution::Renovate { confirmed: false },
            )
            | (
                PendingKind::RenovationPayment { ordinary: true, .. },
                PendingResolution::Renovate { confirmed: true },
            ) => Ok(()),
            (PendingKind::FurrowsSow { options }, PendingResolution::FurrowsSow { planting }) => {
                if planting
                    .as_ref()
                    .is_none_or(|plant| options.contains(plant))
                {
                    Ok(())
                } else {
                    Err("planting was not offered by Furrows".into())
                }
            }
            (
                PendingKind::ReturnStables {
                    valid_sites, max, ..
                },
                PendingResolution::ReturnStables { site_indices },
            ) => {
                if site_indices.is_empty() {
                    return Ok(());
                }
                if site_indices.len() > *max as usize {
                    return Err("cannot return more stables than the card limit".into());
                }
                let mut seen = vec![false; valid_sites.len()];
                for &idx in site_indices {
                    if idx >= valid_sites.len() {
                        return Err("invalid site index for return stables".into());
                    }
                    if seen[idx] {
                        return Err("duplicate site index for return stables".into());
                    }
                    seen[idx] = true;
                }
                Ok(())
            }
            (
                PendingKind::AfterRenovationBuildStable { cells, .. },
                PendingResolution::AfterRenovationBuildStable { cell },
            ) => {
                // Declining is always legal; a chosen cell must be one of the
                // stable sites the decision offered when it was created.
                match cell {
                    None => Ok(()),
                    Some(cell) if cells.contains(cell) => Ok(()),
                    Some(_) => {
                        Err("chosen stable site was not offered by the renovation decision".into())
                    }
                }
            }
            (
                PendingKind::BuildRooms { valid_sites, .. },
                PendingResolution::BuildRooms { sites }
                | PendingResolution::BuildRoomsWithWood { sites, .. },
            ) => {
                // The empty list is the player's optional decline. A nonempty
                // list must use offered farm cells exactly once each; the
                // resolver checks sequential adjacency and per-room payment.
                let mut seen = Vec::with_capacity(sites.len());
                for &site in sites {
                    if !valid_sites.contains(&site) {
                        return Err("chosen room site was not offered by the A149 action".into());
                    }
                    if seen.contains(&site) {
                        return Err("duplicate room site in A149 action".into());
                    }
                    seen.push(site);
                }
                Ok(())
            }
            (
                PendingKind::FinalHarvestBonus { maximum, .. },
                PendingResolution::FinalHarvestBonus { count },
            ) if count <= maximum => Ok(()),
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestBonusAndRefreshPlans { .. },
            ) if payload.offer.follow_up
                == Some(
                    crate::harvest_window_and_adjacency::HarvestFollowUpAction::BonusPointExchange,
                ) =>
            {
                Ok(())
            }
            (PendingKind::HarvestFeedingPlans, PendingResolution::HarvestFeedingPlans { .. })
            | (PendingKind::HarvestBreedingPlans, PendingResolution::HarvestBreedingPlans { .. }) => {
                Ok(())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up,
                    sites,
                },
            ) => {
                let offer = &payload.offer;
                let follow_up_choices = &payload.follow_up_choices;
                let valid_room_sites = &payload.valid_room_sites;
                let valid_stable_sites = &payload.valid_stable_sites;
                use crate::harvest_window_and_adjacency::{
                    HarvestDecisionChoice, HarvestFollowUpAction,
                };
                if *choice == HarvestDecisionChoice::Decline {
                    if !offer.optional {
                        return Err(format!(
                            "harvest decision offer '{}' ({}) is mandatory and cannot be declined",
                            offer.offer_id, offer.card_id
                        ));
                    }
                    if chosen_follow_up.is_some() || !sites.is_empty() {
                        return Err(
                            "declined harvest decision cannot specify a follow-up or sites".into(),
                        );
                    }
                    return Ok(());
                }
                let effective_follow_up = if !follow_up_choices.is_empty() {
                    let Some(chosen) = chosen_follow_up.as_ref() else {
                        return Err(
                            "accepted harvest decision must choose one follow-up action".into()
                        );
                    };
                    if !follow_up_choices.contains(chosen) {
                        return Err("chosen harvest follow-up action was not offered".into());
                    }
                    Some(chosen)
                } else if let Some(chosen) = chosen_follow_up.as_ref() {
                    if offer.follow_up.as_ref() != Some(chosen) {
                        return Err("chosen harvest follow-up action does not match offer".into());
                    }
                    Some(chosen)
                } else {
                    offer.follow_up.as_ref()
                };
                let mut seen = Vec::with_capacity(sites.len());
                for &site in sites {
                    if seen.contains(&site) {
                        return Err("duplicate site in harvest decision follow-up".into());
                    }
                    seen.push(site);
                }
                match effective_follow_up {
                    None => {
                        if !sites.is_empty() {
                            return Err(
                                "harvest decision without follow-up action cannot specify sites"
                                    .into(),
                            );
                        }
                    }
                    Some(HarvestFollowUpAction::BuildStables) => {
                        if sites.is_empty() {
                            return Err(
                                "BuildStables follow-up requires at least one stable site".into()
                            );
                        }
                        for site in sites {
                            if !valid_stable_sites.contains(site) {
                                return Err(
                                    "chosen stable site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
                    }
                    Some(HarvestFollowUpAction::BuildRoom) => {
                        if sites.is_empty() {
                            return Err(
                                "BuildRoom follow-up requires at least one room site".into()
                            );
                        }
                        for site in sites {
                            if !valid_room_sites.contains(site) {
                                return Err(
                                    "chosen room site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
                    }
                    Some(HarvestFollowUpAction::BonusPointExchange) if !sites.is_empty() => {
                        return Err("a bonus-point exchange does not take farm sites".into());
                    }
                    Some(_) => {}
                }
                Ok(())
            }
            (
                PendingKind::ChooseAnimalDouble { options, .. },
                PendingResolution::ChooseAnimalDouble {
                    animal,
                    animal_plan,
                },
            ) => {
                if !options.iter().any(|(a, _)| a == animal) {
                    return Err("chosen animal not in available options".into());
                }
                if let Some(plan) = animal_plan {
                    if plan.animal != *animal {
                        return Err("choose_animal_double animal_plan species mismatch".into());
                    }
                }
                Ok(())
            }
            (
                PendingKind::BeforeBakeBreadOptionalExchange { .. },
                PendingResolution::BeforeBakeBreadOptionalExchange { .. },
            )
            | (
                PendingKind::AfterBakeBreadOptionalExchange { .. },
                PendingResolution::AfterBakeBreadOptionalExchange { .. },
            ) => Ok(()),
            (
                PendingKind::SpendResource {
                    options, optional, ..
                },
                PendingResolution::SpendResource { option_index },
            ) => match option_index {
                None if *optional => Ok(()),
                None => Err("cannot decline mandatory spend_resource decision".into()),
                Some(i) if *i < options.len() => Ok(()),
                Some(_) => Err("invalid spend_resource option index".into()),
            },
            (
                PendingKind::AfterWorkerPlaceStoneBuildFences { .. },
                PendingResolution::AfterWorkerPlaceStoneBuildFences { detail },
            ) => {
                fn is_fencing(detail: &crate::engine::Detail) -> bool {
                    match detail {
                        crate::engine::Detail::Fence { .. }
                        | crate::engine::Detail::FenceDetailed { .. } => true,
                        crate::engine::Detail::WithCostSubstitution { detail, .. } => {
                            is_fencing(detail)
                        }
                        _ => false,
                    }
                }
                match detail {
                    // Declining the printed "may" is always legal.
                    None => Ok(()),
                    // The accepted answer must be a Build Fences
                    // construction; the exact regions/occupancy/cost are
                    // re-checked by the canonical fencing builder at
                    // resolution time.
                    Some(detail) if is_fencing(detail) => Ok(()),
                    Some(_) => Err("E015 resolution must be a Build Fences detail".into()),
                }
            }
            (
                PendingKind::ReserveStablesOnActionSpaces {
                    candidate_spaces,
                    max_stables,
                    ..
                },
                PendingResolution::ReserveStablesOnActionSpaces { spaces },
            ) => {
                if spaces.len() > *max_stables {
                    return Err(format!(
                        "reserve_stables_on_action_spaces selected {} spaces, max is {}",
                        spaces.len(),
                        max_stables
                    ));
                }
                let mut seen = BTreeSet::new();
                for space in spaces {
                    if !candidate_spaces.contains(space) {
                        return Err(format!(
                            "reserve_stables_on_action_spaces space {space:?} not in candidate_spaces"
                        ));
                    }
                    if !seen.insert(*space) {
                        return Err(format!(
                            "reserve_stables_on_action_spaces duplicate space {space:?}"
                        ));
                    }
                }
                Ok(())
            }
            (
                PendingKind::PlaceTriggeredReservedStable { valid_sites, .. },
                PendingResolution::PlaceTriggeredReservedStable { site_index },
            ) => {
                if *site_index >= valid_sites.len() {
                    return Err("place_triggered_reserved_stable site_index out of range".into());
                }
                Ok(())
            }
            (
                PendingKind::AfterTurnBuildWorkshop { options, .. },
                PendingResolution::AfterTurnBuildWorkshop { option },
            ) => {
                // A chosen candidate must be one the decision offered; the
                // engine re-resolves the workshop by its stable identity at
                // resolution time (the market membership is re-checked by
                // the canonical purchase). Declining is always legal: the
                // printed 「〜できる」 is optional.
                match option {
                    None => Ok(()),
                    Some(i) if *i < options.len() => Ok(()),
                    Some(_) => Err("invalid workshop index".into()),
                }
            }
            // D027 再教育: a chosen position must be one the decision
            // offered; the engine re-checks ownership/market membership at
            // resolution time through `apply_retraining_major_swap`.
            // Declining is always legal: the printed 「〜できる」 is optional.
            (
                PendingKind::AfterTurnRetrainingSwapOffer { options, .. },
                PendingResolution::AfterTurnRetrainingSwapOffer { option },
            ) => match option {
                None => Ok(()),
                Some(i) if *i < options.len() => Ok(()),
                Some(_) => Err("invalid retraining swap index".into()),
            },
            // A048 削り馬: optional at 5..=6 wood, mandatory at 7+ wood.
            (
                PendingKind::AfterWoodDepositThresholdExchange { wood_after, .. },
                PendingResolution::AfterWoodDepositThresholdExchange { exchange },
            ) => {
                if *wood_after >= 7 && !*exchange {
                    Err("A048 exchange is mandatory at 7 or more wood".into())
                } else {
                    Ok(())
                }
            }
            (
                PendingKind::AfterWorkerBuildFencesReplacement { .. },
                PendingResolution::AfterWorkerBuildFencesReplacement { detail },
            ) => {
                fn is_fencing(detail: &crate::engine::Detail) -> bool {
                    match detail {
                        crate::engine::Detail::Fence { .. }
                        | crate::engine::Detail::FenceDetailed { .. } => true,
                        crate::engine::Detail::WithCostSubstitution { detail, .. } => {
                            is_fencing(detail)
                        }
                        _ => false,
                    }
                }
                match detail {
                    // Declining the printed "may" is always legal.
                    None => Ok(()),
                    // The accepted answer must be a Build Fences
                    // construction; the exact regions/occupancy/cost are
                    // re-checked by the canonical fencing builder at
                    // resolution time.
                    Some(detail) if is_fencing(detail) => Ok(()),
                    Some(_) => Err("B026 resolution must be a Build Fences detail".into()),
                }
            }
            // E146 転売人: either confirmation is structurally valid; the
            // decision carries no selectable options to range-check.
            (
                PendingKind::AfterImprovementPrintedCostGain { .. },
                PendingResolution::AfterImprovementPrintedCostGain { .. },
            ) => Ok(()),
            (
                PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. },
                PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail },
            ) => {
                fn is_occupation_play(detail: &crate::engine::Detail) -> bool {
                    matches!(
                        detail,
                        crate::engine::Detail::PlayOccupation { .. }
                            | crate::engine::Detail::PlayOccupationChoice { .. }
                    )
                }
                match detail {
                    // Declining the printed "may" is always legal.
                    None => Ok(()),
                    // The accepted answer must be an occupation play; the
                    // exact hand membership is re-checked by the canonical
                    // occupation-play helper at resolution time.
                    Some(detail) if is_occupation_play(detail) => Ok(()),
                    Some(_) => Err("B028 resolution must be an occupation-play detail".into()),
                }
            }
            (
                PendingKind::AfterCraftImprovementPlayOccupation { .. },
                PendingResolution::AfterCraftImprovementPlayOccupation { detail },
            ) => {
                fn is_craft_occupation_play(detail: &crate::engine::Detail) -> bool {
                    matches!(
                        detail,
                        crate::engine::Detail::PlayOccupation { .. }
                            | crate::engine::Detail::PlayOccupationChoice { .. }
                    )
                }
                match detail {
                    // Declining the printed "may" is always legal.
                    None => Ok(()),
                    // The accepted answer must be an occupation play; the
                    // exact hand membership is re-checked by the canonical
                    // occupation-play helper at resolution time.
                    Some(detail) if is_craft_occupation_play(detail) => Ok(()),
                    Some(_) => Err("A131 resolution must be an occupation-play detail".into()),
                }
            }
            (
                PendingKind::C152PuppeteerInterrupt { .. },
                PendingResolution::C152PuppeteerInterrupt { detail },
            ) => {
                fn is_c152_occupation_play(detail: &crate::engine::Detail) -> bool {
                    matches!(
                        detail,
                        crate::engine::Detail::PlayOccupation { .. }
                            | crate::engine::Detail::PlayOccupationChoice { .. }
                    )
                }
                match detail {
                    // Declining the printed "may" is always legal.
                    None => Ok(()),
                    // The accepted answer must be an occupation play; the
                    // exact hand membership is re-checked by the canonical
                    // occupation-play helper at resolution time.
                    Some(detail) if is_c152_occupation_play(detail) => Ok(()),
                    Some(_) => Err("C152 resolution must be an occupation-play detail".into()),
                }
            }
            (
                PendingKind::BeforeWorkPhaseWorkerPlacement { options, .. },
                PendingResolution::BeforeWorkPhaseWorkerPlacement { space },
            ) => {
                // `None` declines the optional (printed "may") placement; a
                // chosen space must be one of the offered options.
                match space {
                    None => Ok(()),
                    Some(space) if options.contains(space) => Ok(()),
                    Some(_) => Err("space is not an offered night placement".into()),
                }
            }
            (
                PendingKind::AfterWorkerBuildPastureFromGainedWood { .. },
                PendingResolution::AfterWorkerBuildPastureFromGainedWood { detail },
            ) => {
                // The printed build is 建設 (construction of exactly one new
                // pasture), so the answer must be a single-region Build
                // Fences detail; cost substitutions are refused outright
                // (the payment may only be the wood the space use paid
                // out). Cell emptiness, legality, the free segment and the
                // wood cap are re-checked by the resolution arm in
                // `model::pending_resume` against live state.
                fn is_single_region_fencing(detail: &crate::engine::Detail) -> bool {
                    let regions = match detail {
                        crate::engine::Detail::Fence { pastures } => Some(pastures),
                        crate::engine::Detail::FenceDetailed { pastures, .. } => Some(pastures),
                        _ => None,
                    };
                    regions.is_some_and(|pastures| pastures.len() == 1)
                }
                match detail {
                    // Declining the printed "may" is always legal.
                    None => Ok(()),
                    Some(detail) if is_single_region_fencing(detail) => Ok(()),
                    Some(_) => {
                        Err("B015 resolution must be a one-region Build Fences detail".into())
                    }
                }
            }
            (
                PendingKind::WorkPhaseEndOptionalAction { .. },
                PendingResolution::WorkPhaseEndOptionalAction { .. },
            ) => Ok(()),
            _ => Err("resolution kind does not match pending decision kind".into()),
        }
    }
}

/// Game extension for pending decision management.
pub trait PendingExt {
    /// Returns true if there is a pending decision.
    fn has_pending(&self) -> bool;

    /// Resolve the pending decision. The state_hash_before must match the
    /// current game state hash, otherwise returns Err (prevents replay attacks).
    ///
    /// Applying the resolution does NOT by itself finish a paused work
    /// action: after this returns Ok the game is mid-action with the
    /// decision cleared but `Continuation::PostWork` still to run. Call
    /// `Game::resume_pending_work` (via `apply_pending_resolution` /
    /// `resolve_pending_and_resume`) to complete the action.
    fn resolve_pending(&mut self, decision: PendingResolution) -> Result<(), String>;

    /// Get a reference to the pending decision (for inspection/UI).
    fn pending(&self) -> Option<&PendingDecision>;

    /// Get a mutable reference to the pending decision.
    fn pending_mut(&mut self) -> Option<&mut PendingDecision>;
}

// The actual implementation is in model.rs on the Game struct.
// This trait is for documentation and potential future abstraction.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game, Good};

    #[test]
    fn pending_decision_serialize_roundtrip() {
        let decision = PendingDecision::new(
            1,
            0,
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![
                    GainOption {
                        good: Good::Food,
                        amount: 1,
                    },
                    GainOption {
                        good: Good::Wood,
                        amount: 2,
                    },
                ],
            },
            "abc123".into(),
            serde_json::json!({ "space": "Forest" }),
        );

        let json = serde_json::to_string(&decision).unwrap();
        let decoded: PendingDecision = serde_json::from_str(&json).unwrap();
        assert_eq!(decision, decoded);
    }

    #[test]
    fn pending_decision_validate_resolution() {
        let decision = PendingDecision::new(
            1,
            0,
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![
                    GainOption {
                        good: Good::Food,
                        amount: 1,
                    },
                    GainOption {
                        good: Good::Wood,
                        amount: 2,
                    },
                ],
            },
            "hash".into(),
            serde_json::json!({}),
        );

        assert!(decision
            .validate_resolution(&PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Food,
                    amount: 1
                }
            })
            .is_ok());

        assert!(decision
            .validate_resolution(&PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Stone,
                    amount: 1
                }
            })
            .is_err());
    }

    #[test]
    fn payment_option_equality() {
        let mut opt1 = BTreeMap::new();
        opt1.insert(Good::Wood, 3);
        let mut opt2 = BTreeMap::new();
        opt2.insert(Good::Wood, 3);
        let mut opt3 = BTreeMap::new();
        opt3.insert(Good::Clay, 2);

        assert_eq!(opt1, opt2);
        assert_ne!(opt1, opt3);
    }

    /// Regression for B063's before-payment Lessons exchange: when the owner
    /// holds grain, the interactive path pauses before the occupation cost and
    /// the one-shot `apply` path uses the safe decline default when the fee is
    /// already affordable. Both paths must land on the same state hash.
    #[test]
    fn b063_lessons_exchange_headless_decline_matches_interactive_decline() {
        use crate::cards::{
            verified_b_afterworker_simple_cards, verified_basic_card_set, CardKind,
        };
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|c| c.id == "B063"),
        );
        // Sort the preset pools and pin the played occupation (B107) to the
        // front, so the hand split cannot depend on the preset's definition
        // order, which differs per branch (the B067 headless-test pattern).
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B063")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        occs.sort();
        let pinned = "B107".to_owned();
        occs.retain(|id| *id != pinned);
        occs.insert(0, pinned);
        let mut p0_hand = vec!["B063".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Food, 5);
        // Play B063 itself so the owner has it in play for later Lessons uses.
        // MeetingPlace accepts minor improvements from round 1 (same path as
        // the B067/B033 game tests); the MajorImprovement round space is only
        // revealed in some seeds, so it is not reliably legal here.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B063".into(),
            },
        })
        .expect("playing B063 succeeds");
        // Opponent filler so seat 0 acts again with its second worker (same
        // turn-order pattern as the A055 game test).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent filler succeeds");
        game.public.players[0].supply.set(Good::Grain, 1);
        let food_before = game.public.players[0].supply.get(Good::Food);

        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B107".into(),
            },
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless B063 declines the optional exchange");
        assert!(!headless.has_pending());
        assert_eq!(
            headless.public.players[0].supply.grain, 1,
            "a decline pays no grain"
        );
        assert_eq!(
            headless.public.players[0].supply.get(Good::Food),
            food_before,
            "a decline receives no food"
        );

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("the interactive Lessons play pauses for the printed choice");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
            .expect("declining B063 resumes the Lessons play");
        assert_eq!(
            game.state_hash(),
            headless.state_hash(),
            "declined interactive play and the headless default agree"
        );
    }

    /// B063's pre-cost answer is applied before the occupation fee, and the
    /// resulting work action remains byte-replayable. Declining is legal when
    /// the player can already afford the fee; with no food the headless path
    /// takes the exchange so Lessons remains payable.
    #[test]
    fn b063_preoccupation_exchange_funds_cost_and_replays() {
        use crate::cards::{
            verified_b_afterworker_simple_cards, verified_basic_card_set,
            verified_simple_occupations, CardKind,
        };
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Good, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let ready = || {
            let mut set = verified_basic_card_set(2).unwrap();
            set.definitions.extend(
                verified_b_afterworker_simple_cards()
                    .into_iter()
                    .filter(|card| card.id == "B063"),
            );
            if set.definition("A110").is_none() {
                set.definitions.extend(
                    verified_simple_occupations(2)
                        .into_iter()
                        .filter(|card| card.id == "A110"),
                );
            }
            let mut minors: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B063")
                .map(|card| card.id.clone())
                .collect();
            minors.sort();
            let mut occupations: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == CardKind::Occupation)
                .map(|card| card.id.clone())
                .collect();
            occupations.sort();
            occupations.retain(|id| id != "B107" && id != "A110");
            let mut p0 = vec!["B063".to_owned(), "B107".to_owned(), "A110".to_owned()];
            p0.extend(minors.iter().take(6).cloned());
            p0.extend(occupations.iter().take(5).cloned());
            let mut p1: Vec<_> = minors.iter().skip(6).take(7).cloned().collect();
            p1.extend(occupations.iter().skip(5).take(7).cloned());
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config::default(),
                set,
                vec![p0, p1],
                0,
            )
            .unwrap();
            game.public.players[0].supply.set(Good::Wood, 5);
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B063".into(),
                },
            })
            .unwrap();
            game.apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B107".into(),
                },
            })
            .unwrap();
            // Forest is seat 1's second round-1 worker, so the round boundary
            // runs inside this apply: round 2 opens with the start player
            // (seat 0; no automatic marker rotation and seat 0 holds the
            // marker). Copse would be illegal here — it is an additional
            // action space and `Config::default()` keeps those disabled.
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            assert_eq!(game.public.round, 2);
            assert_eq!(game.public.active_player, 0);
            game
        };

        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A110".into(),
            },
        };

        let mut headless = ready();
        // The supply edits below — and ready()'s wood grant before the first
        // logged action (it funds B063's 2-wood play cost) — are test-only
        // out-of-band changes with no log event, so a whole-log replay cannot
        // reproduce the recorded prestate of the final work action. Rebuild
        // the game, mirror every edit at its log position, and replay each
        // event through the recorded path (the episode_data.rs pattern).
        let setup_event_count = headless.log.events.len();
        headless.public.players[0].supply.set(Good::Food, 0);
        headless.public.players[0].supply.set(Good::Grain, 1);
        headless
            .apply(action.clone())
            .expect("exchange funds the fee");
        assert_eq!(headless.public.players[0].supply.grain, 0);
        assert_eq!(headless.public.players[0].supply.food, 3);
        assert!(headless.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A110"));
        let mut replay = Game::with_cards_and_hands_with_start_player(
            headless.config.clone(),
            (*headless.card_set).clone(),
            headless.log.initial_hands.clone().expect("drafted hands"),
            headless
                .log
                .initial_start_player_override
                .expect("start player override"),
        )
        .expect("replay base game");
        replay.public.players[0].supply.set(Good::Wood, 5);
        for index in 0..setup_event_count {
            replay
                .apply_recorded_at(&headless.log.events, index, false)
                .expect("setup prefix replay");
        }
        replay.public.players[0].supply.set(Good::Food, 0);
        replay.public.players[0].supply.set(Good::Grain, 1);
        for index in setup_event_count..headless.log.events.len() {
            replay
                .apply_recorded_at(&headless.log.events, index, false)
                .expect("pre-cost exchange and occupation payment replay");
        }
        assert_eq!(replay.state_hash(), headless.state_hash());
        assert_eq!(replay.integrity_hash(), headless.integrity_hash());

        let mut interactive = ready();
        interactive.public.players[0].supply.set(Good::Food, 0);
        interactive.public.players[0].supply.set(Good::Grain, 1);
        assert!(matches!(
            interactive
                .apply_with_plans(
                    action.clone(),
                    None,
                    None,
                    &crate::harvest::SimpleHarvestDetails,
                )
                .unwrap(),
            Transition::Paused(_)
        ));
        assert!(matches!(
            interactive.pending().map(|pending| &pending.kind),
            Some(PendingKind::BeforeWorkerExchange { source_card, .. }) if source_card == "B063"
        ));
        interactive
            .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
            .expect("accepted exchange precedes the fee");
        assert_eq!(interactive.state_hash(), headless.state_hash());

        let mut declining = ready();
        declining.public.players[0].supply.set(Good::Food, 1);
        declining.public.players[0].supply.set(Good::Grain, 1);
        assert!(matches!(
            declining
                .apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
                .unwrap(),
            Transition::Paused(_)
        ));
        declining
            .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
            .expect("decline still pays the affordable fee");
        assert_eq!(declining.public.players[0].supply.grain, 1);
        assert_eq!(declining.public.players[0].supply.food, 0);
    }

    /// End-to-end PendingDecision lifecycle: create -> save -> load -> resume,
    /// with `integrity_hash` stable across the round-trip and the pending
    /// decision still resolvable afterwards.
    #[test]
    fn pending_decision_survives_save_restore_and_resumes() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 11,
            additional_action_space_enabled: false,
        });
        let decision = PendingDecision::new(
            game.next_decision_id,
            0,
            PendingKind::ChooseGain {
                source_card: "A001".into(),
                options: vec![
                    GainOption {
                        good: Good::Food,
                        amount: 2,
                    },
                    GainOption {
                        good: Good::Wood,
                        amount: 1,
                    },
                ],
            },
            game.state_hash(),
            serde_json::json!({ "space": "Forest" }),
        );
        game.next_decision_id += 1;
        game.pending = Some(decision.clone());
        assert!(game.has_pending());

        let integrity = game.integrity_hash();
        let saved = game.save_json().unwrap();

        let mut restored = Game::load_json(&saved).unwrap();
        assert_eq!(
            restored.integrity_hash(),
            integrity,
            "integrity hash must survive save/load"
        );
        assert_eq!(
            restored.pending(),
            Some(&decision),
            "pending decision must survive save/load"
        );
        assert_eq!(
            restored.next_decision_id, 1,
            "decision counter must survive save/load"
        );
        assert!(restored.has_pending());

        // Resume: the stored state_hash_before still matches, so the choice applies.
        let food_before = restored.public.players[0].supply.food;
        restored
            .resolve_pending(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Food,
                    amount: 2,
                },
            })
            .unwrap();
        assert_eq!(restored.public.players[0].supply.food, food_before + 2);
        assert!(!restored.has_pending(), "decision cleared after resolution");
    }

    /// A mismatch between the recorded `state_hash_before` and the current
    /// state must refuse the resolution and keep the decision pending.
    #[test]
    fn pending_decision_rejects_a_changed_state_and_stays_pending() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 12,
            additional_action_space_enabled: false,
        });
        game.pending = Some(PendingDecision::new(
            game.next_decision_id,
            0,
            PendingKind::ChooseGain {
                source_card: "A001".into(),
                options: vec![GainOption {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            game.state_hash(),
            serde_json::json!({}),
        ));
        // Mutate the game after the decision was created.
        game.public.players[0].supply.wood += 1;

        let err = game
            .resolve_pending(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Food,
                    amount: 1,
                },
            })
            .unwrap_err();
        assert!(err.contains("state hash mismatch"), "got: {err}");
        assert!(
            game.has_pending(),
            "decision must stay pending after a rejected resume"
        );
    }

    /// Only one pending decision can be outstanding: resolving without one is
    /// an explicit error rather than a silent no-op.
    #[test]
    fn resolving_without_a_pending_decision_is_an_error() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 13,
            additional_action_space_enabled: false,
        });
        assert!(!game.has_pending());
        let err = game
            .resolve_pending(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Food,
                    amount: 1,
                },
            })
            .unwrap_err();
        assert!(err.contains("no pending decision"), "got: {err}");
    }

    /// Minimum reproduction for P1-B (Issue #268): the previous
    /// `resolve_pending` called `take()` before validating, so a selection that
    /// was not one of the offered options destroyed the decision and left the
    /// game unresolvable. The decision, the state hash and the supply must all
    /// be untouched by the rejected attempt.
    #[test]
    fn an_invalid_selection_leaves_the_decision_and_the_state_unchanged() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 41,
            additional_action_space_enabled: false,
        });
        let options = vec![
            GainOption {
                good: Good::Food,
                amount: 1,
            },
            GainOption {
                good: Good::Wood,
                amount: 2,
            },
        ];
        let decision = PendingDecision::new(
            game.next_decision_id,
            0,
            PendingKind::ChooseGain {
                source_card: "A001".into(),
                options,
            },
            game.state_hash(),
            serde_json::json!({}),
        );
        game.pending = Some(decision.clone());

        let hash_before = game.state_hash();
        let integrity_before = game.integrity_hash();
        let supply_before = game.public.players[0].supply.clone();

        // Stone is not offered.
        let err = game
            .resolve_pending(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Stone,
                    amount: 1,
                },
            })
            .unwrap_err();
        assert!(
            err.contains("not in available options"),
            "the selection must be rejected as unavailable, got: {err}"
        );
        assert_eq!(
            game.pending(),
            Some(&decision),
            "a rejected selection must not consume the decision"
        );
        assert_eq!(game.state_hash(), hash_before, "state must be unchanged");
        assert_eq!(
            game.integrity_hash(),
            integrity_before,
            "no bookkeeping may change either"
        );
        assert_eq!(
            game.public.players[0].supply, supply_before,
            "no resource may be granted"
        );

        // The decision is still usable: a legal option now succeeds.
        game.resolve_pending(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Wood,
                amount: 2,
            },
        })
        .expect("a legal selection must still resolve after a rejected attempt");
        assert_eq!(game.public.players[0].supply.wood, supply_before.wood + 2);
        assert!(!game.has_pending());
    }

    /// Same defect, different branch: a resolution of the wrong kind used to be
    /// an error raised *after* the decision had already been taken.
    #[test]
    fn a_resolution_of_the_wrong_kind_keeps_the_decision_pending() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        });
        let decision = PendingDecision::new(
            game.next_decision_id,
            0,
            PendingKind::ChooseGain {
                source_card: "A001".into(),
                options: vec![GainOption {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            game.state_hash(),
            serde_json::json!({}),
        );
        game.pending = Some(decision.clone());
        let mut cost = BTreeMap::new();
        cost.insert(Good::Wood, 1);

        let err = game
            .resolve_pending(PendingResolution::ChoosePayment {
                chosen: PaymentOption { cost },
            })
            .unwrap_err();
        assert!(err.contains("does not match"), "got: {err}");
        assert_eq!(
            game.pending(),
            Some(&decision),
            "a kind mismatch must not consume the decision"
        );
    }

    /// Minimum reproduction for the ChoosePayment atomicity requirement
    /// (Issue #268): `Food` sorts before `Wood`, so the old sequential loop
    /// deducted the affordable food and only then failed on the wood.
    #[test]
    fn a_failed_multi_good_payment_leaves_no_partial_deduction() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 43,
            additional_action_space_enabled: false,
        });
        game.public.players[0].supply.food = 1;
        game.public.players[0].supply.wood = 1;

        let mut cost = BTreeMap::new();
        cost.insert(Good::Food, 1);
        cost.insert(Good::Wood, 5);
        let offered = PaymentOption { cost };
        let decision = PendingDecision::new(
            game.next_decision_id,
            0,
            PendingKind::ChoosePayment {
                card_id: "A002".into(),
                options: vec![offered.clone()],
            },
            game.state_hash(),
            serde_json::json!({}),
        );
        game.pending = Some(decision.clone());

        // The offered option is legal as a *choice*, but unaffordable.
        let err = game
            .resolve_pending(PendingResolution::ChoosePayment {
                chosen: offered.clone(),
            })
            .unwrap_err();
        assert!(err.contains("insufficient"), "got: {err}");
        assert_eq!(
            game.public.players[0].supply.food, 1,
            "the affordable prefix of the cost must not be deducted"
        );
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(
            game.pending(),
            Some(&decision),
            "a failed payment must not consume the decision"
        );

        // Once affordable, the same choice deducts the whole cost exactly once.
        game.public.players[0].supply.wood = 5;
        let hash_after_topup = game.state_hash();
        game.pending.as_mut().unwrap().state_hash_before = hash_after_topup;
        game.resolve_pending(PendingResolution::ChoosePayment { chosen: offered })
            .expect("an affordable payment resolves");
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].supply.wood, 0);
    }

    /// Per-card use limits and the event budget are both enforced (Issue #266
    /// acceptance: "use limits and unbounded-chain guards proven by tests").
    #[test]
    fn card_use_limit_and_event_budget_are_enforced() {
        use crate::card_events::dispatch_start_round;
        use crate::cards::CardSet;
        // Build a two-card chain where the same card fires repeatedly.
        let set = CardSet {
            definitions: vec![crate::cards::CardDefinition {
                use_limit: None,
                id: "LOOP".into(),
                kind: crate::cards::CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![crate::cards::CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut players = vec![crate::model::Player::new(0, 0)];
        for _ in 0..5 {
            players[0].played_cards.push("LOOP".into());
        }
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut uses = std::collections::BTreeMap::new();
        let mut uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;

        // Budget generous: all five instances resolve and each is counted.
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 5);
        assert_eq!(
            uses.get(&format!("LOOP:{:?}", EventKind::RoundStart)),
            Some(&5),
            "each resolution must be counted"
        );
        assert_eq!(budget, 59, "one budget unit per resolved effect");

        // Now a budget of 2 must stop the chain mid-way with an explicit error.
        let mut players2 = vec![crate::model::Player::new(0, 0)];
        for _ in 0..5 {
            players2[0].played_cards.push("LOOP".into());
        }
        let mut uses2 = std::collections::BTreeMap::new();
        let mut uses_game2 = std::collections::BTreeMap::new();
        let mut budget2 = 2u32;
        let mut pending2 = None;
        let err = dispatch_start_round(
            &set,
            &mut players2,
            &mut cards,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut budget2,
            &mut uses2,
            &mut uses_game2,
            &card_use_limits,
            &mut pending2,
            &[],
        )
        .unwrap_err();
        assert!(err.contains("budget exhausted"), "got: {err}");
        assert_eq!(budget2, 0, "the budget is fully consumed before the error");
        assert_eq!(
            players2[0].supply.food, 2,
            "only the affordable prefix of the chain resolved"
        );
    }

    /// A save whose Step 3 bookkeeping (here: the pending decision) was edited
    /// after the fact must be rejected on load. This is the defence the
    /// `integrity_hash` stamping in `save_json`/`load_json` provides.
    #[test]
    fn a_tampered_pending_decision_is_rejected_on_load() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 21,
            additional_action_space_enabled: false,
        });
        game.pending = Some(PendingDecision::new(
            0,
            0,
            PendingKind::ChooseGain {
                source_card: "A001".into(),
                options: vec![GainOption {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            game.state_hash(),
            serde_json::json!({}),
        ));
        let saved = game.save_json().unwrap();
        assert!(
            Game::load_json(&saved).is_ok(),
            "the untampered save must load"
        );

        // Tamper: change the pending decision's options (a bigger gain).
        let tampered = saved.replace("\"amount\": 1", "\"amount\": 99");
        assert_ne!(tampered, saved, "the tamper must actually change the file");
        let err = Game::load_json(&tampered).unwrap_err();
        assert!(
            err.contains("integrity"),
            "tampering must be caught by the integrity stamp, got: {err}"
        );
    }

    /// A legacy (pre-Step3) save has no integrity stamp and no pending
    /// decision; it must still load, while one that somehow carries a pending
    /// decision is refused.
    #[test]
    fn a_legacy_save_without_a_stamp_still_loads() {
        let game = Game::new(Config {
            players: 2,
            seed: 22,
            additional_action_space_enabled: false,
        });
        let mut value: serde_json::Value =
            serde_json::from_str(&game.save_json().unwrap()).unwrap();
        // Drop the stamp to emulate a pre-Step3 save.
        value["log"]
            .as_object_mut()
            .unwrap()
            .remove("integrity_hash");
        let legacy = serde_json::to_string(&value).unwrap();
        assert!(
            Game::load_json(&legacy).is_ok(),
            "a legacy save without the stamp must keep loading"
        );

        // Same file, but with a pending decision injected: refuse it.
        value["pending"] = serde_json::json!({
            "id": 0,
            "player": 0,
            "kind": {"kind": "custom", "source_card": "A001", "payload": null},
            "state_hash_before": "",
            "context": null
        });
        let forged = serde_json::to_string(&value).unwrap();
        let err = Game::load_json(&forged).unwrap_err();
        assert!(
            err.contains("legacy save must not carry a pending decision"),
            "got: {err}"
        );
    }

    /// The event budget bounds one action's chain and is replenished for the
    /// next action, so it cannot starve a long game.
    #[test]
    fn the_event_budget_is_replenished_per_action() {
        use crate::model::DEFAULT_EVENT_BUDGET;
        let mut game = Game::new(Config {
            players: 2,
            seed: 23,
            additional_action_space_enabled: false,
        });
        // Simulate a chain that consumed the whole budget in a previous action.
        game.event_budget = 0;
        let obs = game.observation(game.public.active_player).unwrap();
        let legal = game.legal_spaces();
        use crate::policy::DetailPolicy;
        let action = crate::policy::SimpleDetails
            .produce(&obs, legal[0])
            .expect("a detail for the first legal space");
        game.apply(action).unwrap();
        assert_eq!(
            game.event_budget, DEFAULT_EVENT_BUDGET,
            "a new action must start from the full budget, not a depleted one"
        );
    }

    /// The production engine path must enforce the same guards as the
    /// dispatcher: a card's declared per-round use limit is honoured by a real
    /// CommittedAction, not just by a direct dispatcher call.
    #[test]
    fn a_real_card_use_limit_is_enforced_through_the_engine() {
        use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
        // Occupation whose effects fire on every worker placement, limited to
        // one resolution per round.
        let card = |id: &str| CardDefinition {
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGain {
                space: crate::model::Space::DayLaborer,
                good: Good::Wood,
                amount: 1,
            }],
            use_limit: Some(1),
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![card("LIMITED"), card("USER")],
        };
        let mut game = Game::new(Config {
            players: 2,
            seed: 31,
            additional_action_space_enabled: false,
        });
        // Install the probe set directly: the deck-shape validation applies to
        // real pools, while this test isolates the use-limit guard.
        game.card_set = std::sync::Arc::new(set.clone());
        game.card_use_limits = set
            .definitions
            .iter()
            .filter_map(|c| c.use_limit.map(|l| (c.id.clone(), l)))
            .collect();
        game.cards = crate::cards::CardState {
            discarded: Default::default(),
            hands: vec![vec![], vec![]],
            undealt: vec![],
        };
        // Both cards are played in front of the ACTIVE player, so both would
        // fire on DayLaborer and the second one must hit its limit.
        let active = game.public.active_player;
        // The same id twice: two resolutions of ONE limited card. This isolates
        // the limit from card-count effects.
        game.public.players[active].played_cards =
            vec!["LIMITED".to_string(), "LIMITED".to_string()];

        // The engine reads the limit from card data.
        assert_eq!(game.card_use_limits.get("LIMITED"), Some(&1));

        // A legal DayLaborer action must fail: the second resolution hits the
        // limit, which the engine reports rather than silently over-granting.
        let action = crate::engine::Action {
            space: crate::model::Space::DayLaborer,
            detail: crate::engine::Detail::None,
        };
        let err = game.apply(action).unwrap_err();
        assert!(
            err.contains("use limit"),
            "the production path must enforce the declared limit, got: {err}"
        );
    }

    /// A card without a declared limit resolves freely, so limits are opt-in
    /// data and do not change existing card behaviour.
    #[test]
    fn cards_without_a_declared_limit_are_unlimited() {
        use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
        let set = CardSet {
            definitions: vec![CardDefinition {
                id: "FREE".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerGain {
                    space: crate::model::Space::DayLaborer,
                    good: Good::Wood,
                    amount: 1,
                }],
                use_limit: None,
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut game = Game::new(Config {
            players: 2,
            seed: 32,
            additional_action_space_enabled: false,
        });
        game.card_set = std::sync::Arc::new(set.clone());
        game.card_use_limits = set
            .definitions
            .iter()
            .filter_map(|c| c.use_limit.map(|l| (c.id.clone(), l)))
            .collect();
        game.cards = crate::cards::CardState {
            discarded: Default::default(),
            hands: vec![vec![], vec![]],
            undealt: vec![],
        };
        assert!(
            game.card_use_limits.is_empty(),
            "no limit declared means no entry"
        );
        let active = game.public.active_player;
        game.public.players[active].played_cards.push("FREE".into());
        game.apply(crate::engine::Action {
            space: crate::model::Space::DayLaborer,
            detail: crate::engine::Detail::None,
        })
        .unwrap();
        assert_eq!(
            game.public.players[active].supply.wood, 1,
            "an unlimited card resolves normally"
        );
    }

    /// End-to-end test for Issue #268 completion condition:
    /// real card event → pause → save → restore → resolve → resume → replay succeeds consistently.
    ///
    /// This test uses a real card (PendingProbe) that triggers a pending decision during
    /// the post-work card effect chain, exercises the full pause/resume cycle including
    /// save/restore, and verifies the replay produces identical state.
    #[test]
    fn e2e_real_card_event_pause_save_restore_resolve_resume_replay() {
        use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
        use crate::engine::Action;
        use crate::model::Space;

        // Create a valid card set with 14 occupations and 14 minor improvements
        // (required by CardState::deal for 2 players: 7 cards of each kind per player).
        let mut definitions = Vec::new();
        // The probe card that triggers a pending decision on worker completion (Occupation played via Lessons)
        definitions.push(CardDefinition {
            use_limit: None,
            id: "CHOICE_CARD".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PendingProbe {
                options: vec![(Good::Food, 2), (Good::Wood, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        // Add 13 more occupations to reach 14 total
        for i in 1..=13 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("OCC_{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        // Add 14 minor improvements
        for i in 1..=14 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("MINOR_{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 1,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let set = CardSet { definitions };

        // Create a game with the custom card set and exact initial hands from the start
        let active = 0; // We'll make player 0 the active player
                        // Split 14 occupations and 14 minors between the two players (7 each)
        let occ_ids: Vec<String> = (1..=13).map(|i| format!("OCC_{i}")).collect();
        let minor_ids: Vec<String> = (1..=14).map(|i| format!("MINOR_{i}")).collect();
        let mut hands = vec![
            vec!["CHOICE_CARD".to_string()], // Player 0 gets the probe card (Occupation)
            vec![],
        ];
        // Player 0: probe card (Occupation) + 6 more occupations + 7 minor improvements = 14 cards
        hands[0].extend(occ_ids.iter().take(6).cloned());
        hands[0].extend(minor_ids[0..7].iter().cloned());
        // Player 1: 7 occupations + 7 minor improvements = 14 cards
        hands[1].extend(occ_ids[6..13].iter().cloned());
        hands[1].extend(minor_ids[7..14].iter().cloned());

        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            set.clone(),
            hands.clone(),
        )
        .expect("game creation must succeed");
        // Ensure player 0 is the active player (start player)
        game.public.active_player = active;
        game.public.start_player = active;
        game.card_use_limits = set
            .definitions
            .iter()
            .filter_map(|c| c.use_limit.map(|l| (c.id.clone(), l)))
            .collect();

        // First worker action: Player 0 uses Lessons to play the probe card (Occupation).
        // This triggers a pause during AfterWorker phase (probe card fires in Interrupt phase).
        // We resolve it AND resume the continuation to complete the play action.
        let play_action = Action {
            space: Space::Lessons,
            detail: crate::engine::Detail::PlayOccupation {
                card_id: "CHOICE_CARD".into(),
            },
        };
        let play_result = game.apply_with_plans(
            play_action,
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        );
        assert!(
            matches!(play_result, Ok(Transition::Paused(_))),
            "playing probe card should pause during AfterWorker, got: {play_result:?}"
        );
        assert!(game.has_pending(), "pending decision after play action");
        // Resolve the pause AND resume the continuation (completes the work action)
        let play_resolution = crate::pending::PendingResolution::ChooseGain {
            chosen: crate::pending::GainOption {
                good: Good::Food,
                amount: 2,
            },
        };
        let play_resume_result = game
            .resolve_pending_and_resume(play_resolution)
            .expect("resolve and resume for play action must succeed");
        assert_eq!(
            play_resume_result,
            Transition::Completed,
            "play action resume should complete"
        );
        assert!(
            !game.has_pending(),
            "no pending decision after play action resume"
        );

        // Second worker action: Player 1 does a dummy action (DayLaborer) so turn advances back to player 0.
        let dummy_action = Action {
            space: Space::DayLaborer,
            detail: crate::engine::Detail::None,
        };
        game.apply(dummy_action).expect("dummy action must succeed");

        // Third worker action: Player 0 uses Forest. The probe card is now in played_cards,
        // so its PendingProbe effect will fire during the AfterWorker -> Interrupt phase chain,
        // triggering the pause we want to test.
        let action = Action {
            space: Space::Forest,
            detail: crate::engine::Detail::None,
        };
        let result = game.apply_with_plans(
            action.clone(),
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        );

        // The chain should pause with a pending decision
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "worker action should pause, got: {result:?}"
        );
        assert!(
            game.has_pending(),
            "game should have pending decision after pause"
        );

        // Save the game state (includes the pending decision with continuation)
        let saved = game.save_json().expect("save must succeed");
        let integrity_hash = game.integrity_hash();

        // Restore the game from save
        let mut restored = Game::load_json(&saved).expect("load must succeed");
        assert_eq!(
            restored.integrity_hash(),
            integrity_hash,
            "integrity hash must survive save/load"
        );
        assert!(
            restored.has_pending(),
            "pending decision must survive save/load"
        );

        // Resolve the pending decision AND resume the continuation
        let food_before = restored.public.players[active].supply.food;
        let resolution = crate::pending::PendingResolution::ChooseGain {
            chosen: crate::pending::GainOption {
                good: Good::Food,
                amount: 2,
            },
        };
        let resume_result = restored
            .resolve_pending_and_resume(resolution)
            .expect("resolve and resume must succeed");

        // The action should now be fully completed
        assert_eq!(
            resume_result,
            Transition::Completed,
            "resume should complete the action"
        );
        assert!(
            !restored.has_pending(),
            "decision should be cleared after resolution"
        );

        // Verify the choice was applied (the resolution grants 2 food). The
        // absolute total is not asserted: the play action earlier in the game
        // also resolved a probe choice, so only the delta is meaningful.
        assert_eq!(
            restored.public.players[active].supply.food,
            food_before + 2,
            "the resumed choice must grant exactly its 2 food"
        );

        // Verify the action completed for real (space marked used, worker placed):
        // a resume that merely applied the choice would leave these unset.
        assert!(
            restored.public.used.contains(&Space::Forest),
            "action space should be marked used"
        );
        assert_eq!(
            restored.public.workers_placed[active], 2,
            "both of player 0's workers (Lessons then Forest) must be placed"
        );

        // Now test replay: replay the events from the restored game and verify
        // the final state matches
        let replayed = Game::replay_with_setup_and_start_player(
            restored.config.clone(),
            (*restored.card_set).clone(),
            restored.log.initial_hands.clone(),
            restored.log.initial_start_player_override,
            &restored.log.events,
        )
        .expect("replay must succeed");

        // The replayed game should have the same state hash as the restored game
        assert_eq!(
            replayed.state_hash(),
            restored.state_hash(),
            "replay must produce identical state hash"
        );
        assert_eq!(
            replayed.integrity_hash(),
            restored.integrity_hash(),
            "replay must produce identical integrity hash"
        );

        // Verify the replayed game also has the final food total and used space
        assert_eq!(
            replayed.public.players[active].supply.food,
            restored.public.players[active].supply.food,
            "replay must reproduce the final food total"
        );
        assert!(
            replayed.public.used.contains(&Space::Forest),
            "replay must have the used space"
        );
        assert_eq!(
            replayed.public.workers_placed, restored.public.workers_placed,
            "replay must reproduce the worker placements"
        );
    }

    /// R2-P0-2 regression: the one-shot `apply` API must refuse a card-effect
    /// interrupt with a precise `Err` and leave the game byte-for-byte unchanged,
    /// instead of silently committing a mid-action state that later surfaces as
    /// an opaque "illegal space" refusal.
    #[test]
    fn apply_rejects_a_card_interrupt_without_changing_state() {
        use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
        use crate::engine::Action;
        use crate::model::Space;

        // The probe must queue a decision with NO headless default so the
        // one-shot refusal contract below stays exercised. `ChooseGain`
        // itself now takes the first printed free gain on the one-shot path
        // (the E122/E105/B156 mandatory-choice precedent, needed by the m7
        // seeded benchmark), so a non-empty offer would be auto-resolved
        // with `Ok` instead of refused. An empty offer list keeps returning
        // `None` via the `!options.is_empty()` guard in
        // `PendingKind::default_resolution`, which is exactly the
        // "genuinely needs a player choice" shape this regression guards.
        let probe = CardDefinition {
            use_limit: None,
            id: "PROBE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PendingProbe { options: vec![] }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![probe],
        };

        let mut game = Game::new(Config {
            players: 2,
            seed: 51,
            additional_action_space_enabled: false,
        });
        game.card_set = std::sync::Arc::new(set.clone());
        game.card_use_limits = std::collections::BTreeMap::new();
        game.cards = crate::cards::CardState {
            discarded: Default::default(),
            hands: vec![vec![], vec![]],
            undealt: vec![],
        };
        let active = game.public.active_player;
        game.public.players[active]
            .played_cards
            .push("PROBE".into());

        let hash_before = game.state_hash();
        let food_before = game.public.players[active].supply.food;
        let wood_before = game.public.players[active].supply.wood;
        let used_before = game.public.used.clone();
        let workers_before = game.public.workers_placed.clone();

        let action = Action {
            space: Space::Forest,
            detail: crate::engine::Detail::None,
        };
        let err = game.apply(action).unwrap_err();
        assert!(
            err.contains("cannot represent an"),
            "apply must refuse with a precise Err, got: {err}"
        );
        // No state change at all: no pending, no hash drift, no resources granted.
        assert!(!game.has_pending(), "no mid-action pause may be committed");
        assert_eq!(game.state_hash(), hash_before, "state must be unchanged");
        assert_eq!(
            game.public.players[active].supply.food, food_before,
            "food must be unchanged"
        );
        assert_eq!(
            game.public.players[active].supply.wood, wood_before,
            "wood must be unchanged"
        );
        assert_eq!(game.public.used, used_before, "no space may be marked used");
        assert_eq!(
            game.public.workers_placed, workers_before,
            "no worker may be placed"
        );
    }

    /// R2-P1-1 regression: a pending work resume must re-check that the frozen
    /// action's space is still revealed/available. A stale or tampered save must
    /// not smuggle a space that is not on the board into `used`.
    #[test]
    fn resume_rejects_a_space_that_is_not_available_at_resume_time() {
        use crate::engine::Action;
        use crate::model::Space;

        let mut game = Game::new(Config {
            players: 2,
            seed: 61,
            additional_action_space_enabled: false,
        });
        // `Copse` is an additional space and additional spaces are OFF, so it is not
        // on this board.
        let bogus = Space::Copse;
        assert!(
            !game.available_spaces_for_resume().contains(&bogus),
            "the probe space must genuinely be unavailable"
        );

        game.pending = Some(PendingDecision {
            id: 0,
            player: 0,
            kind: PendingKind::ChooseGain {
                source_card: "PROBE".into(),
                options: vec![GainOption {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            state_hash_before: game.state_hash(),
            context: serde_json::json!({}),
            continuation: Continuation::PostWork {
                player: 0,
                resume: PostWorkResume {
                    step: ChainStep::AfterWorker,
                    phase: crate::card_events::TriggerPhase::Interrupt,
                    after: ChainPosition {
                        card_index: 0,
                        effect_index: 0,
                    },
                    space_applied: false,
                },
                completion: Box::new(WorkCompletion {
                    action: Action {
                        space: bogus,
                        detail: crate::engine::Detail::None,
                    },
                    previous_player: game.public.players[0].clone(),
                    placement: None,
                    harvest_plans: None,
                    breeding_plans: None,
                    site_manager_baked: false,
                    logged_before: String::new(),
                }),
            },
        });
        let food_before = game.public.players[0].supply.food;
        let used_before = game.public.used.clone();
        let workers_before = game.public.workers_placed.clone();

        let err = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Food,
                    amount: 1,
                },
            })
            .unwrap_err();
        assert!(
            err.contains("not available at resume time"),
            "the resume must refuse an unavailable space, got: {err}"
        );
        // Refused atomically: nothing applied, decision preserved.
        assert_eq!(game.public.used, used_before, "no space may be marked used");
        assert_eq!(
            game.public.workers_placed, workers_before,
            "no worker may be placed"
        );
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "the choice must not be applied"
        );
        assert!(game.has_pending(), "the decision must stay resolvable");
    }

    /// P1-1 (PR #352 Round 2): a paused work action may not resume onto a space
    /// that is already used -- including one used by another player. With
    /// `space_applied == false` the original availability filter
    /// (`available_spaces_for_resume`) is re-run, which excludes used spaces, so
    /// a stale or tampered save is refused atomically.
    #[test]
    fn resume_rejects_another_player_s_used_space() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Good, Space};
        use crate::pending::{
            ChainPosition, ChainStep, Continuation, GainOption, PendingDecision, PendingKind,
            PendingResolution, PostWorkResume, WorkCompletion,
        };

        let mut game = Game::new(Config {
            players: 2,
            seed: 61,
            additional_action_space_enabled: false,
        });
        let space = Space::DayLaborer;

        // Another player used the space this round: it is no longer available.
        game.public.used.insert(space);
        assert!(!game.available_spaces_for_resume().contains(&space));

        game.pending = Some(PendingDecision {
            id: 0,
            player: 0,
            kind: PendingKind::ChooseGain {
                source_card: "PROBE".into(),
                options: vec![GainOption {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            state_hash_before: game.state_hash(),
            context: serde_json::json!({}),
            continuation: Continuation::PostWork {
                player: 0,
                resume: PostWorkResume {
                    step: ChainStep::AfterWorker,
                    phase: crate::card_events::TriggerPhase::Interrupt,
                    after: ChainPosition {
                        card_index: 0,
                        effect_index: 0,
                    },
                    space_applied: false,
                },
                completion: Box::new(WorkCompletion {
                    action: Action {
                        space,
                        detail: Detail::None,
                    },
                    previous_player: game.public.players[0].clone(),
                    placement: None,
                    harvest_plans: None,
                    breeding_plans: None,
                    site_manager_baked: false,
                    logged_before: String::new(),
                }),
            },
        });
        let used_before = game.public.used.clone();
        let workers_before = game.public.workers_placed.clone();
        let food_before = game.public.players[0].supply.food;

        let err = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Food,
                    amount: 1,
                },
            })
            .unwrap_err();
        assert!(
            err.contains("not available at resume time"),
            "the resume must refuse a used space, got: {err}"
        );
        // Refused atomically: nothing applied, decision preserved.
        assert_eq!(game.public.used, used_before, "no space may be marked used");
        assert_eq!(
            game.public.workers_placed, workers_before,
            "no worker may be placed"
        );
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "the choice must not be applied"
        );
        assert!(game.has_pending(), "the decision must stay resolvable");
    }

    /// ChooseTriggerOrder deserializes without `site` field (legacy save compat).
    /// Missing `site` defaults to WorkerPlaced via serde(default).
    #[test]
    fn choose_trigger_order_legacy_without_site_deserializes() {
        use crate::card_events::TriggerPhase;
        use crate::registry::EventKind;

        // JSON without `site` field (legacy format)
        let json = r#"{
                    "kind": "choose_trigger_order",
                    "phase": "after",
                    "triggers": [["CARD1", 0, "Effect 1"], ["CARD2", 1, "Effect 2"]]
                }"#;

        let kind: PendingKind = serde_json::from_str(json).unwrap();
        match kind {
            PendingKind::ChooseTriggerOrder {
                phase,
                site,
                triggers,
            } => {
                assert_eq!(phase, TriggerPhase::After);
                assert_eq!(
                    site,
                    EventKind::WorkerPlaced,
                    "missing site defaults to WorkerPlaced"
                );
                assert_eq!(triggers.len(), 2);
            }
            other => panic!("expected ChooseTriggerOrder, got: {other:?}"),
        }
    }

    /// The m7 seeded-benchmark fix: ChooseTriggerOrder has a headless default
    /// that resolves the group in offer order, so a one-shot `apply` whose
    /// resumed post-work chain re-derives a simultaneous-trigger group
    /// (A024 + C058 after Farmland) no longer aborts. The interactive path
    /// still receives the choice; replay re-derives the same default, so the
    /// recorded `pending_resolution` event stays hash-stable.
    #[test]
    fn choose_trigger_order_headless_default_is_offer_order() {
        let kind = PendingKind::ChooseTriggerOrder {
            phase: TriggerPhase::After,
            site: EventKind::WorkerPlaced,
            triggers: vec![
                (
                    "A024".into(),
                    1,
                    "AfterWorkerSpaceBakeBread { spaces: [Farmland, Cultivation] }".into(),
                ),
                (
                    "C058".into(),
                    1,
                    "AfterWorkerGainIfStockAtMost { matcher: Wood, good: Wood, max: 5 }".into(),
                ),
            ],
        };
        let resolution = kind
            .default_resolution()
            .expect("trigger order must resolve headlessly after the m7 fix");
        match resolution {
            PendingResolution::ChooseTriggerOrder { chosen_order } => {
                assert_eq!(chosen_order, vec![0, 1], "offer order must be identity");
            }
            other => panic!("expected ChooseTriggerOrder resolution, got: {other:?}"),
        }
        // The default must stay a legal answer for the same decision.
        let decision = PendingDecision::new(
            1,
            0,
            kind,
            "hash".into(),
            serde_json::json!({ "phase": "After" }),
        );
        let PendingResolution::ChooseTriggerOrder { chosen_order } = decision
            .headless_default_resolution()
            .expect("decision-level default exists")
        else {
            panic!("expected ChooseTriggerOrder resolution");
        };
        decision
            .validate_resolution(&PendingResolution::ChooseTriggerOrder { chosen_order })
            .expect("the identity order must validate against the pending");
    }

    /// PhaseTriggerData deserializes with legacy `event_kind` field only.
    /// The custom Deserialize implementation converts `event_kind` to `site`.
    #[test]
    fn phase_trigger_data_legacy_event_kind_deserializes() {
        use crate::model::Space;
        use crate::registry::EventKind;

        // JSON with legacy `event_kind` but no `site` field
        let json = r#"{
                    "space": "forest",
                    "improvement": null,
                    "baked": false,
                    "previous_player": null,
                    "used_spaces": [],
                    "event_kind": "clay_construction"
                }"#;

        let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
        assert_eq!(trigger.site, EventKind::ClayConstruction);
        assert_eq!(trigger.event_kind, EventKind::ClayConstruction);
        assert_eq!(trigger.space, Some(Space::Forest));
    }

    /// PhaseTriggerData deserializes with new `site` field (takes precedence over event_kind).
    #[test]
    fn phase_trigger_data_new_site_field_takes_precedence() {
        use crate::registry::EventKind;

        // JSON with both `site` and `event_kind` - site should win
        let json = r#"{
                    "space": null,
                    "improvement": null,
                    "baked": false,
                    "previous_player": null,
                    "used_spaces": [],
                    "site": "bake",
                    "event_kind": "worker_placed"
                }"#;

        let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
        assert_eq!(trigger.site, EventKind::Bake);
        assert_eq!(trigger.event_kind, EventKind::Bake); // synced to site
    }

    /// PhaseTriggerData: the `site` field wins by presence even when its value
    /// is the WorkerPlaced default, matching the documented "site takes
    /// precedence when present" behavior (review P3-2).
    #[test]
    fn phase_trigger_data_site_present_wins_over_event_kind() {
        use crate::registry::EventKind;

        let json = r#"{
                    "space": null,
                    "improvement": null,
                    "baked": false,
                    "previous_player": null,
                    "used_spaces": [],
                    "site": "worker_placed",
                    "event_kind": "bake"
                }"#;

        let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
        assert_eq!(trigger.site, EventKind::WorkerPlaced);
        assert_eq!(trigger.event_kind, EventKind::WorkerPlaced); // synced to site
    }

    /// PhaseTriggerData: when both `site` and legacy `event_kind` are absent,
    /// the site defaults to WorkerPlaced.
    #[test]
    fn phase_trigger_data_missing_site_fields_default_to_worker_placed() {
        use crate::registry::EventKind;

        let json = r#"{
                    "space": null,
                    "improvement": null,
                    "baked": false,
                    "previous_player": null,
                    "used_spaces": []
                }"#;

        let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
        assert_eq!(trigger.site, EventKind::WorkerPlaced);
        assert_eq!(trigger.event_kind, EventKind::WorkerPlaced);
    }

    /// Regression (E136 PR #901 m7 seeded benchmark): a C082 owner's Day
    /// Laborer with enough food pauses the post-work chain for its optional
    /// building-resource exchange. The one-shot `apply` contract used by batch
    /// runs, AI policies and seeded benchmarks cannot represent that pause, so
    /// the whole action aborted with "action paused on a pending decision".
    /// The headless default declines the exchange, while the interactive path
    /// keeps the real decision; both answers must land on the same state hash.
    /// The distinct test name avoids collision with the sibling B063 test.
    #[test]
    fn headless_day_laborer_declines_c082_general_store_exchange() {
        use crate::cards::{verified_band_c_cards, verified_basic_card_set, CardKind};
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;

        let mut set = verified_basic_card_set(2).unwrap();
        let c082 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C082")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::MinorImprovement)
            .unwrap();
        set.definitions[replace_idx] = c082;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C082")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = vec!["C082".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand: Vec<String> = minors.iter().skip(6).take(7).cloned().collect();
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        // C082's play cost (1 wood + 1 clay) and its 2-food exchange cost.
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C082".into(),
            },
        })
        .expect("playing C082 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        let pre = game.public.players[0].supply.clone();
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };

        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless C082 declines the optional exchange");
        assert!(!headless.has_pending());
        let stock = &headless.public.players[0].supply;
        assert_eq!(
            stock.get(Good::Food),
            pre.get(Good::Food) + 2,
            "the Day Laborer gain still applies"
        );
        assert_eq!(
            stock.get(Good::Stone),
            pre.get(Good::Stone),
            "a decline receives no stone"
        );
        assert_eq!(
            stock.get(Good::Wood) + stock.get(Good::Clay) + stock.get(Good::Reed),
            pre.get(Good::Wood) + pre.get(Good::Clay) + pre.get(Good::Reed),
            "a decline pays and receives no other building resource"
        );

        let transition = game
            .apply_with_plans(action, None, None, &SimpleHarvestDetails)
            .expect("the interactive Day Laborer pauses for the printed choice");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": false }),
        })
        .expect("declining C082 resumes the Day Laborer");
        assert_eq!(
            game.state_hash(),
            headless.state_hash(),
            "declined interactive play and the headless default agree"
        );
    }
    #[test]
    fn work_phase_end_optional_action_roundtrip() {
        use crate::work_phase_end_triggers::FreeWorkPhaseEndAction;
        let decision = PendingDecision::new(
            42,
            1,
            PendingKind::WorkPhaseEndOptionalAction {
                source_card: "D130".into(),
                action: FreeWorkPhaseEndAction::BuildRoom,
            },
            "hash".into(),
            serde_json::json!({}),
        );
        let json = serde_json::to_string(&decision).unwrap();
        let restored: PendingDecision = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, decision);
        restored
            .validate_resolution(&PendingResolution::WorkPhaseEndOptionalAction { accepted: true })
            .unwrap();
        // Wrong-kind resolution must be refused.
        assert!(restored
            .validate_resolution(&PendingResolution::BakeBread { confirmed: true })
            .is_err());
    }
}

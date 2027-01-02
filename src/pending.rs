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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Next index into the canonical after-worker optional-tail scan order
    /// for THIS placement: 0=E148 reserved stable, 1=A142 Cord Maker,
    /// 2=C152 Puppeteer, 3=A150 Stagehand, 4=E095 Miller, 5=A159 Joiner of
    /// the Sea, 6=A156 Buyer, 7=A154 Paymaster, 8=A158 Culinary Artist,
    /// 9=C167 Cattle Buyer, 10=D149 Casual Worker, 11=A128 Riparian Builder,
    /// 12=tail exhausted.
    /// Existing cursor positions stay fixed when later slots are appended.
    /// C167's own next cursor is tracked separately below.
    /// The cursor advances when an offer is
    /// OPENED (whatever the answer), so a resolved first interrupt resumes
    /// at the next unopened scan instead of losing every later owner, and
    /// never re-offers an already-opened one. This is a per-placement
    /// continuation field, not a use count: the same card may legitimately
    /// fire again on the next placement. `#[serde(default)]` (0) keeps
    /// pre-existing saves loading; a save paused mid-tail by older code has
    /// no cursor and may re-scan from the start on its next resume.
    #[serde(default)]
    pub optional_tail_next: u8,
    /// `(seat, card_id)` pairs held in played areas when this placement's
    /// optional tail was first reached. Scans after a resume only open
    /// offers for these pairs: a card that ENTERS a played area during this
    /// same placement (e.g. played for free by an accepted C152 interrupt)
    /// must not retroactively trigger on the placement that was already in
    /// progress; it fires from the next placement on. `None` (the serde
    /// default for older saves) means no snapshot has been captured yet;
    /// the runner captures one lazily at its first scan. Current-state
    /// legality (resources, hands, targets) is still re-evaluated per scan.
    #[serde(default)]
    pub optional_tail_eligible: Option<OptionalTailEligibility>,
}

/// Trigger-time eligibility snapshot for the optional tail (see
/// `PostWorkResume::optional_tail_eligible`).
pub type OptionalTailEligibility = Vec<(usize, String)>;

/// Read `optional_tail_eligible` stamped into a decision context by
/// `stamp_optional_tail`, if present.
pub(crate) fn optional_tail_eligibility_from_context(
    context: &serde_json::Value,
) -> Option<OptionalTailEligibility> {
    let value = context.get("optional_tail_eligible")?;
    serde_json::from_value(value.clone()).ok()
}

/// C167's canonical position in the after-worker optional-tail scan order.
/// Keep this slot independent of the terminator: later cards may extend the
/// tail after C167 without changing where C167 resumes.
pub const OPTIONAL_TAIL_C167: u8 = 9;
/// The first scan to try after C167 opens, whether it is accepted or declined.
pub const OPTIONAL_TAIL_C167_NEXT: u8 = OPTIONAL_TAIL_C167 + 1;

/// Index one past the last scan of the canonical after-worker optional-tail
/// order (see `PostWorkResume::optional_tail_next`).
pub const OPTIONAL_TAIL_DONE: u8 = 12;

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
    /// A097 Freshman: the Bake Bread action was replaced by a free
    /// occupation play, so resume must cancel the bake while still
    /// committing the worker placement exactly once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub a097_bake_cancelled: bool,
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
        /// B087 日雇い農夫: the chain to resume once the renovation phases are
        /// done (the Day Laborer work step that offered the renovation).
        /// `None` keeps the original free-renovation behaviour; the field is
        /// skipped when absent so existing saves keep their exact bytes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<Box<Continuation>>,
    },
    /// Work-phase gains have settled. Start returning home after the room decision.
    AfterWorkPhaseRooms,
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
        /// Source card ID ("A024", "B025" or "C025").
        source_card: String,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
    },
    /// B016 解体ハンマー (Mining Hammer): after a renovation the owner MAY build
    /// `free_stables` stables without paying wood. The decision carries the farm
    /// cells that were legal stable sites when the renovation resolved; the
    /// player answers with one cell or declines. Appended at the enum tail so
    /// pre-B016 saves keep loading.
    RenovationExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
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
    /// Work phase end optional-action offer (Issue #2168 / old Issue #1949
    /// split 1/2): the player chooses whether to execute the granted free
    /// action at the end of the work phase. The decision carries only the
    /// free action; presentation and application wiring are split 2/2.
    /// Appended at the enum tail so pre-existing saves keep loading.
    WorkPhaseEndOptionalAction {
        source_card: String,
        action: crate::work_phase_end_triggers::FreeWorkPhaseEndAction,
    },
    /// E130 やり手 (Overachiever): the optional additional "Major or Minor
    /// Improvement" action granted immediately before the owner resolves a
    /// 「子供がほしい」 action space (BGA bug #188362 publisher ruling: the
    /// offer opens on placement, before the space's own family growth and
    /// before Basic Wish for Children's minor improvement).
    ///
    /// `options` are the same candidate shape A095 offers
    /// ([`MajorOrMinorOption`]), but each entry's `cost` already carries the
    /// printed "one lower in the chosen material" reduction: one entry per
    /// (improvement, material) pair, so the owner's material choice is part of
    /// the answer instead of being defaulted by the engine. The chosen
    /// position answers with `PendingResolution::MajorOrMinorImprovementAction`
    /// (`None` declines the printed 「〜できる」).
    ///
    /// Appended at the enum tail so pre-E130 saves keep loading.
    DiscountedImprovementAction {
        /// Source card ID (always `"E130"`).
        source_card: String,
        /// Offered candidates in offer order, each with its discounted cost.
        options: Vec<MajorOrMinorOption>,
        /// The space whose use opened the offer.
        trigger_space: crate::model::Space,
        /// The printed per-material reduction (always `1`).
        discount: u32,
        /// Whether an empty answer (decline) is accepted. E130 prints
        /// 「〜できる」, so this is `true`; the field exists so a future
        /// mandatory sibling can reuse the kind without guessing.
        declinable: bool,
    },
    /// Issue #2697: play exactly one card from the owner's hand, right after
    /// the source effect triggered. The generic nested-play vocabulary behind
    /// the round-start / returning-home dormant handlers (B097 Scholar,
    /// A152 Night-School Student): `options` freezes every hand occupation /
    /// minor improvement playable at offer time, each named by its stable hand
    /// card ID, so a stale decision can never play a different card. An
    /// occupation offer charges its `extra_food_cost` occupation fee on top of
    /// the printed cost; a minor improvement offer charges its normal printed
    /// cost (`extra_food_cost == 0`). Resolving with `None` declines when
    /// `declinable` (the printed optional); with no playable hand card the
    /// offer is never created. Appended at the enum tail so pre-#2697 saves
    /// keep loading.
    PlayOneHandCard {
        /// Source card ID that opened this decision (e.g. `"B097"`).
        source_card: String,
        /// Hand cards offered in offer order.
        options: Vec<HandPlayOption>,
        /// Whether an empty answer (decline) is accepted.
        declinable: bool,
    },
    /// C146 工房の助手 (Workshop Assistant): on play, the owner chooses
    /// exactly `count` distinct pairs from `candidate_pairs` to place on
    /// the card from the general supply (one pair per improvement in
    /// front, capped at the six possible pairs). Appended at the enum
    /// tail so pre-C146 saves keep loading.
    PlaceResourcePairsOnCard {
        /// Source card ID (always `"C146"`).
        source_card: String,
        /// The six candidate building-resource pairs.
        candidate_pairs: Vec<(Good, Good)>,
        /// How many distinct pairs the placement must choose.
        count: usize,
    },
    /// C146 工房の助手: another player renovated; the owner may move one
    /// of the pairs currently placed on the card into their own supply.
    /// `available_pairs` snapshots the stored pairs when the decision was
    /// created. Appended at the enum tail so pre-C146 saves keep loading.
    ClaimPlacedResourcePair {
        /// Source card ID (always `"C146"`).
        source_card: String,
        /// Pairs standing on the card when the decision was created.
        available_pairs: Vec<(Good, Good)>,
    },

    /// A097 Freshman: before a Bake Bread action, the owner may replace it
    /// with playing 1 occupation without paying its occupation cost.
    /// turn_ordinal/round/completed_harvests freeze the once-per-turn
    /// and once-per-harvest caps at offer time. Appended at the enum tail
    /// so pre-A097 saves keep loading.
    A097ReplaceBakeBreadWithFreeOccupation {
        source_card: String,
        trigger_space: crate::model::Space,
        turn_ordinal: u8,
        round: u8,
        completed_harvests: u8,
    },

    /// E026 日時計 (Sundial): at the end of the work phase in rounds 7 and 9,
    /// the owner may perform a full "Sow" action (up to `max_plantings`
    /// plantings and, when `allow_bake`, the optional Bake Bread) without
    /// placing a person. Opened by the work-phase-end boundary offer in
    /// `crate::e026_sundial` with `Continuation::AfterWorkPhaseRooms`.
    /// Appended at the enum tail so pre-E026 saves keep loading.
    WorkPhaseEndSowOffer {
        /// Source card ID (always `"E026"`).
        source_card: String,
        /// Printed planting cap for the granted sow (E026: 2).
        max_plantings: u32,
        /// Whether the granted sow includes the optional Bake Bread.
        allow_bake: bool,
    },
    /// A111 壁装飾人 (Wall Builder): after the owner builds at least one room,
    /// the owner may place `amount` of `good` on each of the next `rounds`
    /// round spaces and collect them when those rounds start. The printed
    /// wording is optional (`optional: true`), so the owner answers with
    /// accept or decline. Appended at the enum tail so pre-A111 saves keep
    /// loading.
    A111RoomBuildRoundFood {
        source_card: String,
        trigger_round: u8,
        good: Good,
        amount: u32,
        rounds: u8,
    },
    /// E005 夜の戦利品 (Night Loot): the owner chooses `count` distinct
    /// building resources from the types with stock >= 1 on accumulation
    /// spaces. Offered only when more than `count` types are available.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    NightLoot {
        source_card: String,
        available_goods: Vec<Good>,
        count: u32,
        trigger_space: Space,
    },
}

/// A single gain option.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GainOption {
    pub good: Good,
    pub amount: u32,
}

/// Context key carrying the typed queue of mandatory on-play choices that
/// were stamped behind an already-pending decision (PR #3688 P1).
///
/// The queue lives on the pending decision that is currently paused. When
/// that decision resolves, the PostWork resume either hands the whole queue
/// to a nested child decision (keeping the child's own continuation suffix)
/// or opens the head entry as its own `ChooseGain` decision whose chooser
/// is the recorded `owner` and whose continuation is the parent's PostWork
/// suffix. Remaining entries stay queued on the opened decision, so a
/// parent -> child -> on-play choice -> post-work chain completes every
/// step exactly once. Parsing is strict (fail-closed): a present but
/// malformed queue is an error, never a defaulted source/options list.
pub(crate) const QUEUED_ON_PLAY_CHOICES_KEY: &str = "queued_on_play_choices";

/// One queued mandatory on-play choice (see [`QUEUED_ON_PLAY_CHOICES_KEY`]).
///
/// `owner` is the seat that played the card and must answer the choice;
/// it is deliberately independent of the work action's player, because a
/// play can be accompanying another player's work chain. `card_index` /
/// `effect_index` are the firing receipt: at open time they must still
/// name the same card in the owner's played area and the same
/// `OnPlayChoiceAndBonusGain` effect carrying exactly `options`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedOnPlayChoice {
    pub owner: usize,
    pub source_card: String,
    pub options: Vec<GainOption>,
    pub card_index: usize,
    pub effect_index: usize,
}

/// Parse the queued on-play choices from a pending decision context.
/// Absent key means an empty queue; a present key must be a well-formed
/// list of entries with non-empty options, otherwise this fails closed.
pub(crate) fn queued_on_play_choices(
    context: &serde_json::Value,
) -> Result<Vec<QueuedOnPlayChoice>, String> {
    let Some(raw) = context.get(QUEUED_ON_PLAY_CHOICES_KEY) else {
        return Ok(Vec::new());
    };
    let entries: Vec<QueuedOnPlayChoice> = serde_json::from_value(raw.clone())
        .map_err(|err| format!("invalid {QUEUED_ON_PLAY_CHOICES_KEY} in pending context: {err}"))?;
    if entries.iter().any(|entry| entry.options.is_empty()) {
        return Err(format!(
            "invalid {QUEUED_ON_PLAY_CHOICES_KEY} in pending context: empty options"
        ));
    }
    Ok(entries)
}

/// Replace/remove the queued on-play choices in a decision context.
/// An empty queue removes the key so resolved decisions carry no stale tail.
pub(crate) fn set_queued_on_play_choices(
    context: &mut serde_json::Value,
    entries: Vec<QueuedOnPlayChoice>,
) -> Result<(), String> {
    if entries.is_empty() {
        if let Some(obj) = context.as_object_mut() {
            obj.remove(QUEUED_ON_PLAY_CHOICES_KEY);
        }
        return Ok(());
    }
    let Some(obj) = context.as_object_mut() else {
        return Err("pending context is not an object".into());
    };
    obj.insert(
        QUEUED_ON_PLAY_CHOICES_KEY.to_owned(),
        serde_json::to_value(entries).map_err(|err| err.to_string())?,
    );
    Ok(())
}

/// Append one queued on-play choice behind any entries already queued on
/// this decision, preserving firing order.
pub(crate) fn push_queued_on_play_choice(
    context: &mut serde_json::Value,
    entry: QueuedOnPlayChoice,
) -> Result<(), String> {
    let mut entries = queued_on_play_choices(context)?;
    entries.push(entry);
    set_queued_on_play_choices(context, entries)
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

/// One candidate of a [`PendingKind::PlayOneHandCard`] (Issue #2697): a hand
/// card the owner may play immediately, named by its stable hand card ID.
/// `extra_food_cost` is the occupation fee charged on top of the printed cost
/// (B097 pays 1 food per occupation); minor improvements carry 0.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HandPlayOption {
    Occupation {
        card_id: String,
        extra_food_cost: u32,
    },
    Minor {
        card_id: String,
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
    /// B108: explicit typed baking sources and grain counts for the granted bake.
    BakeBreadWithSources {
        baking: Vec<crate::baking_capability::BakingSourceAllocation>,
    },
    /// B016 解体ハンマー stable placement: one of the offered farm cells, or
    /// `None` to decline the optional (printed "may") construction.
    AfterRenovationBuildStable {
        cell: Option<usize>,
    },
    RenovationExchange {
        confirmed: bool,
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
    /// Resolution for [`PendingKind::C152PuppeteerInterrupt`] (C152
    /// 人形使い): `None` declines the printed optional; a `Detail::PlayOccupation`
    /// / `Detail::PlayOccupationChoice` accepts and plays the chosen
    /// occupation at fee 0 after the 1-food transfer.
    C152PuppeteerInterrupt {
        /// `None` declines; an occupation-play `Detail` accepts.
        detail: Option<crate::engine::Detail>,
    },
    /// Resolution for [`PendingKind::WorkPhaseEndOptionalAction`]: `true`
    /// means the player accepted the optional action; `false` declines.
    WorkPhaseEndOptionalAction {
        accepted: bool,
    },
    /// Resolution for [`PendingKind::PlaceResourcePairsOnCard`] (C146):
    /// the distinct pairs the owner chose to place, exactly `count` of
    /// them. Appended at the enum tail so pre-C146 saves keep loading.
    PlaceResourcePairsOnCard {
        pairs: Vec<(Good, Good)>,
    },
    /// Resolution for [`PendingKind::ClaimPlacedResourcePair`] (C146):
    /// `Some(pair)` moves that placed pair into the owner's supply;
    /// `None` declines the printed optional retrieval. Appended at the
    /// enum tail.
    ClaimPlacedResourcePair {
        pair: Option<(Good, Good)>,
    },
    /// Like BuildRooms, but return control for manual feeding on harvest rounds.
    WorkPhaseRoomsManual {
        sites: Vec<usize>,
        wood_sites: Vec<usize>,
    },
    /// Resolution for [`PendingKind::PlayOneHandCard`] (Issue #2697): the
    /// chosen position in the offered `options` list, or `None` to decline
    /// (legal only when the decision is declinable).
    PlayOneHandCard {
        /// `None` declines; `Some(i)` plays the offered hand card at `i`.
        option: Option<usize>,
    },

    /// Resolution for PendingKind::A097ReplaceBakeBreadWithFreeOccupation
    /// (A097): None declines the replacement and the Bake Bread action
    /// proceeds normally; Some(detail) plays the chosen occupation
    /// through the canonical occupation-play helper at fee 0 and cancels
    /// the Bake Bread action.
    A097ReplaceBakeBreadWithFreeOccupation {
        detail: Option<crate::engine::Detail>,
    },
    /// E087 chooses the target house and one printed reduction.
    E087Renovation {
        choice: crate::work_phase_end_triggers::E087RenovationChoice,
        target_house: Option<crate::model::House>,
        manual: bool,
    },
    /// Resolution for [`PendingKind::WorkPhaseEndSowOffer`] (E026 日時計):
    /// `None` declines the printed optional; `Some(detail)` executes the
    /// granted Sow action (`Detail::Sow`, `Detail::SowDetailed` or
    /// `Detail::BakeWithSources`). `manual` continues into interactive
    /// harvest feeding on harvest rounds.
    WorkPhaseEndSow {
        detail: Option<crate::engine::Detail>,
        #[serde(default)]
        manual: bool,
    },
    /// Resolution for [`PendingKind::A111RoomBuildRoundFood`]: `true` places
    /// the printed food markers on the next rounds, `false` declines.
    A111RoomBuildRoundFood {
        accept: bool,
    },
    /// Resolution for [`PendingKind::NightLoot`]: the `count` distinct
    /// building resources chosen by the owner. Appended at the enum tail so
    /// existing saves keep their variant bytes.
    NightLoot {
        goods: Vec<Good>,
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
    /// C090 畑番 (Field Watchman): optional free extra plow after Grain Seeds.
    FieldWatchman,
    /// C091 耕作の英雄 (Plow Hero): optional 1-food extra plow on the first
    /// Farmland / Cultivation use of the round.
    PlowHero,
    /// D017 ドリル鍬 (Drill Harrow): optional pay-3-food plow before an
    /// unconditional Sow action.
    DrillHarrow,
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
            ("C090", None, Space::GrainSeeds, false) => Self::FieldWatchman,
            ("C091", Some((Good::Food, 1)), Space::Farmland | Space::Cultivation, false) => {
                Self::PlowHero
            }
            ("D017", Some((Good::Food, 3)), Space::GrainUtilization, false) => Self::DrillHarrow,
            _ => return None,
        };
        Some((source, valid_sites))
    }
}

/// B130 汎農 (Full Peasant) once-per-turn ledger key in
/// `PublicState::card_uses` (cleared every round). One Agricola turn is one
/// worker placement, identified by its 1-indexed ordinal within the round,
/// so the key scopes the printed 「各手番1回まで」 cap to that placement and
/// also guards the sibling-space follow-up use from re-offering.
pub(crate) fn b150_turn_key(player: usize, round: u8, ordinal: u8) -> String {
    format!("B150:once_per_turn:{player}:{round}:{ordinal}")
}

pub(crate) fn full_peasant_turn_key(player: usize, round: u8, ordinal: u8) -> String {
    format!("B130:once_per_turn:{player}:{round}:{ordinal}")
}

/// A097 Freshman once-per-turn ledger key. One Agricola turn is one
/// worker placement, identified by its 1-indexed ordinal within the
/// round, so the key scopes the printed cap to that placement.
pub(crate) fn a097_turn_key(player: usize, round: u8, ordinal: u8) -> String {
    format!("A097:once_per_turn:{player}:{round}:{ordinal}")
}

/// A097 Freshman once-per-harvest ledger key, scoped by the number of
/// harvests completed when the replacement was offered.
#[cfg(test)]
pub(crate) fn a097_harvest_key(player: usize, completed_harvests: u8) -> String {
    format!("A097:once_per_harvest:{player}:{completed_harvests}")
}

impl PendingDecision {
    /// Exact native two-card market ordering, for either owner or CPU.
    pub(crate) fn is_c147_d164_cattle_order(&self) -> bool {
        matches!(&self.continuation, Continuation::PostWork { completion, .. }
                if completion.action.space == Space::CattleMarket)
            && matches!(&self.kind, PendingKind::ChooseTriggerOrder { triggers, .. }
                if triggers.len() == 2
                    && triggers.iter().any(|(card, _, _)| card == "C147")
                    && triggers.iter().any(|(card, _, _)| card == "D164"))
    }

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

    /// B131 装備品揃え: the optional minor-improvement play granted right
    /// after a wood accumulation space, kept interactive in the Web UI.
    pub(crate) fn is_b131_minor_grant(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::GrantedAction {
                source_card,
                action: crate::turn_flow_ops::GrantedActionKind::PlayMinorImprovement,
                ..
            } if source_card == "B131"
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

    /// D093 羊調査員 (Sheep Inspector): true for the engine's optional
    /// 「羊1と食料2で他の配置済み人物を家へ戻す」 offer (the D093 post-work hook
    /// in `src/engine/card_hooks.rs`). The payload carries the owner's other
    /// currently placed people as `candidates` plus the printed costs.
    pub(crate) fn is_d093_return_placed_person_home_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "D093"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("d093_return_placed_person_home")
        )
    }

    /// A092 養父母 (Adoptive Parents): true for the engine's optional
    /// 「食料1を払えば、このラウンドで増えた新しい家族1人もアクションを行える」
    /// offer (the A092 post-work hook in `src/engine/card_hooks.rs`).
    pub(crate) fn is_a092_adopt_newborn_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "A092"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("a092_adopt_newborn")
        )
    }

    /// B085 作手 (Farm Hand): true for the engine's optional centre-stable
    /// offer opened after a Build Stables action with four fields in a 2x2.
    pub(crate) fn is_b085_center_stable_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "B085"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("b085_center_stable")
        )
    }

    pub(crate) fn is_c015_market_placement(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "C015" && payload["type"] == "c015_market_placement")
            && matches!(&self.continuation, Continuation::BeforeWork { player, completion, .. }
                if *player == self.player && completion.action.space == crate::model::Space::PigMarket)
    }

    pub(crate) fn is_stock_protector_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B094" && payload["type"] == "b094_followup")
    }

    /// True for the cross-player optional offers of the canonical
    /// after-worker optional tail (E148, A142, C152, A150, E095, A159, A156,
    /// A154, A158, C167, D149 and A128).
    /// `commit_second_pause` uses this to keep the DECIDER as the card
    /// owner instead of rewriting the decision to the acting player.
    pub(crate) fn is_optional_tail_offer(&self) -> bool {
        match &self.kind {
            PendingKind::PlaceTriggeredReservedStable { .. }
            | PendingKind::C152PuppeteerInterrupt { .. } => true,
            PendingKind::ChooseGain { source_card, .. } if source_card == "A142" => true,
            PendingKind::BakeBread { source_card, .. } if source_card == "E095" => true,
            PendingKind::Custom {
                source_card,
                payload,
            } => {
                let ty = payload.get("type").and_then(|v| v.as_str());
                matches!(
                    (source_card.as_str(), ty),
                    ("A154", Some("a154_paymaster"))
                        | ("A156", Some("a156_buyer"))
                        | ("A159", Some("a159_joiner_of_the_sea"))
                        | ("A150", Some("a150_stagehand"))
                        | ("A158", Some("a158_culinary_artist"))
                        | ("C167", Some("c167_cattle_buyer"))
                        | ("D149", Some("d149_casual_worker"))
                        | ("A128", Some("a128_riparian_builder"))
                )
            }
            _ => false,
        }
    }

    /// A154 主計官: `Some((source_card, offer))` when this decision is the
    /// owner's accept/decline offer for another player's food accumulation
    /// space use (Fishing / Traveling Players).
    pub(crate) fn a154_paymaster_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "A154" && payload["type"] == "a154_paymaster" {
            return Some((source_card, payload));
        }
        None
    }

    /// A128 岸辺の建築士 (Riparian Builder): `Some((source_card, offer))` when
    /// this decision is the owner's room-cell choice (or decline) after
    /// another player's Reed Bank use. Keeping this as a custom payload
    /// preserves the existing pending-decision serde shape and save
    /// compatibility.
    pub(crate) fn a128_riparian_builder_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "A128" && payload["type"] == "a128_riparian_builder" {
            return Some((source_card, payload));
        }
        None
    }

    /// A159 海の指物師: `Some((source_card, offer))` when this decision is the owner's
    /// accept/decline offer for another player's Fishing / Reed Bank use.
    pub(crate) fn a159_joiner_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "A159" && payload["type"] == "a159_joiner_of_the_sea" {
            return Some((source_card, payload));
        }
        None
    }

    /// A156 買い付け人 (Buyer): `Some((source_card, offer))` when this
    /// decision is the owner's buy offer for another player's Reed Bank /
    /// Quarry / Sheep Market / Pig Market use.
    pub(crate) fn a156_buyer_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "A156" && payload["type"] == "a156_buyer" {
            return Some((source_card, payload));
        }
        None
    }

    /// C153 原型製作者: the owner's optional exchange after another seat's
    /// completed renovation. The payload freezes the actor and the actual
    /// from/to house materials so resolution can reject a stale or forged
    /// receipt instead of turning this into an automatic reaction.
    pub(crate) fn c153_pattern_maker_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "C153" && payload["type"] == "c153_pattern_maker_exchange" {
            return Some((source_card, payload));
        }
        None
    }

    /// D161 キャベツ買い: the owner's optional vegetable purchase after any
    /// completed renovation. The payload freezes the actor, from/to houses,
    /// the executed improvement receipt/size, and the food price.
    pub(crate) fn d161_cabbage_buyer_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "D161"
            && payload.get("type").and_then(serde_json::Value::as_str) == Some("d161_cabbage_buyer")
        {
            return Some((source_card, payload));
        }
        None
    }

    /// C146's post-renovation retrieval is a separate owner choice from the
    /// on-play pair placement (`PlaceResourcePairsOnCard`).  Match the claim
    /// kind and source explicitly so that mandatory placement is not included.
    pub(crate) fn is_c146_claim_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::ClaimPlacedResourcePair { source_card, .. }
            if source_card == "C146")
    }

    /// The two independent renovation reactions whose decider is the card
    /// owner rather than the player who placed the worker.  Keep this check
    /// owner-aware: a headless default for a CPU must never consume seat 0's
    /// interactive Web choice.
    pub(crate) fn is_human_renovation_owner_choice(&self) -> bool {
        self.player == 0
            && (self.is_c146_claim_offer()
                || self.c153_pattern_maker_offer().is_some()
                || self.d161_cabbage_buyer_offer().is_some())
    }

    /// Deterministic policy for a CPU-owned C146/C153/D161 renovation offer.
    /// The default is a real logged decline; it is deliberately unavailable
    /// for the human owner's pending decision.
    pub(crate) fn cpu_renovation_owner_choice_default(&self) -> Option<PendingResolution> {
        if self.player == 0 {
            return None;
        }
        if self.is_c146_claim_offer()
            || self.c153_pattern_maker_offer().is_some()
            || self.d161_cabbage_buyer_offer().is_some()
        {
            self.headless_default_resolution()
        } else {
            None
        }
    }

    /// A132 居酒屋の店主 (Publican): `Some((source_card, offer))` when this
    /// decision is the owner's accept/decline offer for another player's
    /// unconditional Sow.
    pub(crate) fn a132_publican_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "A132" && payload["type"] == "a132_publican" {
            return Some((source_card, payload));
        }
        None
    }

    /// C167 家畜買い取り人: the owner's optional animal purchase after another
    /// player's Fencing action. Keeping this as a custom payload preserves the
    /// existing pending-decision serde shape and save compatibility.
    pub(crate) fn c167_cattle_buyer_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "C167" && payload["type"] == "c167_cattle_buyer" {
            return Some((source_card, payload));
        }
        None
    }

    /// D149 臨時労働者 (Casual Worker): the owner's exclusive 「1 food or 1
    /// free stable」 choice after another player used a Quarry. The payload
    /// freezes only the trigger (actor + space); the legal stable cells are
    /// recomputed from the live farm when the owner answers, so a stale view
    /// can never build on an illegal cell.
    pub(crate) fn d149_casual_worker_offer(&self) -> Option<(&String, &serde_json::Value)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "D149" && payload["type"] == "d149_casual_worker" {
            return Some((source_card, payload));
        }
        None
    }

    /// A150 舞台の裏方: `Some(payload)` when this decision is the owner's
    /// choice offer (fencing / build_stables / build_rooms / decline) opened
    /// by another player's use of Traveling Players.
    pub(crate) fn a150_stagehand_offer(&self) -> Option<&serde_json::Value> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card == "A150" && payload["type"] == "a150_stagehand" {
            return Some(payload);
        }
        None
    }

    /// True for the sub-action decision (BuildStable / BuildRooms / granted
    /// Build Fences) spawned by an accepted A150 choice. The marker lets the
    /// post-work resume suspend the acting player's chain until the owner's
    /// sub-action is answered, exactly like the other named child groups.
    pub(crate) fn is_a150_stagehand_child(&self) -> bool {
        self.context.get("a150_stagehand_child") == Some(&serde_json::Value::Bool(true))
            && matches!(&self.continuation, Continuation::PostWork { player, completion, .. }
                if *player != self.player && completion.action.space == crate::model::Space::TravelingPlayers)
            && matches!(&self.kind,
                PendingKind::BuildStable { source_card, .. }
                | PendingKind::BuildRooms { source_card, .. }
                | PendingKind::GrantedAction { source_card, .. }
                    if source_card == "A150")
    }

    pub(crate) fn is_full_peasant_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B130" && payload["type"] == "full_peasant_followup")
    }

    /// A097 Freshman replacement offer (see
    /// PendingKind::A097ReplaceBakeBreadWithFreeOccupation).
    pub(crate) fn is_a097_replacement_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::A097ReplaceBakeBreadWithFreeOccupation { .. }
        )
    }

    /// C022 籠椅子 (Basket Chair): the optional on-play move of the first
    /// person placed this work phase onto the played card.
    pub(crate) fn is_c022_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "C022" && payload["type"] == "c022_move_first_person")
    }

    /// C003 馬車旅行 (Carriage Trip): the optional on-play immediate extra
    /// placement offered while playing during the work phase.
    pub(crate) fn is_c003_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "C003" && payload["type"] == "c003_extra_placement")
    }

    /// E053 ボアスピア (Boar Spear): true for the engine's optional
    /// 「新たに得た猪を1頭につき食料4に変換」 offer (the E053 post-work hook
    /// in `src/engine/card_hooks.rs`). The payload carries the number of
    /// newly gained boars the owner may convert (`max_boars`).
    pub(crate) fn is_e053_boar_spear_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "E053" && payload["type"] == "boar_spear_convert")
    }

    /// E103 Wolf: true for the engine's optional top-good take offer
    /// (the E103 post-work hook in engine/card_hooks.rs). The payload
    /// carries the matched top good's name.
    pub(crate) fn is_e103_wolf_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "E103" && payload["type"] == "wolf_take_top")
    }

    pub(crate) fn is_junior_artist_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B152" && payload["type"] == "junior_artist_followup")
    }

    /// B150 大規模農家 (Large-Scale Farmer): the optional combined turn after
    /// using Farm Expansion / Major Improvement, moving the same person to the
    /// other space for 1 food.
    pub(crate) fn is_b150_move_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B150" && payload["type"] == "b150_move_to_other")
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
    /// D159 葦売り (Reed Seller): one step of the printed buyout queue stamped
    /// by the anytime declaration (offer -> volunteer(s) -> choose).
    pub(crate) fn is_d159_reed_seller_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "D159")
            && self.context.get("type").and_then(serde_json::Value::as_str)
                == Some("d159_reed_seller")
    }

    pub(crate) fn is_e167_dairy_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "E167")
            && self.context.get("type").and_then(serde_json::Value::as_str)
                == Some("e167_dairy_crier")
    }

    /// B087 日雇い農夫 (Cottager): the owner's build-1-room-or-renovate choice
    /// after using Day Laborer.
    pub(crate) fn is_b087_build_or_renovate_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "B087"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("b087_build_or_renovate")
        )
    }

    /// Whether this is the nested owner choice of B087's Day Laborer
    /// renovation. The B087 parent marker is deliberately required: this is
    /// not a general FreeRenovation nesting rule and must not alter D151 or
    /// other cards' continuation behavior.
    pub(crate) fn is_b087_nested_renovation_work_choice(&self) -> bool {
        if self.context.get("b087_parent_continuation").is_none()
            || !matches!(
                &self.kind,
                PendingKind::ChooseTriggerOrder {
                    site: EventKind::ClayConstruction,
                    ..
                } | PendingKind::RenovationExchange { .. }
                    | PendingKind::AfterRenovationBuildStable { .. }
            )
        {
            return false;
        }
        matches!(
            &self.continuation,
            crate::pending::Continuation::FreeRenovation {
                parent: Some(parent),
                ..
            } if matches!(
                parent.as_ref(),
                crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == Space::DayLaborer
            )
        )
    }

    /// C138 家畜餌やり (Animal Feeder): the owner's one-of-four choice after
    /// using Day Laborer (sheep, grain, buy boar, buy cattle).
    pub(crate) fn is_c138_day_laborer_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "C138"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("day_laborer_choice")
        )
    }

    /// E082 不当利得 (Profiteering): the owner's optional post-Day-Laborer
    /// exchange of one building resource for a distinct one.
    pub(crate) fn is_e082_exchange_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "E082"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("e082_exchange")
        )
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
        if let PendingKind::HarvestDecisionWindow(payload) = &self.kind {
            if matches!(payload.offer.card_id.as_str(), "C113" | "E027") {
                return Some(PendingResolution::HarvestDecisionWindow {
                    choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice::Accept,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                });
            }
        }
        if let PendingKind::Custom { source_card, .. } = &self.kind {
            if matches!(source_card.as_str(), "A084" | "C084")
                && crate::returning_home::is_returning_home_choice_offer(self)
            {
                return Some(PendingResolution::Custom {
                    payload: serde_json::json!({"action":"choose_option","index":0}),
                });
            }
        }
        // A158 台所の芸術家: the printed 〜できる exchange is declined on the
        // one-shot headless path (the A159/A156 precedent) so simulations
        // never spend a good without a decision. Interactive callers still
        // receive the owner's choice, and the decline is logged as a real
        // pending_resolution event so replay stays exact.
        if matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "A158"
                    && payload.get("type").and_then(|v| v.as_str())
                        == Some("a158_culinary_artist")
        ) {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"choice": null}),
            });
        }
        // B146 イリュージョニスト: the optional discard is confirmed with the
        // first hand card on the one-shot headless path, matching the
        // historical deterministic `decide_hand_discard` behavior.
        if matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "B146"
                    && payload.get("type").and_then(|v| v.as_str())
                        == Some("after_worker_optional")
                    && payload.get("action").and_then(|v| v.as_str())
                        == Some("discard_for_building_resource")
        ) {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true}),
            });
        }
        if self.is_e082_exchange_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"give": null}),
            });
        }
        if self.is_c015_market_placement() {
            let PendingKind::Custom { payload, .. } = &self.kind else {
                unreachable!()
            };
            let amount = payload["amount"].as_u64()?.try_into().ok()?;
            let plan = crate::engine::AnimalPlan::discard_all(crate::model::Animal::Boar, amount);
            return Some(PendingResolution::Custom {
                payload: serde_json::to_value(plan).ok()?,
            });
        }
        if let Some(payload) = crate::paper_knife::default_answer(self) {
            return Some(PendingResolution::Custom { payload });
        }
        // E022 ゲストルーム (Guest Room): the on-play "place any amount of food
        // on this card" offer is a real strategic choice, but it must not
        // strand a simulation. The one-shot headless path answers "place 0" —
        // the option list always contains `(food, 0)` — following the E115 /
        // B016 "never spend without a decision" precedent, so a card whose
        // owner keeps the food stays exactly as before and only the
        // interactive (or policy-driven) caller stores any. The full offer is
        // untouched for `apply_with_decisions` and the web UI.
        if let PendingKind::ChooseGain {
            source_card,
            options,
        } = &self.kind
        {
            if source_card == "E022" {
                return options
                    .iter()
                    .find(|option| option.amount == 0)
                    .or_else(|| options.first())
                    .cloned()
                    .map(|chosen| PendingResolution::ChooseGain { chosen });
            }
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
            || crate::returning_home::is_archway_offer(self)
            || crate::returning_home::is_straw_hat_offer(self)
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
            // B053 彫刻学科: the owner's optional round-end exchange keeps the
            // deterministic headless choice (the best printed conversion, the
            // last affordable option) while interactive Web callers choose.
            if matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "B053")
            {
                let index = self.context["effect"]["op"]["options"]
                    .as_array()
                    .map(|options| options.len().saturating_sub(1))
                    .unwrap_or(0);
                return Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "action": "choose_option", "index": index }),
                });
            }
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
        // E163 女パトロン (Patroness): the building-resource choice after a
        // later occupation play is mandatory, so the one-shot headless path
        // takes the first offered option (wood, the printed order) — the same
        // E144 precedent. Interactive callers still receive the choice.
        if let PendingKind::ChooseGain {
            source_card,
            options,
        } = &self.kind
        {
            if source_card == "E163" {
                return options
                    .first()
                    .cloned()
                    .map(|chosen| PendingResolution::ChooseGain { chosen });
            }
        }
        // E105 開拓者 (Pioneer): mandatory building-resource choice (wood /
        // clay / reed / stone) both on play and before using the most recently
        // revealed action space. The one-shot headless path and CPU seats take
        // the first offered option (wood, or the first viable resource when
        // paying for the space); interactive callers receive the full choice.
        if let PendingKind::ChooseGain {
            source_card,
            options,
        } = &self.kind
        {
            if source_card == "E105" {
                return options
                    .first()
                    .cloned()
                    .map(|chosen| PendingResolution::ChooseGain { chosen });
            }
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
        // D093 羊調査員: the printed payment (1 sheep + 2 food for one extra
        // placement) is optional, so the one-shot headless path DECLINES it
        // (the A029 「never spend without a decision」 precedent). The decline
        // travels as a real `pending_resolution` event, so replay stays exact;
        // interactive callers still receive the accept/decline choice.
        // A092 養父母: the printed 1-food adoption is optional, so the
        // one-shot headless path DECLINES it (the D093 precedent). The decline
        // travels as a real `pending_resolution` event, so replay stays exact;
        // interactive callers still receive the accept/decline choice.
        if self.is_a092_adopt_newborn_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        if self.is_d093_return_placed_person_home_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "space": null }),
            });
        }
        // B130 汎農: the printed 「〜できる」 move is DECLINED on the one-shot
        // headless path (the B094 precedent), so simulations never spend the
        // food or vacate the first space without a decision. Interactive
        // callers still receive the offer and may confirm with a detail for
        // the sibling space.
        if self.is_full_peasant_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }
        // C022 籠椅子: the printed 「移動することができる」 is DECLINED on
        // the one-shot headless path (the B130 precedent), so simulations
        // never vacate the first person's space without a decision.
        if self.is_c022_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }
        // C003 馬車旅行: the printed 「配置することができる」 is DECLINED on
        // the one-shot headless path (the C022 precedent), so simulations
        // never take the extra placement without a decision.
        if self.is_c003_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }
        // E053 ボアスピア: the printed 「〜してもよい」 conversion is DECLINED
        // (count 0) on the one-shot headless path (the B130 precedent), so
        // simulations never convert boars to food without a decision.
        // Interactive callers still receive the offer and may pick a count.
        if self.is_e053_boar_spear_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"count":0}),
            });
        }

        // E103 Wolf: the printed optional top-good take is DECLINED on the
        // one-shot headless path (the E053 precedent), so simulations never
        // move the pile item or gain the boar without a decision.
        // Interactive callers still receive the offer and may accept.
        if self.is_e103_wolf_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"accept":false}),
            });
        }
        // B152 駆け出し画家: same one-shot decline default as B130 — the
        // printed 「〜できる」 move must never spend the food without a
        // decision, and the Lessons target would need an explicit
        // occupation selection anyway.
        if self.is_junior_artist_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }

        // B150 大規模農家: the printed 「できる」 combined turn is DECLINED on
        // the one-shot headless path (the B130/B152 precedent) so simulations
        // never spend the food without a decision.
        if self.is_b150_move_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }

        if self.b166_purchase().is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"option":null}),
            });
        }

        if let Some(offer) = crate::round_boundary::opening_offer(self) {
            if let crate::round_boundary::RoundBoundaryOfferKind::FenceMaster { options } =
                offer.kind
            {
                let (wood, _) = options.first()?;
                return Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "choice": "build_fences", "wood": wood }),
                });
            }
            // B070 offers each printed affordable crop purchase, B081 lists
            // the qualifying accumulation spaces, and B089 offers one lawful
            // stone-house stable build. The one-shot headless path keeps the
            // legacy deterministic behavior by accepting each offer.
            match offer.card_id.as_str() {
                "B070" => {
                    return Some(PendingResolution::Custom {
                        payload: serde_json::json!({ "choice": "accept_exchange" }),
                    })
                }
                "B089" => {
                    if let crate::round_boundary::RoundBoundaryOfferKind::StoneHouseStable {
                        cells,
                        ..
                    } = &offer.kind
                    {
                        if let Some(cell) = cells.first() {
                            return Some(PendingResolution::Custom {
                                payload: serde_json::json!({
                                    "choice": "build_stone_house_stable",
                                    "cell": cell,
                                }),
                            });
                        }
                    }
                }
                "B081" => {
                    if let crate::round_boundary::RoundBoundaryOfferKind::AccumulationTake {
                        options,
                    } = &offer.kind
                    {
                        if let Some(first) = options.first() {
                            return Some(PendingResolution::Custom {
                                payload: serde_json::json!({
                                    "choice": "accept_accumulation_take",
                                    "space": first.space,
                                }),
                            });
                        }
                    }
                }
                "B114" | "E126" => {
                    return Some(PendingResolution::Custom {
                        payload: serde_json::json!({
                            "choice": "accept_resource_choice",
                            "option_index": 0
                        }),
                    });
                }
                _ => {}
            }
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "choice": "decline" }),
            });
        }
        if self.is_b109_occupation_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        if matches!(&self.kind, PendingKind::Custom { .. })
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

    pub(crate) fn c071_sow_options(&self) -> Option<&[crate::engine::Plant]> {
        use crate::harvest_window_and_adjacency::{HarvestFollowUpAction, HarvestSubStage};
        if !matches!(&self.continuation, Continuation::HarvestWindow(window)
            if window.paused_stage == HarvestSubStage::BreedingPhase)
        {
            return None;
        }
        match &self.kind {
            PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id == "C071"
                    && payload.offer.player == self.player
                    && payload.offer.stage == HarvestSubStage::BreedingPhase
                    && payload.offer.optional
                    && payload.offer.follow_up == Some(HarvestFollowUpAction::Sow) =>
            {
                Some(&payload.valid_sow_plantings)
            }
            _ => None,
        }
    }

    /// Decode the exact C071 owner answer against its frozen quote.
    pub(crate) fn c071_sow_selection(
        &self,
        payload: &serde_json::Value,
    ) -> Result<Option<Vec<crate::engine::Plant>>, String> {
        let options = self.c071_sow_options().ok_or("C071 sow offer required")?;
        if !payload
            .as_object()
            .is_some_and(|object| object.len() == 1 && object.contains_key("plantings"))
        {
            return Err("C071 requires an explicit planting list or decline".into());
        }
        let plantings: Option<Vec<crate::engine::Plant>> =
            serde_json::from_value(payload["plantings"].clone()).map_err(|e| e.to_string())?;
        if plantings
            .as_ref()
            .is_some_and(|selected| selected.iter().any(|planting| !options.contains(planting)))
        {
            return Err("chosen sow planting was not offered by the harvest decision".into());
        }
        Ok(plantings)
    }

    /// D115 Fodder Planter (飼い葉の栽培人) breeding-phase sow offer: returns
    /// `(1, valid_sow_plantings)`. Each queued offer represents exactly one
    /// legally obtained, non-discarded newborn; the next newborn is a later
    /// continuation offer.
    pub(crate) fn d115_sow_offer(&self) -> Option<(usize, &[crate::engine::Plant])> {
        use crate::harvest_window_and_adjacency::{HarvestFollowUpAction, HarvestSubStage};
        let Continuation::HarvestWindow(window) = &self.continuation else {
            return None;
        };
        if window.paused_stage != HarvestSubStage::BreedingPhase {
            return None;
        }
        let kept = window
            .breeding
            .get(self.player)
            .map(crate::cards::per_card_generated::d115::kept_newborns)
            .unwrap_or(0);
        if kept == 0 {
            return None;
        }
        let PendingKind::HarvestDecisionWindow(payload) = &self.kind else {
            return None;
        };
        let offer = &payload.offer;
        if offer.card_id != "D115"
            || offer.player != self.player
            || offer.stage != HarvestSubStage::BreedingPhase
            || !offer.optional
            || offer.follow_up != Some(HarvestFollowUpAction::Sow)
        {
            return None;
        }
        let newborn_index =
            crate::cards::per_card_generated::d115::offer_newborn_index(&offer.offer_id)?;
        if newborn_index >= kept {
            return None;
        }
        Some((1, &payload.valid_sow_plantings))
    }

    pub(crate) fn d115_sow_options(&self) -> Option<&[crate::engine::Plant]> {
        self.d115_sow_offer().map(|(_, options)| options)
    }

    /// Decode the exact D115 owner answer against its frozen quote and
    /// one-field-per-obtained-newborn cap.
    pub(crate) fn d115_sow_selection(
        &self,
        payload: &serde_json::Value,
    ) -> Result<Option<Vec<crate::engine::Plant>>, String> {
        let (max_fields, options) = self.d115_sow_offer().ok_or("D115 sow offer required")?;
        if !payload
            .as_object()
            .is_some_and(|object| object.len() == 1 && object.contains_key("plantings"))
        {
            return Err("D115 requires an explicit planting list or decline".into());
        }
        let plantings: Option<Vec<crate::engine::Plant>> =
            serde_json::from_value(payload["plantings"].clone()).map_err(|e| e.to_string())?;
        if let Some(selected) = &plantings {
            if selected.len() > max_fields {
                return Err(
                    "D115 allows sowing at most 1 field per accommodated newborn animal".into(),
                );
            }
            let mut seen_cells = std::collections::BTreeSet::new();
            for planting in selected {
                if !seen_cells.insert(planting.cell) {
                    return Err("D115 cannot sow the same field twice".into());
                }
                if !options.contains(planting) {
                    return Err(
                        "chosen sow planting was not offered by the harvest decision".into(),
                    );
                }
            }
        }
        Ok(plantings)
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

    pub(crate) fn is_e027_after_harvest_deposit(&self) -> bool {
        use crate::harvest_window_and_adjacency::HarvestSubStage;
        matches!(self.kind,
            PendingKind::HarvestDecisionWindow(ref payload)
                if payload.offer.card_id == "E027"
                    && payload.offer.stage == HarvestSubStage::PostHarvestPurchase)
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

    pub(crate) fn is_d096_improvement_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::MajorOrMinorImprovementAction { source_card, .. }
                if source_card == "D096"
        )
    }

    pub(crate) fn is_b060_fishing_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B060"
                && payload.get("type").and_then(serde_json::Value::as_str) == Some("after_worker_optional")
                && payload.get("action").and_then(serde_json::Value::as_str) == Some("pay_to_schedule_food")
                && payload.get("space").and_then(serde_json::Value::as_str) == Some("fishing"))
    }

    pub(crate) fn is_work_phase_rooms(&self) -> bool {
        matches!(self.continuation, Continuation::AfterWorkPhaseRooms)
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

    /// Issue #2697: the generic nested hand-card play offer. Any source card
    /// may open it; the decision belongs to the offer's owner and carries the
    /// frozen hand-card options.
    #[expect(
        dead_code,
        reason = "#2697 vocabulary: consumed when B097/A152 dormant handlers wire their offers"
    )]
    pub(crate) fn is_play_one_hand_card_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::PlayOneHandCard { .. })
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
            // A086 調教師: the one-shot headless path takes the printed first
            // option (wood), matching the legacy deterministic default while
            // interactive callers receive the full choice.
            Self::ChooseGain {
                source_card,
                options,
            } if source_card == "A086" => options
                .first()
                .cloned()
                .map(|chosen| PendingResolution::ChooseGain { chosen }),
            // C073 海藻肥料: from round 11 the deterministic default remains
            // the printed alternative (1 vegetable) while Web callers choose.
            Self::ChooseGain {
                source_card,
                options,
            } if source_card == "C073" => options
                .last()
                .cloned()
                .map(|chosen| PendingResolution::ChooseGain { chosen }),
            // D119 森の労役者: the printed either/or offer defaults to the
            // flat 2-wood gain on the one-shot headless path, which is always
            // legal and never spends resources.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "E087" && payload["type"] == "e087_d130_order" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"first":"D130","manual":false}),
                })
            }
            Self::Custom { payload, .. } if payload["type"] == "before_worker_gain_or_exchange" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({
                        "type": "before_worker_gain_or_exchange",
                        "choice": "gain",
                    }),
                })
            }
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B082" && payload["type"] == "asset_value_purchase" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"purchase":null}),
                })
            }
            // A159 海の指物師: the printed 「渡せば…得る」 is a "may", so the
            // one-shot headless path DECLINES it (the B016/C152 precedent) and
            // simulations never hand away wood without a decision. Interactive
            // callers still receive the owner's accept/decline choice, and the
            // decline travels as a real `pending_resolution` event so replay
            // stays exact.
            // A156 買い付け人: the printed optional food gift is DECLINED on
            // the one-shot headless path so simulations never spend food without
            // a decision. Interactive callers still receive the offer.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A156" && payload["type"] == "a156_buyer" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // A154 主計官: the printed 「渡せば」 is optional, so the one-shot
            // headless path DECLINES it (never spending the owner's grain
            // without their decision). Interactive callers still receive the
            // owner's accept/decline offer, and the decline travels as a real
            // `pending_resolution` event so replay stays exact.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A154" && payload["type"] == "a154_paymaster" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // A027 窯置き場: the printed optional oven build takes the first
            // offered payable oven on the one-shot headless path (the
            // pre-interactive deterministic policy); interactive callers
            // choose the oven or decline.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A027" && payload["type"] == "a027_oven_build" => {
                let first = payload["options"]
                    .as_array()
                    .and_then(|options| options.first())
                    .and_then(|option| option["improvement_id"].as_str())
                    .map(|id| serde_json::json!(id));
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "improvement": first }),
                })
            }
            // B003 密造酒: the one-shot headless path keeps the previous
            // deterministic policy: pay when affordable, otherwise pass the
            // drawn occupation to the left neighbour.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B003" && payload["type"] == "b003_moonshine" => {
                let choice = payload["default"].as_str().unwrap_or("pass").to_owned();
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"type":"b003_moonshine", "choice":choice}),
                })
            }
            // B009 むち: the one-shot headless path keeps the previous policy:
            // exchange when the payment good is in stock, otherwise gain.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B009" && payload["type"] == "b009_choice" => {
                let choice = payload["default"].as_str().unwrap_or("gain").to_owned();
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"type":"b009_choice", "choice":choice}),
                })
            }
            // C060 陶工の小窯: the printed 「〜してもよい」 before-bake build
            // is optional, so the one-shot headless path DECLINES it and the
            // bake proceeds with whatever the player already owns. Interactive
            // callers still receive the oven offer and may build one.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C060" && payload["type"] == "c060_before_bake_build" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"build": null}),
                })
            }
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A159" && payload["type"] == "a159_joiner_of_the_sea" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // A132 居酒屋の店主: the printed 「してもよい」 is optional, so the
            // one-shot default declines and the sow proceeds unchanged.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A132" && payload["type"] == "a132_publican" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // A128 岸辺の建築士: the printed room build is optional, so the
            // one-shot headless path DECLINES it (`{"cell": null}`) and
            // simulations never spend building resources or place a room
            // without the owner's decision. Interactive callers still
            // receive the owner's cell choice / decline offer, and the
            // decline travels as a real `pending_resolution` event so
            // replay stays exact.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A128" && payload["type"] == "a128_riparian_builder" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"cell": null}),
                })
            }
            // C167 家畜買い取り人: the printed purchase is optional. Headless
            // and CPU policy decline it rather than spending food without a
            // player choice; interactive Web callers still receive the offer.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C167" && payload["type"] == "c167_cattle_buyer" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // A150 舞台の裏方: the printed grant is optional, so the one-shot
            // headless path DECLINES it (the A156/A159 precedent) and
            // simulations never spend wood/building materials without the
            // owner's decision. Interactive callers still receive the owner's
            // branch choice, and the decline travels as a real
            // `pending_resolution` event so replay stays exact.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A150" && payload["type"] == "a150_stagehand" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"choice": "decline"}),
                })
            }
            // D149 臨時労働者: the printed 「食料1を得るか、木材を支払わずに
            // 厩1を建設できる」 is optional and the choice belongs to the card
            // owner, so headless/CPU policy declines it rather than taking
            // food without a decision; interactive Web callers still receive
            // the offer.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "D149" && payload["type"] == "d149_casual_worker" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // D016 木製ホエイ桶: the printed 「〜できる」 is optional, so the
            // one-shot headless path declines and carries on to the market.
            Self::BuildStable { source_card, .. } if source_card == "D016" => {
                Some(PendingResolution::BuildStable { site_index: None })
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
            // A097: the printed replacement is DECLINED on the one-shot
            // headless path (B028 precedent), so simulations bake normally
            // and never stall on the optional choice. Interactive callers
            // (apply_with_decisions) still receive the decision.
            Self::A097ReplaceBakeBreadWithFreeOccupation { .. } => {
                Some(PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail: None })
            }
            // E097 受益者 (Beneficiary): both follow-up halves are optional
            // (printed "may"), so the one-shot headless path DECLINES them
            // (the B028/E115/B016 precedent). The decline payload names both
            // halves as null so the resolver commits no play; interactive
            // callers still receive the owner's choice, and the decline
            // travels as a real `pending_resolution` event so replay stays
            // exact.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "E097" && payload["type"] == "e097_beneficiary_play" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({
                        "type": "e097_beneficiary_play",
                        "occupation": null,
                        "minor": null,
                    }),
                })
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
            Self::RenovationExchange { .. } => {
                Some(PendingResolution::RenovationExchange { confirmed: false })
            }
            // C146 工房の助手: the mandatory placement takes the first
            // `count` candidate pairs in canonical order on the one-shot
            // headless path (the A115/A023 first-candidate precedent), so
            // simulations never stall on the owner choice; interactive
            // callers still receive the decision. The choice travels as a
            // real `pending_resolution` event, so replay stays exact.
            Self::PlaceResourcePairsOnCard {
                candidate_pairs,
                count,
                ..
            } => Some(PendingResolution::PlaceResourcePairsOnCard {
                pairs: candidate_pairs.iter().take(*count).copied().collect(),
            }),
            // C146 工房の助手: the optional retrieval is DECLINED on the
            // one-shot headless path, so simulations never move placed pairs
            // without a decision. The Web layer keeps the human offer live.
            Self::ClaimPlacedResourcePair { .. } => {
                Some(PendingResolution::ClaimPlacedResourcePair { pair: None })
            }
            // D161 キャベツ買い: the printed purchase is optional, so the
            // one-shot/headless policy DECLINES it and never spends food
            // without a decision. Interactive callers still receive the offer.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "D161"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("d161_cabbage_buyer") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"accept": false}),
                })
            }
            // C153 原型製作者: the one-shot/headless policy declines the
            // optional exchange. Interactive callers use
            // `apply_with_decisions`; the Web layer keeps seat 0's offer live.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C153"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("c153_pattern_maker_exchange") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed": false}),
                })
            }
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
            // E106 急ぎの売り手 (Emergency Seller): the printed optional sale
            // is DECLINED on the one-shot headless path (an empty sale sells
            // nothing), so simulations never trade building resources without
            // a decision. Interactive callers still receive the owner's
            // choice, and the decline travels as a real `pending_resolution`
            // event so replay stays exact.
            // B167 厩舎長: the printed 「食料2を払えば」 bundle is an optional
            // payment, so the one-shot headless path DECLINES it — never
            // spend food without a decision. Interactive callers still get
            // the offer.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B167" && payload["type"] == "b167_stable_master" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({
                        "type": "b167_stable_master",
                        "confirmed": false,
                    }),
                })
            }
            Self::Custom {
                source_card,
                payload,
            } if source_card == "E106" && payload["type"] == "e106_emergency_seller" => {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({
                        "type": "e106_emergency_seller",
                        "sell": {},
                    }),
                })
            }
            // The free on-play room used to be built automatically. Preserve
            // deterministic headless play while interactive play may decline
            // or choose any legal site.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "E127"
                && payload["type"] == "after_worker_optional"
                && payload["action"] == "optional_free_room" =>
            {
                let site = payload["room_sites"].as_array()?.first()?.as_u64()?;
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed": true, "room_site": site}),
                })
            }
            // replay.rs compares PostWorkStamp::Default resolutions exactly.
            // Both purchase protocols must retain the historical confirmed=false decline.
            // Decline by protocol. C126 requires an explicit policy or player choice.
            Self::Custom {
                source_card,
                payload,
            } if source_card != "C126"
                && matches!(
                    payload.get("type").and_then(serde_json::Value::as_str),
                    Some(
                        "after_worker_optional"
                            | "buy_building_resource"
                            | "optional_buy_animal"
                            | "optional_family_growth_penalty"
                            | "optional_family_growth_after_room"
                            | "after_worker_optional_animal_exchange"
                            | "e166_roastmaster"
                    )
                ) =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed": false}),
                })
            }
            // C138 家畜餌やり (Animal Feeder): the printed 「〜できる」 choice
            // includes free gains, so the one-shot headless path takes the
            // first available option in printed order (sheep, grain, boar,
            // cattle) instead of declining; interactive callers still get the
            // owner's choice.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C138"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("day_laborer_choice") =>
            {
                let choice = ["sheep", "grain", "buy_boar", "buy_cattle"]
                    .into_iter()
                    .find(|choice| {
                        let flag = match *choice {
                            "buy_boar" => "can_boar",
                            "buy_cattle" => "can_cattle",
                            "sheep" => "can_sheep",
                            _ => "can_grain",
                        };
                        payload
                            .get(flag)
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false)
                    })
                    .unwrap_or("none");
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "choice": choice }),
                })
            }
            // B087 日雇い農夫 (Cottager): both options pay the normal cost, so
            // the one-shot headless path takes the first available option in
            // printed order (build 1 room, then renovate); interactive callers
            // still get the owner's choice.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B087"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("b087_build_or_renovate") =>
            {
                let can_build = payload
                    .get("can_build_room")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let can_renovate = payload
                    .get("can_renovate")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                // Use the same exact site/payment tuple that the interactive
                // offer presents. In particular, a wood-only build must not be
                // defaulted to ordinary payment merely because it has a site.
                let first_build = if can_build {
                    payload
                        .get("build_options")
                        .and_then(serde_json::Value::as_array)
                        .and_then(|options| options.first())
                        .and_then(|option| {
                            let site = option.get("site")?.as_u64()?;
                            let payment = option.get("payment")?.as_str()?;
                            Some((site, payment))
                        })
                } else {
                    None
                };
                let first_renovation_payment = if can_renovate {
                    payload
                        .get("renovate_payments")
                        .and_then(serde_json::Value::as_array)
                        .and_then(|payments| payments.first())
                        .and_then(serde_json::Value::as_str)
                } else {
                    None
                };
                let (choice, site, payment) = if let Some((site, payment)) = first_build {
                    ("build_room", Some(site), payment)
                } else if let Some(payment) = first_renovation_payment {
                    ("renovate", None, payment)
                } else {
                    ("none", None, "ordinary")
                };
                let mut body = serde_json::json!({ "choice": choice, "payment": payment });
                if let Some(site) = site {
                    body["site"] = serde_json::json!(site);
                }
                Some(PendingResolution::Custom { payload: body })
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
            // A076 わら粘土 (Cob): the work-phase-start exchange is optional,
            // so the one-shot headless path confirms the printed exchange and
            // keeps the legacy deterministic default. Interactive callers
            // receive the accept/decline decision.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "A076"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("a076_work_phase_start_exchange") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": true }),
                })
            }
            // C103 青果商 (Green Grocer): the one-shot headless path keeps the
            // legacy first-affordable policy; interactive callers choose.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C103"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("c103_round_start_exchange") =>
            {
                let first = payload
                    .get("options")
                    .and_then(serde_json::Value::as_array)
                    .and_then(|options| options.first())
                    .and_then(|option| option.get("index"))
                    .and_then(serde_json::Value::as_u64);
                Some(PendingResolution::Custom {
                    payload: match first {
                        Some(index) => serde_json::json!({
                            "choice": "accept",
                            "option_index": index,
                        }),
                        None => serde_json::json!({ "choice": "decline" }),
                    },
                })
            }
            // B085 作手 (Farm Hand): the printed centre stable is optional;
            // the one-shot headless path keeps building it whenever the
            // conditions hold while interactive callers choose.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B085"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("b085_center_stable") =>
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
            // C022 籠椅子: the printed optional move is DECLINED on the
            // one-shot headless path (the B130 precedent).
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C022"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("c022_move_first_person") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
            }
            // C003 馬車旅行: the printed optional extra placement is DECLINED
            // on the one-shot headless path (the C022 precedent).
            Self::Custom {
                source_card,
                payload,
            } if source_card == "C003"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("c003_extra_placement") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
            }
            // B130 汎農: the printed 「〜できる」 same-person move is DECLINED
            // on the one-shot headless path (the B094/B017 precedent), so
            // simulations never spend the food without a decision.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B130"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("full_peasant_followup") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
            }
            // B152 駆け出し画家: same one-shot decline default as B130 —
            // the printed 「〜できる」 move never spends the food without a
            // decision (and the Lessons target needs an explicit
            // occupation selection).
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B152"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("junior_artist_followup") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
            }
            // B150 大規模農家: same one-shot decline default as B130/B152.
            Self::Custom {
                source_card,
                payload,
            } if source_card == "B150"
                && payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("b150_move_to_other") =>
            {
                Some(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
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
            // B001 裕福な生活: the printed renovation is optional and the
            // one-shot headless path declined it before the interactive offer
            // existed; keep declining it.
            Self::Renovate { source_card, .. } | Self::RenovationPayment { source_card, .. }
                if source_card == "B001" =>
            {
                Some(PendingResolution::Renovate { confirmed: false })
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
            // Mandatory grants (declinable: false) take the first legal
            // option, Some(0). Optional grants (declinable: true) default
            // to declining, None. Empty offers never pause.
            Self::MajorOrMinorImprovementAction { declinable, .. } => {
                Some(PendingResolution::MajorOrMinorImprovementAction {
                    option: if *declinable { None } else { Some(0) },
                })
            }
            // A115: the mandatory one-field sow has no decline channel and
            // the handler only ever offers payable plantings, so the ONE-SHOT
            // headless path takes the first candidate in offer order (the
            // A095/A023 precedent). An empty list never reaches this method
            // (the handler resolves it without pausing).
            Self::SowOneField { .. } => Some(PendingResolution::SowOneField { option: 0 }),
            // A111: headless/simulator path keeps the historical acceptance of
            // the optional placement (spec marks it optional, owner choice).
            Self::A111RoomBuildRoundFood { .. } => {
                Some(PendingResolution::A111RoomBuildRoundFood { accept: true })
            }
            // E005: the one-shot headless/simulator path keeps a
            // deterministic default (the historical priority order), while
            // interactive play pauses for the owner's explicit choice.
            Self::NightLoot {
                available_goods,
                count,
                ..
            } => {
                let count = *count as usize;
                let goods: Vec<Good> = available_goods.iter().take(count).copied().collect();
                (goods.len() == count).then_some(PendingResolution::NightLoot { goods })
            }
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
            // E130 やり手: the printed 「〜できる」 additional improvement is
            // DECLINED on the one-shot headless path (E115/B016/E015
            // precedent), so simulations never spend on an improvement without
            // a decision. The decline travels as a real `pending_resolution`
            // event, so replay and the re-run hash stay exact. A mandatory
            // future sibling (`declinable: false`) takes the first legal
            // offer instead.
            Self::DiscountedImprovementAction {
                options,
                declinable,
                ..
            } => Some(PendingResolution::MajorOrMinorImprovementAction {
                option: if *declinable || options.is_empty() {
                    None
                } else {
                    Some(0)
                },
            }),
            Self::WorkPhaseEndOptionalAction { .. } => {
                Some(PendingResolution::WorkPhaseEndOptionalAction { accepted: false })
            }
            // Issue #2697: the printed nested play is DECLINED on the
            // one-shot headless path (the B028/E115/B016 precedent), so
            // simulations never spend resources or play a hand card without
            // a decision. The decline travels as a real `pending_resolution`
            // event, so replay stays exact. A mandatory sibling
            // (`declinable: false`) takes the first legal offer instead.
            Self::PlayOneHandCard {
                options,
                declinable,
                ..
            } => Some(PendingResolution::PlayOneHandCard {
                option: if *declinable || options.is_empty() {
                    None
                } else {
                    Some(0)
                },
            }),
            // E026 日時計: the printed 「できる」 optional is DECLINED on the
            // one-shot headless path (E087/E115/B016 precedent), so
            // simulations never plant or bake without a decision.
            Self::WorkPhaseEndSowOffer { .. } => Some(PendingResolution::WorkPhaseEndSow {
                detail: None,
                manual: false,
            }),
            // New pending kinds must explicitly decide whether a headless default is safe.
            Self::ChooseGain { .. }
            | Self::ChoosePayment { .. }
            | Self::DelayedWellRelief { .. }
            | Self::ChooseAnimalPlacement { .. }
            | Self::HarvestFeedingPlans
            | Self::HarvestBreedingPlans
            | Self::HarvestDecisionWindow(_)
            | Self::SiteManagerPurchase { .. }
            | Self::GrantedAction { .. }
            | Self::Custom { .. } => None,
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
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if self.c153_pattern_maker_offer().is_some() =>
            {
                if payload.as_object().is_some_and(|fields| {
                    fields.len() == 1 && fields["confirmed"].as_bool().is_some()
                }) {
                    Ok(())
                } else {
                    Err("C153 answer must be {\"confirmed\": bool}".into())
                }
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if self.d161_cabbage_buyer_offer().is_some() =>
            {
                if payload.as_object().is_some_and(|fields| {
                    let accept = fields.get("accept").and_then(serde_json::Value::as_bool);
                    fields.len() == 1 && accept.is_some()
                }) {
                    Ok(())
                } else {
                    Err("D161 answer must be {\"accept\": bool}".into())
                }
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { .. }) => Ok(()),
            (
                PendingKind::ChooseAnimalPlacement { animal, .. },
                PendingResolution::ChooseAnimalPlacement { plan },
            ) if plan.animal == *animal => Ok(()),
            (
                PendingKind::ChooseAnimalPlacement { .. },
                PendingResolution::ChooseAnimalPlacement { .. },
            ) => Err("animal placement species differs from offer".into()),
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
                    source_card,
                    valid_sites,
                    amount,
                    ..
                },
                PendingResolution::PlowFields { site_indices },
            ) => {
                // An empty choice declines the optional effect (spec A018 is
                // `optional: true`). Otherwise the required number is exact,
                // except C019/D020's printed "up to 2" which accepts 1..=amount.
                if site_indices.is_empty() {
                    return Ok(());
                }
                if source_card == "C019" || source_card == "D020" {
                    if site_indices.len() > *amount as usize {
                        return Err("cannot choose more fields than offered".into());
                    }
                } else if site_indices.len() != *amount as usize {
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
                PendingKind::DiscountedImprovementAction {
                    options,
                    declinable,
                    ..
                },
                PendingResolution::MajorOrMinorImprovementAction { option },
            ) => {
                // E130 やり手: the chosen candidate must be one this decision
                // offered. Each offered entry already names its improvement by
                // stable ID / hand card ID and carries the material-discounted
                // cost, so a stale position can never buy a different
                // improvement at a different price. Declining is legal because
                // the printed action is 「〜できる」 (`declinable`).
                match option {
                    None if *declinable => Ok(()),
                    None => Err("this improvement action must be taken, not declined".into()),
                    Some(i) if *i < options.len() => Ok(()),
                    Some(_) => Err("invalid discounted improvement index".into()),
                }
            }
            (
                PendingKind::A111RoomBuildRoundFood { .. },
                PendingResolution::A111RoomBuildRoundFood { .. },
            ) => Ok(()),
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
            (PendingKind::BakeBread { .. }, PendingResolution::BakeBreadWithSources { baking }) => {
                if baking.is_empty() {
                    Err("choose grain to bake or decline".into())
                } else {
                    Ok(())
                }
            }
            (
                PendingKind::GrantedAction {
                    source_card,
                    action,
                    optional,
                    ..
                },
                PendingResolution::GrantedAction { detail },
            ) => {
                if detail.is_none() && !*optional {
                    Err("mandatory granted action cannot be declined".into())
                } else if source_card == "C016"
                    && *action == crate::turn_flow_ops::GrantedActionKind::BuildFences
                    && detail.as_ref().is_some_and(|detail| {
                        !crate::cards::per_card_generated::c016::is_fencing_detail(detail)
                    })
                {
                    Err("C016 resolution must be a Build Fences detail".into())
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
                PendingKind::RenovationExchange { .. },
                PendingResolution::RenovationExchange { .. },
            ) => Ok(()),
            (
                PendingKind::PlaceResourcePairsOnCard {
                    candidate_pairs,
                    count,
                    ..
                },
                PendingResolution::PlaceResourcePairsOnCard { pairs },
            ) => {
                // C146: exactly `count` pairs, every one an offered
                // candidate, all distinct (the resolver additionally
                // re-checks against the pairs already stored).
                if pairs.len() != *count {
                    return Err(format!(
                        "C146 placement must choose exactly {count} pairs, got {}",
                        pairs.len()
                    ));
                }
                let mut seen: Vec<(Good, Good)> = Vec::with_capacity(pairs.len());
                for pair in pairs {
                    let canonical = candidate_pairs
                        .iter()
                        .copied()
                        .find(|&(a, b)| {
                            (a == pair.0 && b == pair.1) || (a == pair.1 && b == pair.0)
                        })
                        .ok_or("C146 pair was not offered for placement")?;
                    if seen.contains(&canonical) {
                        return Err("C146 placed pairs must all be different".into());
                    }
                    seen.push(canonical);
                }
                Ok(())
            }
            (
                PendingKind::ClaimPlacedResourcePair {
                    available_pairs, ..
                },
                PendingResolution::ClaimPlacedResourcePair { pair },
            ) => match pair {
                None => Ok(()),
                Some(pair) if available_pairs.contains(pair) => Ok(()),
                Some(_) => Err("C146 claimed pair is not placed on the card".into()),
            },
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
                | PendingResolution::WorkPhaseRoomsManual { sites, .. }
                | PendingResolution::BuildRoomsWithWood { sites, .. },
            ) => {
                if matches!(resolution, PendingResolution::WorkPhaseRoomsManual { .. })
                    && !self.is_work_phase_rooms()
                {
                    return Err("expected work-phase room offer".into());
                }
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
            (PendingKind::HarvestDecisionWindow(_), PendingResolution::Custom { payload })
                if self.c071_sow_options().is_some() =>
            {
                self.c071_sow_selection(payload).map(|_| ())
            }
            (PendingKind::HarvestDecisionWindow(_), PendingResolution::Custom { payload })
                if self.d115_sow_options().is_some() =>
            {
                self.d115_sow_selection(payload).map(|_| ())
            }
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
                let valid_sow_plantings = &payload.valid_sow_plantings;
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
                    Some(HarvestFollowUpAction::Sow) => {
                        // C071 / D115: every chosen site must be an offered planting cell.
                        if payload.offer.card_id == "D115" {
                            let (max_fields, _) = self
                                .d115_sow_offer()
                                .ok_or("D115 sow offer requires accommodated newborns")?;
                            if sites.len() > max_fields {
                                return Err(
                                    "D115 allows sowing at most 1 field per accommodated newborn animal"
                                        .into(),
                                );
                            }
                            let mut seen = std::collections::BTreeSet::new();
                            for site in sites {
                                if !seen.insert(*site) {
                                    return Err("D115 cannot sow the same field twice".into());
                                }
                            }
                        }
                        for site in sites {
                            if !valid_sow_plantings.iter().any(|p| &p.cell == site) {
                                return Err(
                                    "chosen sow site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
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
            // Issue #2697: the chosen hand card must be one this decision
            // offered. Each offered entry names its hand card by stable ID,
            // so a stale position can never play a different card; declining
            // is legal only when the decision is declinable.
            (
                PendingKind::PlayOneHandCard {
                    options,
                    declinable,
                    ..
                },
                PendingResolution::PlayOneHandCard { option },
            ) => match option {
                None if *declinable => Ok(()),
                None => Err("this hand-card play must be taken, not declined".into()),
                Some(i) if *i < options.len() => Ok(()),
                Some(_) => Err("invalid hand-card play index".into()),
            },
            (
                PendingKind::WorkPhaseEndOptionalAction { source_card, .. },
                PendingResolution::E087Renovation { .. },
            ) if source_card == "E087" => Ok(()),
            (
                PendingKind::WorkPhaseEndSowOffer {
                    max_plantings,
                    allow_bake,
                    ..
                },
                PendingResolution::WorkPhaseEndSow { detail, .. },
            ) => match detail {
                None => Ok(()),
                Some(crate::engine::Detail::Sow { plantings, bake }) => {
                    if plantings.len() > *max_plantings as usize {
                        Err("E026 sow plants more fields than the printed cap".into())
                    } else if *bake > 0 && !*allow_bake {
                        Err("E026 sow does not allow baking".into())
                    } else if plantings.is_empty() && *bake == 0 {
                        Err("E026 sow and bake are both empty".into())
                    } else {
                        Ok(())
                    }
                }
                Some(crate::engine::Detail::SowDetailed { plantings, baking }) => {
                    if plantings.len() > *max_plantings as usize {
                        Err("E026 sow plants more fields than the printed cap".into())
                    } else if !baking.is_empty() && !*allow_bake {
                        Err("E026 sow does not allow baking".into())
                    } else if plantings.is_empty() && baking.is_empty() {
                        Err("E026 sow and bake are both empty".into())
                    } else {
                        Ok(())
                    }
                }
                Some(crate::engine::Detail::BakeWithSources { baking }) => {
                    if !*allow_bake {
                        Err("E026 sow does not allow baking".into())
                    } else if baking.is_empty() {
                        Err("E026 bake names no oven".into())
                    } else {
                        Ok(())
                    }
                }
                Some(_) => Err("E026 resolution must be a sow detail".into()),
            },
            // A097: declining keeps the Bake Bread action; an accepted
            // answer must be an occupation play (hand membership and the
            // caps are re-checked by the resolver at resolution time).
            (
                PendingKind::NightLoot {
                    available_goods,
                    count,
                    ..
                },
                PendingResolution::NightLoot { goods },
            ) => {
                let count = *count as usize;
                if goods.len() != count {
                    return Err("E005 requires exactly two distinct building resources".into());
                }
                let mut seen = std::collections::BTreeSet::new();
                for good in goods {
                    if !available_goods.contains(good) || !seen.insert(*good) {
                        return Err("E005 selection is not offered".into());
                    }
                }
                Ok(())
            }
            (
                PendingKind::A097ReplaceBakeBreadWithFreeOccupation { .. },
                PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail },
            ) => match detail {
                None => Ok(()),
                Some(crate::engine::Detail::PlayOccupation { .. })
                | Some(crate::engine::Detail::PlayOccupationChoice { .. }) => Ok(()),
                Some(_) => Err("A097 resolution must be an occupation-play detail".into()),
            },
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
mod tests;

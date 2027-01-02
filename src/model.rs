//! Public model types and private game state. No card text is bundled.
use crate::card_stack::{CardStackMode, CardStackRegistry};
use crate::cards::{CardDefinition, CardSet, CardState, IndexedCardSet};
use crate::engine::is_bake_bread_detail;
use crate::harvest::HarvestDetailPolicy;
pub use crate::other_player_reactions::ReactionExecutionGuard;
use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use crate::turn_flow_windows::TurnFlowState;
use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Buffered streaming adapter that feeds `serde_json::to_writer` output into
/// a `Sha256` hasher without materializing a full serialized state `Vec<u8>`
/// or calling `Sha256::update` on single-byte JSON punctuation tokens.
struct Sha256Writer {
    hasher: Sha256,
    buf: [u8; 8192],
    pos: usize,
}

impl Sha256Writer {
    fn new() -> Self {
        Self {
            hasher: Sha256::new(),
            buf: [0u8; 8192],
            pos: 0,
        }
    }

    fn write_raw(&mut self, bytes: &[u8]) {
        if bytes.len() <= self.buf.len() - self.pos {
            self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
            self.pos += bytes.len();
            return;
        }
        if self.pos > 0 {
            self.hasher.update(&self.buf[..self.pos]);
            self.pos = 0;
        }
        if bytes.len() >= self.buf.len() {
            self.hasher.update(bytes);
        } else {
            self.buf[..bytes.len()].copy_from_slice(bytes);
            self.pos = bytes.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        if self.pos > 0 {
            self.hasher.update(&self.buf[..self.pos]);
        }
        format!("{:x}", self.hasher.finalize())
    }
}

impl std::io::Write for Sha256Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.write_raw(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.pos > 0 {
            self.hasher.update(&self.buf[..self.pos]);
            self.pos = 0;
        }
        Ok(())
    }
}

std::thread_local! {
    static CACHED_CARD_SET_JSON: std::cell::RefCell<
        Option<(std::sync::Weak<IndexedCardSet>, Vec<u8>)>,
    > = const { std::cell::RefCell::new(None) };
}

fn with_cached_card_set_json<F: FnOnce(&[u8])>(card_set: &Arc<IndexedCardSet>, f: F) {
    CACHED_CARD_SET_JSON.with(|slot| {
        let mut guard = slot.borrow_mut();
        if let Some((weak, bytes)) = guard.as_ref() {
            if weak.strong_count() > 0 && std::ptr::eq(weak.as_ptr(), Arc::as_ptr(card_set)) {
                f(bytes);
                return;
            }
        }
        let bytes = serde_json::to_vec(&**card_set).expect("card_set serialization");
        f(&bytes);
        *guard = Some((Arc::downgrade(card_set), bytes));
    });
}

std::thread_local! {
    static TRACKING_PUBLIC_HOME_LEDGER: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
}

struct PublicHomeLedgerTracker(Option<bool>);

impl PublicHomeLedgerTracker {
    fn start() -> Self {
        let prev = TRACKING_PUBLIC_HOME_LEDGER.with(|slot| slot.replace(Some(false)));
        Self(prev)
    }

    fn seen() -> bool {
        TRACKING_PUBLIC_HOME_LEDGER.with(|slot| slot.get() == Some(true))
    }
}

impl Drop for PublicHomeLedgerTracker {
    fn drop(&mut self) {
        TRACKING_PUBLIC_HOME_LEDGER.with(|slot| slot.set(self.0));
    }
}

fn deserialize_returning_home<'de, D>(
    deserializer: D,
) -> Result<crate::returning_home::ReturningHomeRoundLedger, D::Error>
where
    D: Deserializer<'de>,
{
    TRACKING_PUBLIC_HOME_LEDGER.with(|slot| {
        if slot.get().is_some() {
            slot.set(Some(true));
        }
    });
    crate::returning_home::ReturningHomeRoundLedger::deserialize(deserializer)
}

/// Thin wrapper over a JSON deserializer that avoids materializing an
/// intermediate `serde_json::Value` DOM for `Game::load_json`, and runs the same
/// checks over an already-parsed DOM for `Game::load_value`.
/// It intercepts only legacy top-level `well_food_schedule` / `card_uses` keys
/// and tracks whether `public.returning_home` was explicitly present in JSON,
/// forwarding all other fields directly to `Game::deserialize`.
struct LoadJsonDeserializer<'a, D> {
    inner: D,
    legacy_well_schedule: &'a mut Option<serde_json::Value>,
    legacy_card_uses: &'a mut Option<serde_json::Value>,
    public_has_returning_home: &'a mut bool,
}

impl<'de, D> Deserializer<'de> for LoadJsonDeserializer<'_, D>
where
    D: Deserializer<'de, Error = serde_json::Error>,
{
    type Error = serde_json::Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        self.inner.deserialize_any(visitor)
    }

    fn deserialize_struct<V>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        self.inner.deserialize_map(LoadJsonTopVisitor {
            visitor,
            legacy_well_schedule: self.legacy_well_schedule,
            legacy_card_uses: self.legacy_card_uses,
            public_has_returning_home: self.public_has_returning_home,
        })
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map enum identifier ignored_any
    }
}

struct LoadJsonTopVisitor<'a, V> {
    visitor: V,
    legacy_well_schedule: &'a mut Option<serde_json::Value>,
    legacy_card_uses: &'a mut Option<serde_json::Value>,
    public_has_returning_home: &'a mut bool,
}

impl<'de, V> serde::de::Visitor<'de> for LoadJsonTopVisitor<'_, V>
where
    V: serde::de::Visitor<'de>,
{
    type Value = V::Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.visitor.expecting(formatter)
    }

    fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        self.visitor.visit_map(LoadJsonTopMapAccess {
            map,
            legacy_well_schedule: self.legacy_well_schedule,
            legacy_card_uses: self.legacy_card_uses,
            public_has_returning_home: self.public_has_returning_home,
            next_value_is_public: false,
        })
    }

    fn visit_seq<A>(self, seq: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::SeqAccess<'de>,
    {
        self.visitor.visit_seq(seq)
    }
}

struct LoadJsonTopMapAccess<'a, A> {
    map: A,
    legacy_well_schedule: &'a mut Option<serde_json::Value>,
    legacy_card_uses: &'a mut Option<serde_json::Value>,
    public_has_returning_home: &'a mut bool,
    next_value_is_public: bool,
}

impl<'de, A> serde::de::MapAccess<'de> for LoadJsonTopMapAccess<'_, A>
where
    A: serde::de::MapAccess<'de>,
{
    type Error = A::Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error>
    where
        K: serde::de::DeserializeSeed<'de>,
    {
        loop {
            let Some(key) = self.map.next_key::<std::borrow::Cow<'de, str>>()? else {
                return Ok(None);
            };
            match key.as_ref() {
                "well_food_schedule" => {
                    *self.legacy_well_schedule = Some(self.map.next_value()?);
                }
                "card_uses" => {
                    *self.legacy_card_uses = Some(self.map.next_value()?);
                }
                _ => {
                    self.next_value_is_public = key.as_ref() == "public";
                    return match key {
                        std::borrow::Cow::Borrowed(s) => seed
                            .deserialize(
                                serde::de::value::BorrowedStrDeserializer::<Self::Error>::new(s),
                            )
                            .map(Some),
                        std::borrow::Cow::Owned(s) => seed
                            .deserialize(serde::de::value::StringDeserializer::<Self::Error>::new(
                                s,
                            ))
                            .map(Some),
                    };
                }
            }
        }
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::DeserializeSeed<'de>,
    {
        if self.next_value_is_public {
            self.next_value_is_public = false;
            let _tracker = PublicHomeLedgerTracker::start();
            let value = self.map.next_value_seed(seed)?;
            *self.public_has_returning_home = PublicHomeLedgerTracker::seen();
            Ok(value)
        } else {
            self.map.next_value_seed(seed)
        }
    }
}

mod board_types;
mod pending_resume;
mod player_methods;
mod validation_state;

use board_types::fence_reserves_match;
pub use board_types::*;
pub use validation_state::*;

/// Helper to serialize `Arc<T>` as `T` and deserialize back to `Arc<T>`.
/// This allows sharing card definitions in memory while keeping save format identical.
fn serialize_arc<T, S>(arc: &Arc<T>, serializer: S) -> Result<S::Ok, S::Error>
where
    T: Serialize,
    S: Serializer,
{
    T::serialize(arc, serializer)
}

fn deserialize_arc<'de, T, D>(deserializer: D) -> Result<Arc<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    T::deserialize(deserializer).map(Arc::new)
}

pub const FARM_CELLS: usize = 15;
pub const HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];
pub const RULES_VERSION: &str = "agricola-revised-2016-beginner";
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LOG_VERSION: u32 = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub seed: u64,
    #[serde(default)]
    pub additional_action_space_enabled: bool,
    #[serde(default = "default_player_count")]
    pub players: usize,
}
fn default_player_count() -> usize {
    2
}
/// serde skip predicate for the D081 renovation reed discount: zero is the
/// default and must not appear in JSON so pre-D081 saves, observations,
/// `state_hash` material and content digests stay byte-identical.
fn u32_is_zero(value: &u32) -> bool {
    *value == 0
}
fn bool_is_false(value: &bool) -> bool {
    !*value
}
fn used_by_player_is_empty(sets: &[BTreeSet<Space>]) -> bool {
    sets.iter().all(BTreeSet::is_empty)
}
/// The action spaces `player` has already placed on in the current round
/// (`PublicState::used_by_player`, cleared by `Game::start_round`).
///
/// Unlike the occupancy ledger, this set does not retain worker multiplicity.
pub(crate) fn owned_used_spaces(
    used_by_player: &[BTreeSet<Space>],
    player: usize,
) -> &BTreeSet<Space> {
    static EMPTY: BTreeSet<Space> = BTreeSet::new();
    used_by_player.get(player).unwrap_or(&EMPTY)
}

pub(crate) fn owned_card_play_spaces<'a>(
    used_by_player: &'a [BTreeSet<Space>],
    occupancy: &crate::worker_placement_ops::SpaceOccupancyLedger,
    player: usize,
    card_id: &str,
    in_flight: Option<Space>,
) -> crate::card_events::CardPlaySpaces<'a> {
    let used = owned_used_spaces(used_by_player, player);
    if card_id != "B004" {
        return used.into();
    }
    let is_accumulation = crate::bonus_scoring_ops::is_accumulation_space;
    let committed = if occupancy.is_empty() {
        // Compatibility for older states that only recorded used spaces.
        used.iter().filter(|&&space| is_accumulation(space)).count()
    } else {
        occupancy.count_player_workers_on(player, is_accumulation)
    };
    let in_flight = usize::from(in_flight.is_some_and(is_accumulation));
    crate::card_events::CardPlaySpaces::with_accumulation_people(
        used,
        (committed + in_flight) as u32,
    )
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 0,
            additional_action_space_enabled: false,
            players: 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Good {
    Wood,
    Clay,
    Reed,
    Stone,
    Food,
    Grain,
    Vegetable,
}

/// Decode a `Good` from the `{:?}` (Debug) name card payloads carry, such
/// as the A118 exchange context written by the dispatcher. Unknown names
/// are a hard error so a mismatch can never silently drop a payment
/// (PR #385 review P3).
pub(super) fn good_from_debug_name(name: &str) -> Result<Good, String> {
    match name {
        "Wood" => Ok(Good::Wood),
        "Clay" => Ok(Good::Clay),
        "Reed" => Ok(Good::Reed),
        "Stone" => Ok(Good::Stone),
        "Food" => Ok(Good::Food),
        "Grain" => Ok(Good::Grain),
        "Vegetable" => Ok(Good::Vegetable),
        other => Err(format!("unknown good '{other}' in card payload")),
    }
}
/// Scope where a cost substitution rule (`other.kind: substitute_cost`) applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostSubstitutionScope {
    /// Building fences (e.g. A016 Rammed Clay: clay for wood).
    FenceBuilding,
    /// Playing a major or minor improvement (e.g. D117 Wood Expert: up to 2 food for wood).
    ImprovementCost,
    /// Paying an occupation fee (e.g. A028 Forest School: wood for food).
    OccupationCost,
}

/// Passive rule allowing `material_from` in a cost to be paid with `material_to`
/// (1-for-1 per unit, optionally capped at `max_per_action` units per action).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CostSubstitutionRule {
    pub scope: CostSubstitutionScope,
    pub material_from: Good,
    pub material_to: Good,
    /// Maximum units of `material_from` that may be substituted in a single action.
    /// `None` means unlimited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_per_action: Option<u32>,
}

/// One explicit substitution entry chosen by a player for a single action:
/// replace `amount` units of `material_from` in the base cost, paying the
/// active rule's price in `material_to`. Ordinary rules charge one-for-one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CostSubstitutionEntry {
    pub material_from: Good,
    pub material_to: Good,
    pub amount: u32,
}

/// Explicit player-chosen cost substitution plan for a single action.
///
/// An empty plan means "pay the base cost with no substitutions". Non-empty plans
/// specify exact `(material_from, material_to, amount)` substitutions to apply
/// (even when base materials are sufficient, or when mixing multiple rules).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CostSubstitutionPlan {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub substitutions: Vec<CostSubstitutionEntry>,
}

impl CostSubstitutionPlan {
    pub fn new(substitutions: Vec<CostSubstitutionEntry>) -> Self {
        Self { substitutions }
    }

    pub fn is_empty(&self) -> bool {
        self.substitutions.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animal {
    Sheep,
    Boar,
    Cattle,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum House {
    Wood,
    Clay,
    Stone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Crop {
    Grain,
    Vegetable,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Supply {
    pub wood: u32,
    pub clay: u32,
    pub reed: u32,
    pub stone: u32,
    pub food: u32,
    pub grain: u32,
    pub vegetable: u32,
    /// Never saved or hashed: [`Game::load_json`] rebuilds it by replay.
    #[serde(skip)]
    pub work_phase_building_gains: WorkPhaseBuildingGains,
}

/// Building resources gained so far in the current work phase (A053).
///
/// Gross: [`Supply::set`] adds every increase and paying takes none back, so
/// resources spent within the same action still count. Off by default, so cost
/// bundles and card piles count nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorkPhaseBuildingGains {
    counting: bool,
    total: u32,
}

/// Equal supplies hold the same goods, however those goods were gained.
impl PartialEq for Supply {
    fn eq(&self, other: &Self) -> bool {
        crate::returning_home::ALL_GOODS
            .iter()
            .all(|&good| self.get(good) == other.get(good))
    }
}
impl Eq for Supply {}

impl Supply {
    pub fn get(&self, k: Good) -> u32 {
        match k {
            Good::Wood => self.wood,
            Good::Clay => self.clay,
            Good::Reed => self.reed,
            Good::Stone => self.stone,
            Good::Food => self.food,
            Good::Grain => self.grain,
            Good::Vegetable => self.vegetable,
        }
    }
    pub fn set(&mut self, k: Good, n: u32) {
        let increase = n.saturating_sub(self.get(k));
        let gains = &mut self.work_phase_building_gains;
        if gains.counting && crate::returning_home::BUILDING_RESOURCES.contains(&k) {
            gains.total = gains.total.saturating_add(increase);
        }
        match k {
            Good::Wood => self.wood = n,
            Good::Clay => self.clay = n,
            Good::Reed => self.reed = n,
            Good::Stone => self.stone = n,
            Good::Food => self.food = n,
            Good::Grain => self.grain = n,
            Good::Vegetable => self.vegetable = n,
        }
    }
    pub fn gain(&mut self, k: Good, n: u32) {
        self.set(
            k,
            self.get(k)
                .checked_add(n)
                .expect("resource counter overflow"),
        )
    }
    pub fn pay(&mut self, k: Good, n: u32) -> Result<(), String> {
        if self.get(k) < n {
            return Err(format!("insufficient {:?}", k));
        }
        self.set(k, self.get(k) - n);
        Ok(())
    }
    pub fn building_total(&self) -> u32 {
        self.wood + self.clay + self.reed + self.stone
    }
    /// [`Self::set`] for goods gained just after the work phase, while its
    /// count is still open (B117).
    pub(crate) fn set_uncounted(&mut self, k: Good, n: u32) {
        let gains = self.work_phase_building_gains;
        self.set(k, n);
        self.work_phase_building_gains = gains;
    }
    /// Building resources gained in this round's work phase, spent or not.
    pub fn work_phase_building_resources_gained(&self) -> u32 {
        self.work_phase_building_gains.total
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Empty,
    Room,
    Field { crop: Option<Crop>, remaining: u8 },
    Pasture { id: u8 },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub tile: Tile,
    pub stable: bool,
    pub stable_animal: Option<Animal>,
    /// Clay tokens placed by A040 (Potter's Yard) on unused farm spaces.
    /// When the space is used, the clay is collected into the player's supply.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub clay_tokens: u32,
    /// Wood tokens placed by C132 (Timber Shingle Maker) on rooms during stone
    /// renovation. Each wood on a room gives 1 bonus point at scoring.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub wood_on_room: u32,
    /// Stones placed on this field (e.g. by C006 石取り作業 / Stone Clearing),
    /// harvested at the next field phase. Meaningful only for `Tile::Field`.
    #[serde(default)]
    pub field_stones: u32,
    /// Animals beyond the first kept in an unfenced stable. The base rule
    /// holds exactly one animal per unfenced stable; E012 家畜の寝床 and
    /// C089 厩の親方 raise that limit. The extra animals share the species of
    /// `stable_animal`. Zero for saves written before multi-animal stables.
    #[serde(default)]
    pub stable_extra: u32,
}
impl Default for Cell {
    fn default() -> Self {
        Self {
            tile: Tile::Empty,
            stable: false,
            stable_animal: None,
            clay_tokens: 0,
            wood_on_room: 0,
            field_stones: 0,
            stable_extra: 0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pasture {
    pub id: u8,
    pub cells: Vec<usize>,
    pub animal: Option<Animal>,
    pub quantity: u32,
}

impl Pasture {
    pub(crate) fn has_same_cells(&self, cells: &[usize]) -> bool {
        self.cells.len() == cells.len() && self.cells.iter().all(|cell| cells.contains(cell))
    }
}

/// C013 木製スライドハンマー (Wood Slide Hammer): on the owner's first
/// renovation from a wooden house with at least `min_wooden_rooms` rooms,
/// renovate directly to a stone house paying `discount` less stone.
/// The condition (`house == Wood && rooms >= min_wooden_rooms`) is evaluated
/// at renovation time and no longer holds after the renovation, so the rule
/// fires at most once without a use-count ledger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstRenovationStoneDiscount {
    pub min_wooden_rooms: u32,
    pub discount: u32,
    pub direct_to_stone: bool,
}

/// serde skip helper for `Player::animal_acquisition_bonus_points`: a zero
/// total serializes as absent, so pre-A153/B154 saves stay byte-identical and
/// the v5 state hash is unchanged (same pattern as D032's
/// `field_goods_before_final_harvest`).
fn animal_bonus_points_is_zero(points: &i32) -> bool {
    *points == 0
}

/// B029 料理教室 (Cookery Lesson): what the owner did during their CURRENT
/// work turn. Using both a 授業 (Lessons) action space and a cooking
/// (pot-symbol) improvement — converting animals to food or baking bread
/// (printed definition 「家畜を食料にする、パンを焼くなど」) — in the same
/// turn grants 1 bonus point, so the engine records both halves and awards
/// once when the pair completes. `awarded` keeps the grant to one point per
/// turn even when several conversions happen after the Lessons use. Flags are
/// cleared at every turn boundary (`next_worker_or_round`, `start_round`) and
/// when the work phase ends (`prepare_pre_harvest`), so harvest feeding /
/// round-end cooking can never combine with a stale Lessons flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookeryLessonTurnActivity {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub used_lessons: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub used_pot_improvement: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub awarded: bool,
}

/// serde skip helper for `Player::cookery_lesson_turn`: an all-false activity
/// (every game that is not mid-B029 turn) serializes as absent, so pre-B029
/// saves and the LOG_VERSION=5 state hash stay byte-identical (the
/// `animal_acquisition_bonus_points` pattern).
fn cookery_lesson_turn_is_default(activity: &CookeryLessonTurnActivity) -> bool {
    *activity == CookeryLessonTurnActivity::default()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: usize,
    pub family: u8,
    pub newborns: u8,
    pub house: House,
    pub supply: Supply,
    pub farm: Vec<Cell>,
    pub pastures: Vec<Pasture>,
    pub pet: Option<Animal>,
    pub fences: BTreeSet<(u8, u8)>,
    /// Fences permanently paid / removed from the player's 15-fence supply
    /// by card effects. Omitted from serialization when zero so LOG_VERSION=5
    /// `state_hash` remains identical for games that never pay fence materials.
    #[serde(default, skip_serializing_if = "Player::fences_paid_is_zero")]
    pub fences_paid: u32,
    pub improvements: Vec<Improvement>,
    #[serde(default)]
    pub played_cards: Vec<String>,
    /// Action spaces this player has personally used in the current work phase.
    /// Tracked only for owners of cards that inspect their prior work-phase
    /// actions (currently A161); empty sets are omitted to keep legacy saves
    /// and hashes unchanged for games that do not use such effects.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub work_phase_used_spaces: BTreeSet<Space>,
    /// B029 料理教室 (Cookery Lesson): the owner's same-turn Lessons /
    /// cooking-improvement pair (see [`CookeryLessonTurnActivity`]). Tracked
    /// only while B029 is in the played area and cleared at every turn
    /// boundary; an all-false value serializes as absent so games without
    /// B029 activity keep their exact state hash. Allowlisted in
    /// `data/player-model-allowlist.json` (C3a) because no typed extension
    /// slot models per-turn action-pair tracking with the once-per-turn
    /// award guard.
    #[serde(default, skip_serializing_if = "cookery_lesson_turn_is_default")]
    pub cookery_lesson_turn: CookeryLessonTurnActivity,
    #[serde(default)]
    pub card_points: i32,
    /// Bonus points awarded during play (e.g. B132's harvest bonus or E098's
    /// first-occupation bonus). Kept
    /// separate from `card_points` because `card_points` must always equal the
    /// sum of printed points of played cards (`CardState::validate_card_points`);
    /// mid-game grants would break that invariant and the engine's incremental
    /// validation. Counted at final scoring in `score.rs`.
    /// Omitted from serialization while zero so LOG_VERSION=5 `state_hash`
    /// values stay stable for pre-B132 games (like the empty-ledger rule for
    /// `card_accumulations`, PR #327/#371).
    #[serde(default, skip_serializing_if = "Player::bonus_points_is_zero")]
    pub bonus_points: i32,
    /// Bonus points from `AfterAnimalAcquisitionBonusPoints` cards (A153 /
    /// B154), awarded immediately on the after-animal-acquisition trigger and
    /// summed into the `cards` scoring category at game end. Kept separate
    /// from `card_points` because `card_points` must equal the printed-points
    /// sum of played cards at all times (`validate_card_points`).
    /// `skip_serializing_if` keeps a zero total out of JSON so pre-A153/B154
    /// saves stay byte-identical and the v5 state hash is unchanged (the
    /// D032 `field_goods_before_final_harvest` pattern).
    #[serde(default, skip_serializing_if = "animal_bonus_points_is_zero")]
    pub animal_acquisition_bonus_points: i32,
    /// Card ids for which an `AfterAnimalAcquisitionBonusPoints` bonus
    /// (A153 豚持ち / B154 羊持ち) has already been awarded this game
    /// (once_per_game frequency in the spec). Same skip rationale as
    /// `animal_acquisition_bonus_points`: an empty ledger serializes as
    /// absent, keeping legacy saves and the v5 hash stable.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub animal_acquisition_bonus_fired: BTreeSet<String>,
    #[serde(default)]
    pub pasture_capacity_bonus: u32,
    #[serde(default)]
    pub free_fence_wood: u32,
    #[serde(default)]
    pub improvement_wood_discount: u32,
    #[serde(default)]
    pub wooden_room_cost: Option<u32>,
    #[serde(default)]
    pub room_material_cost: Option<u32>,
    #[serde(default)]
    pub major_stone_discount_by_rooms: bool,
    #[serde(default)]
    pub stone_cost_discount: u32,
    #[serde(default)]
    pub stone_room_cost_discount: u32,
    #[serde(default)]
    pub extra_housing: u8,
    #[serde(default)]
    pub bassinet_first_occupied_used: bool,
    #[serde(default)]
    pub has_sleeping_corner: bool,
    #[serde(default)]
    pub has_homekeeper: bool,
    #[serde(default)]
    pub has_conservator: bool,
    /// C013: first wooden-house renovation may skip clay and go straight to
    /// stone at a stone discount. `#[serde(default)]` keeps pre-C013 saves
    /// loadable; the field is deliberately excluded from `PlayerHashMaterialV5`
    /// so `state_hash` values stay byte-identical to v5.
    #[serde(default)]
    pub first_renovation_stone: Option<FirstRenovationStoneDiscount>,
    /// D081 屋根梯子 (Roof Ladder): reed saved on each renovation payment
    /// (printed card: 1 less reed per renovation). Applied by the
    /// `PassiveRule::RenovationReedDiscount` rule and consulted by the
    /// renovation legality gate and payment (`engine::can_renovate` /
    /// `engine::renovate`), following the `RoomCost`/`StoneDiscount`
    /// connection pattern. `skip_serializing_if` keeps the zero state out of
    /// JSON so existing saves, observations, state hashes and content digests
    /// stay byte-identical (PR #327 pattern).
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub renovation_reed_discount: u32,
    pub begging: u32,
    /// B038 建設予定地 (Future Building Site): unused farm spaces adjacent to
    /// the house are locked until every other farm space is used.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub future_building_site: bool,
    /// B030 棒杭柵 (Wood Palisades): perimeter fence spots accept 2 wood from
    /// stock per fence (each such fence is worth 1 bonus point at scoring).
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub palisade_perimeter_fences: bool,
    /// B030 scoring: number of perimeter fences paid with 2 wood.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub perimeter_fence_wood_substitutions: u32,
    /// E016 茨の垣根 (Briar Hedge): fences on the farm perimeter cost no wood.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub free_outer_edge_fences: bool,
    /// C016 畑の柵 (Field Fences): one-shot flag — the immediate fencing action
    /// builds fences adjacent to field tiles for free.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub free_field_fences_once: bool,
    /// C132 こけら葺き職人 (Timber Shingle Maker): wood may be placed on rooms
    /// when renovating to a stone house.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub timber_shingle_maker: bool,
    /// C035 ランタンの家 (Lantern House): history flag — has the player ever
    /// discarded unplayed cards from hand (a play-time guard for C035).
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub has_discarded_from_hand: bool,
    /// D036 品種登録 (Breed Registry): sheep gained outside the breeding phase.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub sheep_gained_excluding_breeding: u32,
    /// E053 ボアスピア (Boar Spear): wild boars gained through the ordinary
    /// acquisition funnel (`engine::place_animals` — markets, card effects,
    /// worker triggers, ...) during the work action currently executing,
    /// eligible for the optional 4-food-per-boar conversion. Cleared at the
    /// start of every work action (`engine::apply_work_with_pause_options`);
    /// breeding-phase births (`src/breeding.rs`) and breeding-phase-start
    /// grants never reach `place_animals`, so they stay untracked (the D036
    /// counter precedent).
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub boars_gained_pending_convert: u32,
    /// D036: whether any sheep were converted to food during the game.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub sheep_converted_to_food: bool,
    /// E085 皮なめし職人 (Master Tanner): food accumulated on this card by
    /// converting boar/cattle to food. While this equals the owner's physical
    /// room count (`Player::rooms`), the card is a room for 1 person
    /// (`Player::e085_counts_as_room`, counted by `housing_capacity`). Skipped
    /// when zero so saves written before the field existed stay byte-identical
    /// (the `sheep_converted_to_food` pattern); like `card_housing_latches` it
    /// lives outside the v5-pinned `state_hash` material.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub e085_food_on_card: u32,
    /// E033 ビーバーの巣 (Beaver Colony): one pasture with a stable must stay
    /// empty of animals until game end.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub must_have_empty_stable_pasture: bool,
    /// E036 ハーブ園 (Herbal Garden): at least this many pastures must stay
    /// empty of animals until game end.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub must_have_empty_pasture: u32,
    /// C035 ランタンの家 (Lantern House): active flag — while this card is in play,
    /// the player cannot discard unplayed cards from hand.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub prohibit_hand_discard: bool,
    /// C117 補助作業員 (Legworker): gain 1 wood when using an action space
    /// orthogonally adjacent to a space where you already have a worker.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub orthogonal_adjacent_wood: bool,
    /// Snapshot of total crop goods in fields at the end of the final harvest
    /// field phase. Used by D032 (木のくまで / Wood Rake) to award bonus points
    /// if at least 7 goods were in fields before final harvest. Absent in v5
    /// saves; defaults to None so scoring treats it as 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_goods_before_final_harvest: Option<u32>,
    /// D132 隠れ農夫 (Hide Farmer): how many of the owner's unused farm
    /// spaces were exempted from the -1 scoring penalty by paying 1 food
    /// each. Committed once by the owner's round-14 EndOfHarvest decision
    /// (`player_targeting::commit_unused_space_food_exemption`) before the
    /// score is finalized, so re-reading the score never charges again.
    /// `score::score` subtracts the record (capped by the live unused-space
    /// count) from the `unused` category itself, which keeps C135 村長's
    /// zero-negative-points test consistent with the exempted spaces.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub unused_space_food_exemptions: u32,
    /// C099 ガーデンデザイナー (Garden Designer): food tokens placed on the
    /// owner's empty fields at the start of scoring, keyed by farm cell.
    /// Committed once by the owner's round-14 EndOfHarvest decision
    /// (`bonus_scoring_ops::apply_empty_field_food_placement`) before the
    /// score is finalized: the food is spent and the 1/4/7 thresholds pay
    /// into `bonus_points` at commit time, so re-reading the score never
    /// charges again. Per the Lookout erratum the placed food is considered
    /// planted, so `bonus_scoring_ops::empty_field_indices` excludes these
    /// cells (e.g. C033 緑化計画 no longer counts them as empty). Excluded
    /// from `PlayerHashMaterialV5` and skipped when empty for LOG_VERSION=5
    /// compatibility; save integrity is enforced by the logged-action replay
    /// comparison on load (the D132 pattern).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub garden_designer_food_on_fields: BTreeMap<usize, u32>,
    /// Farm cells holding a field where only vegetables may be planted
    /// (B068 マメ畑 / Beanfield: "this card becomes 1 field where only
    /// vegetables can be planted"). Tracked next to the farm instead of as a
    /// `Tile::Field` flag so every pre-B068 state serializes byte-identically:
    /// the set is empty for them and is skipped when serializing, which keeps
    /// the LOG_VERSION=5 `state_hash` material unchanged (the PR #327/#371
    /// pattern). The cells still count as ordinary fields everywhere else
    /// (`Player::fields`, scoring, harvest); only sowing is restricted.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub vegetable_only_fields: BTreeSet<usize>,
    /// Deliveries this player's played cards scheduled on FUTURE round
    /// spaces (spec `place_on_round_spaces`, e.g. A019 手押し鋤 / A044 池の小屋 /
    /// A047 格子垣 / B020 鎖状農具 / B041 ハウベルグ / B045 イチゴ花壇 / D043 ウサギ小屋):
    /// round number -> one entry
    /// per card placement. Every entry names the card that placed it, so the
    /// round-start collector only takes that card's own markers, and entries
    /// are consumed when their round starts.
    ///
    /// The map is skipped when empty, so a player who schedules nothing keeps
    /// byte-identical JSON: the LOG_VERSION=5 `state_hash` (this field is not
    /// part of `PlayerHashMaterialV5`, the PR #327/#371 pattern), every
    /// existing save/observation and `CardSet::content_hash` stay unchanged.
    /// Round numbers above 14 (the last round) are never stored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub round_space_deliveries: BTreeMap<u8, Vec<RoundSpaceDelivery>>,
    /// E159 老いた守銭奴 (Old Miser): per-family-member feeding discount
    /// accumulated on play by `PassiveRule::FeedingDiscountPerPerson`
    /// (adults 2→1, newborns 1→0 food per person during the feeding phase).
    /// Zero-skipped so pre-E159 saves and JSON stay byte-identical, and
    /// excluded from `PlayerHashMaterialV5` (C3a: allowlisted in
    /// `data/player-model-allowlist.json` because no typed extension slot
    /// models feeding-requirement modifiers).
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub feeding_discount_per_person: u32,
    /// B140 農場労働者 (Farmyard Worker): goods newly placed on the owner's
    /// farmyard by worker actions during the current work phase (crops sown
    /// plus animals placed from supply; animal moves and card-local zones
    /// excluded; see `Player::farmyard_goods_count`). Cleared at round start.
    /// Zero-skipped so saves without B140 keep their JSON, and excluded from
    /// `PlayerHashMaterialV5` (allowlisted in `data/player-model-allowlist.json`).
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub work_phase_farmyard_goods_placed: u32,
    /// Animal-holding spaces provided by played cards (the common card-holding
    /// infrastructure, see [`crate::card_animal_hold`]). Empty for players
    /// without such cards and for saves written before the feature existed.
    #[serde(default)]
    pub card_animal_holdings: Vec<crate::card_animal_hold::CardAnimalHolding>,
    /// Virtual field slots provided by played cards (V14_CARD_AS_FIELD,
    /// see [`crate::card_field`]). Skipped when empty so LOG_VERSION=5
    /// `state_hash()` and existing save JSON remain byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_fields: Vec<crate::card_field::CardField>,
    /// Number of feeding phases the player has completed (A148/B086 capacity).
    #[serde(default)]
    pub feeding_phases_completed: u32,
    /// B115 板金工の親方: +1 animal per pasture without a stable.
    #[serde(default)]
    pub pasture_without_stable_bonus: u32,
    /// D011 芝生用肥料: a 1-space pasture holds 3 animals (6 with a stable).
    #[serde(default)]
    pub lawn_fertilizer_size_one: bool,
    /// E012 家畜の寝床: +1 animal per unfenced stable.
    #[serde(default)]
    pub unfenced_stable_bonus: u32,
    /// C089 厩の親方 (Stable Master): exactly one unfenced stable may hold
    /// up to 3 animals of one type. Latched by
    /// `PassiveRule::OneUnfencedStableCapacity3`; the owner chooses that
    /// stable by placing the extra animal there and the choice is derived
    /// live from board state (see `Player::c089_enhanced_stable_cell` and
    /// `Player::c089_chosen_stable_cell`). Zero/false is skipped in
    /// serialization so existing saves and the LOG_VERSION=5 state hash
    /// stay byte-identical; deliberately absent from
    /// `PlayerHashMaterialV5`. Allowlisted in
    /// `data/player-model-allowlist.json`.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub c089_stable_master: bool,
    /// E012 家畜の寝床: +2 animals per pasture that contains a stable.
    #[serde(default)]
    pub pasture_with_stable_bonus: u32,
    /// B115 板金工の親方: extra crops placed on each sown field.
    #[serde(default)]
    pub extra_sow_crop_per_field: u32,
    /// C151 種まきの指導者 (Sowing Director): number of Sow actions the owner
    /// has earned because another player used `GrainUtilization`. Each grant is
    /// recorded here until the owner consumes one (the consumption rule is the
    /// companion C151 card task). Zero is skipped in serialization so existing
    /// saves and the LOG_VERSION=5 state hash stay byte-identical; the field is
    /// deliberately absent from `PlayerHashMaterialV5`. Allowlisted in
    /// `data/player-model-allowlist.json` (C3a) because no typed extension slot
    /// models earned extra-action counts.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub granted_sow_actions: u32,
    /// E084 ドリーの母: sheep breed with this many animals (None = base rule 2).
    #[serde(default)]
    pub sheep_breeding_requirement: Option<u32>,
    /// Active cost-substitution rules granted by played cards (`other.kind: substitute_cost`,
    /// e.g. A016 Rammed Clay, D117 Wood Expert). Excluded from `PlayerHashMaterialV5` and
    /// skipped when empty so `LOG_VERSION=5` `state_hash`, saves, and MCTS digests stay
    /// byte-identical when no substitution card is active.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost_substitutions: Vec<CostSubstitutionRule>,
    /// Round number in which each card in `played_cards` was played (Issues #633 & #685,
    /// e.g. C155 `played_this_round`). Excluded from `PlayerHashMaterialV5` so
    /// `LOG_VERSION=5` `state_hash` values stay byte-identical.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_play_rounds: BTreeMap<String, u8>,
    /// D-1 (`docs/vocab-design/housing-and-renovation-exceptions.md`): active when a
    /// played card carries `PassiveRule::ForbidRenovation` (e.g. A010 Wooden Shed,
    /// B033 Mantlepiece). Blocks all house renovations via `renovation_target` without
    /// forbidding room construction. Excluded from `PlayerHashMaterialV5` because it is
    /// derived from `played_cards`.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub renovation_forbidden: bool,
    /// D-4 (`docs/vocab-design/housing-and-renovation-exceptions.md`): set of card IDs
    /// currently latched as extra person-housing slots (e.g. A010, C085, E085, A127).
    /// Contributes +1 per latched card to [`Player::housing_capacity`] without altering
    /// [`Player::rooms`] or end-game room scoring.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub card_housing_latches: BTreeSet<String>,
    /// Stables permanently removed from the player's personal 4-stable stock by
    /// card effects (e.g., B149 Open-Air Farmer; `docs/vocab-design/fence-stable-livestock-six-cards.md` D-4).
    /// Counts toward the 4-stable budget (`stables_budget_used() <= 4`) and is
    /// skipped when zero so `LOG_VERSION=5` `state_hash` stays byte-identical.
    #[serde(default, skip_serializing_if = "Player::usize_is_zero")]
    pub stables_removed_from_stock: usize,
    /// Rich payload captured from this player's most recent resolved Sow action
    /// (Issue #757 `before_sow` / `after_sow` foundation). Excluded from
    /// `PlayerHashMaterialV5` and skipped when `None` so `LOG_VERSION=5`
    /// `state_hash`, saves, and MCTS digests stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sow_payload: Option<crate::sow_hooks::SowPayload>,
    /// Foundation state for Issue #772 special card mechanisms
    /// (A165/B103/B155/D117/E082). Excluded from `PlayerHashMaterialV5` and
    /// skipped when empty so `LOG_VERSION=5` `state_hash`, saves, and MCTS
    /// digests stay byte-identical when no special mechanism is active.
    #[serde(
        default,
        skip_serializing_if = "crate::card_special_ops::CardSpecialOpsState::is_empty"
    )]
    pub special_ops: crate::card_special_ops::CardSpecialOpsState,
    /// Active alternative-action substitution rules (e.g. C140 Packaging Artist:
    /// Minor Improvement action -> Bake Bread). Excluded from `PlayerHashMaterialV5`
    /// and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternative_action_rules: Vec<crate::alt_action_access::AlternativeActionRule>,
    /// Active Major Improvement access-expansion rules (e.g. D131 Craftsmanship Promoter:
    /// lower-row Major Improvements buildable via Minor Improvement action). Excluded from
    /// `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub major_access_rules: Vec<crate::alt_action_access::MajorAccessRule>,
    /// Active ratio-based occupation food-cost substitution rules (e.g. E060 Working Gloves:
    /// 1 building resource for up to 2 food per occupation play). Excluded from
    /// `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub occupation_cost_substitutions: Vec<crate::alt_action_access::OccupationCostSubstitution>,
    /// Active multi-room / house-material room-construction cost rules (Issue #834).
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_construction_cost_rules: Vec<crate::room_renovation_events::RoomConstructionCostRule>,
    /// Active post-room-construction and post-renovation trigger rules supporting actor and
    /// cross-player dispatch (Issue #834). Excluded from `PlayerHashMaterialV5` and skipped
    /// when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_renovation_triggers: Vec<crate::room_renovation_events::RoomRenovationTriggerRule>,
    /// Active `before_pay_occupation_cost` food-gain rules (e.g. D049 Bookshelf, D152 Patron).
    /// Skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before_pay_occupation_rules: Vec<crate::field_sow_occ_ops::BeforePayOccupationCostRule>,
    /// Active board-space occupation food payment rules (e.g. B155 Art Teacher).
    /// Skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board_space_occ_payment_rules:
        Vec<crate::field_sow_occ_ops::BoardSpaceOccupationPaymentRule>,
    /// Active action-space-scoped cost discount rules (e.g. D082 Hunting Trophy).
    /// Skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub space_scoped_discounts: Vec<crate::field_sow_occ_ops::SpaceScopedDiscountRule>,
    /// Active flexible ratio/multi-good cost substitution rules (e.g. B145, D088, D095, D117).
    /// Skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flexible_cost_substitutions: Vec<crate::field_sow_occ_ops::FlexibleCostSubstitutionRule>,
    /// Signed per-field sow yield modifier (e.g. `-1` for E017 Skimmer Plow).
    /// Skipped when zero for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Player::bonus_points_is_zero")]
    pub sow_yield_delta: i32,
    /// C037 人工丘の集落 (Dwelling Mound): food that must be paid for each
    /// new field tile placed on the farm, accumulated on play by
    /// `PassiveRule::FieldTileFoodCost`. Zero-skipped so pre-C037 saves and
    /// JSON stay byte-identical, and excluded from `PlayerHashMaterialV5`
    /// (C3a: allowlisted in `data/player-model-allowlist.json` because the
    /// placement primitives `engine::plow_at` / `Player::plow_field` /
    /// `available_field` receive only the player and no typed extension slot
    /// models a per-placement mandatory cost; the value is derived from
    /// `played_cards`, like `sow_yield_delta`).
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub field_tile_food_cost_per_tile: u32,
    /// C108 居候 (Layabout) one-shot skip flag for the next harvest.
    /// Excluded from `PlayerHashMaterialV5` and skipped when unarmed for
    /// `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Player::c108_skip_is_unarmed")]
    pub c108_next_harvest_skip: crate::field_crop_batch3_ops::C108NextHarvestSkip,
    /// C024 小麦畑のベッド (Bed in the Grain Field) one-shot flag: armed when
    /// C024 is played, consumed at the start of the next harvest regardless
    /// of room (the family grows only when the house has space for a
    /// newborn). Mirrors the C108 flag above: excluded from
    /// `PlayerHashMaterialV5` and skipped when false for `LOG_VERSION=5`
    /// compatibility. Registered in `data/player-model-allowlist.json`
    /// because the plan-driven harvest route reads it directly in both the
    /// live harvest and its previews.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub c024_next_harvest_family_growth: bool,
    /// Active round-gated resource-choice rules (e.g. A114 Seasonal Worker: grain or
    /// vegetable from round 6+ on Day Laborer). Excluded from `PlayerHashMaterialV5`
    /// and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub round_gated_gain_rules: Vec<crate::vocab_ext_ops::RoundGatedGainRule>,
    /// Active same-good prior-accumulation rules (e.g. A161 Patch Caretaker). Excluded
    /// from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub same_good_accumulation_rules: Vec<crate::vocab_ext_ops::SameGoodAccumulationRule>,
    /// Active per-animal-gained event-payload rules (e.g. C052 Huntsman's Hat). Excluded
    /// from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub per_animal_gained_rules: Vec<crate::vocab_ext_ops::PerAnimalGainedRule>,
    /// Active cross-space accumulation threshold rules (e.g. D110 Fish Farmer). Excluded
    /// from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accumulation_threshold_rules: Vec<crate::vocab_ext_ops::AccumulationThresholdRule>,
    /// Persistent action prohibitions (e.g. A010 Wooden Shed: forbid renovation). Excluded
    /// from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_prohibitions: Vec<crate::persistent_effects::ActionProhibition>,
    /// Conditional housing capacity modifiers (e.g. C010 Bunk Beds: +1 capacity at 4 rooms).
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditional_housing_rules: Vec<crate::persistent_effects::ConditionalHousingRule>,
    /// Temporary housing capacity rules with round-end expiry (e.g. A127 Lodger through round 9).
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub temporary_housing_rules: Vec<crate::persistent_effects::TemporaryHousingRule>,
    /// Persistent cost waivers by construction scope (e.g. C014 Straw-Thatched Roof: waive reed
    /// for room building and renovation). Excluded from `PlayerHashMaterialV5` and skipped when
    /// empty for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost_waivers: Vec<crate::persistent_effects::CostWaiverRule>,
    /// Per-card, per-round usage ledger for optional-payment future-round
    /// delivery windows (Issue #806, e.g. C064 once-per-round payment).
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty so
    /// `LOG_VERSION=5` `state_hash`, saves, and MCTS digests stay
    /// byte-identical when unused.
    #[serde(
        default,
        skip_serializing_if = "crate::future_delivery_ops::FutureDeliveryWindowState::is_empty"
    )]
    pub future_delivery_windows: crate::future_delivery_ops::FutureDeliveryWindowState,
    /// Pre-recorded owner choices for optional round-start card effects
    /// (A090/B097/B135/C064; see
    /// `future_delivery_ops::RoundStartPlanChoice`). The round-start
    /// dispatcher cannot pause for a decision, so the choice is set before
    /// the round opens and consumed by the card's round-start handler.
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty so
    /// `LOG_VERSION=5` `state_hash`, saves, and MCTS digests stay
    /// byte-identical when unused.
    #[serde(
        default,
        skip_serializing_if = "crate::future_delivery_ops::RoundStartPlanState::is_empty"
    )]
    pub round_start_plans: crate::future_delivery_ops::RoundStartPlanState,
    /// Active action-timing rules granted by played cards (Issue #833:
    /// before-worker-space, on-action-space-use, and positional triggers).
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty for
    /// `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_timing_rules: Vec<crate::action_timing_ops::ActionTimingRule>,
    /// Round number (1..=14) in which each played card entered play (e.g. D099
    /// Earthenware Potter checking `round <= 4`). Excluded from
    /// `PlayerHashMaterialV5` and skipped when empty so `LOG_VERSION=5`
    /// `state_hash`, saves, and MCTS digests stay byte-identical.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub played_card_rounds: BTreeMap<String, u8>,
    /// Shared state for Issue #1015 sowing & field-related special operations
    /// (A017/A020/A105/C020/D141/E018). Excluded from `PlayerHashMaterialV5`
    /// and skipped when empty so `LOG_VERSION=5` `state_hash`, legacy saves,
    /// and MCTS digests stay byte-identical when no rule is active.
    #[serde(
        default,
        skip_serializing_if = "crate::field_sow_special_ops::FieldSowSpecialState::is_empty"
    )]
    pub field_sow_special: crate::field_sow_special_ops::FieldSowSpecialState,
    /// Virtual field slots represent separate fields. They cannot store a
    /// second crop under the top crop of a specific physical farm cell.
    /// A113 vegetables waiting beneath grain.
    #[serde(
        default,
        skip_serializing_if = "crate::field_crop_batch2_ops::UnderCropFieldOverlay::is_empty"
    )]
    pub under_crop_overlay: crate::field_crop_batch2_ops::UnderCropFieldOverlay,
    /// E148 怠け者 (Lazybones): action spaces currently holding one of the
    /// owner's unbuilt stables. While `k` spaces remain in this set, those `k`
    /// stables are isolated from the owner's unbuilt stable supply
    /// (`stables_committed() + k <= 4`, see [`Player::stables_committed`]) and
    /// cannot be built onto the farm until another player uses the
    /// corresponding action space. Kept outside `PlayerHashMaterialV5` with
    /// `skip_serializing_if` so pre-E148 saves and v5 `state_hash` fixtures
    /// stay byte-identical when unused.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub e148_reserved_spaces: BTreeSet<Space>,
    /// A123 梁打ち (Frame Builder): when building a clay/stone room (once per room)
    /// or renovating to clay/stone (once per action), may replace 2 clay or 2 stone
    /// with 1 wood. Excluded from `PlayerHashMaterialV5` and skipped when false so
    /// `LOG_VERSION=5` `state_hash`, saves, and MCTS digests stay byte-identical.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub frame_builder_substitution: bool,
    /// Granted extra actions (e.g. D112 Young Farmer's "sow", ported from
    /// PR #809) the owner may execute without placing a worker. A card
    /// grants an action when its trigger resolves; one entry is consumed
    /// per granted action at execution. Serialization follows the
    /// `round_space_deliveries` pattern: skipped when empty so existing
    /// saves keep byte-identical JSON, and the field is deliberately NOT
    /// part of `PlayerHashMaterialV5` so LOG_VERSION=5 `state_hash`
    /// values stay stable for games that never grant an action. The
    /// granted action's *effect* (supply/farm changes at execution) is
    /// captured by `state_hash`, keeping save/load/replay reproducible.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_actions: Vec<GrantedAction>,
}

/// One card-granted extra action waiting in a player's store (PR #809:
/// D112's granted "sow"). `kind` is the free-action kind name ("sow").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantedAction {
    pub kind: String,
    pub source_card: String,
}
/// What a card places on a future round space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpacePayload {
    /// Animals the owner acquires when that round starts (B041 Hauberg).
    Animal { animal: Animal, amount: u32 },
    /// Goods the owner collects when that round starts (A044 池の小屋 /
    /// A047 格子垣 / B045 イチゴ花壇 / D043 ウサギ小屋).
    Good { good: Good, amount: u32 },
    /// A field tile the owner plows when that round starts (A019 手押し鋤 /
    /// B020 鎖状農具).
    FieldTile,
    /// A stable taken out of the owner's four-piece supply.
    Stable,
    /// A room tile to be used only by the associated future effect.
    Room,
    /// A marker with no material value.
    Marker,
}

/// The action offered after a reserved piece reaches its round. Definitions
/// describe capabilities rather than card identities; normal action legality
/// still applies when an offer is resolved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpaceAction {
    BuildStable,
    BuildRoom {
        required_house: Option<House>,
    },
    Plow {
        food_cost: u32,
    },
    ChooseAction {
        options: Vec<RoundSpaceGrantedAction>,
    },
    /// Optional paid purchase of the reserved good at round start.
    BuyPayload {
        food_cost: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpaceGrantedAction {
    Sow,
    Fence,
    MinorImprovement,
    FreeOccupation,
}

/// One delivery a played card scheduled on a future round space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSpaceDelivery {
    /// Card that placed this delivery. The round-start collector only takes
    /// the placing card's own deliveries (per-card marker separation, the
    /// rule `docs/bga-card-effect-vocabulary.md` records for
    /// `round_space_has_marker`: markers are consumed atomically and per
    /// owner, so overlapping cards never steal each other's goods).
    pub card_id: String,
    pub payload: RoundSpacePayload,
    /// Absent for legacy automatic goods and field deliveries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<RoundSpaceAction>,
}

/// How payloads map onto resolved future round slots in
/// [`schedule_round_space_deliveries`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpacePayloads {
    /// Place the same payload on every resolved future round (`Some(r)`).
    Uniform(RoundSpacePayload),
    /// Positional 1-to-1 mapping against `targets.resolve(...)`: any `None`
    /// slot (e.g., round > 14 overflow) discards its paired payload without
    /// shifting later payloads into earlier rounds.
    Positional(Vec<RoundSpacePayload>),
    /// Cycle through `sequence` in fixed order (`index % sequence.len()`)
    /// across resolved target slots, discarding any `None` overflow.
    Alternating(Vec<RoundSpacePayload>),
}

impl RoundSpacePayloads {
    /// Convert a raw payload slice into the standard placement pattern:
    /// single element -> [`Self::Uniform`], multiple elements -> [`Self::Positional`].
    pub fn from_slice(payloads: &[RoundSpacePayload]) -> Option<Self> {
        match payloads {
            [] => None,
            [single] => Some(Self::Uniform(*single)),
            many => Some(Self::Positional(many.to_vec())),
        }
    }
}

/// Unified multi-use stacking placement helper (V09 foundation).
///
/// Resolves `targets` at `current_round` for `player`, maps `payloads` using
/// uniform, positional (with `None` overflow discard and no shifting), or
/// fixed-order alternating patterns, and **appends** each valid future
/// delivery (`current_round < r <= 14`) to `player.round_space_deliveries` so
/// repeated triggers stack cleanly on the same future round.
pub fn schedule_round_space_deliveries(
    player: &mut Player,
    current_round: u8,
    source_card: &str,
    targets: &crate::cards::RoundSpaceTargets,
    payloads: &RoundSpacePayloads,
) -> usize {
    let resolved = targets.resolve(current_round, player);
    let mut scheduled = 0usize;
    for (index, target) in resolved.into_iter().enumerate() {
        let Some(round) = target else { continue };
        if round <= current_round || round > 14 {
            continue;
        }
        let payload = match payloads {
            RoundSpacePayloads::Uniform(payload) => *payload,
            RoundSpacePayloads::Positional(list) => match list.get(index) {
                Some(payload) => *payload,
                None => continue,
            },
            RoundSpacePayloads::Alternating(sequence) => {
                if sequence.is_empty() {
                    continue;
                }
                sequence[index % sequence.len()]
            }
        };
        let before = player
            .round_space_deliveries
            .get(&round)
            .map_or(0, Vec::len);
        player.schedule_round_space_delivery(round, source_card, payload);
        let after = player
            .round_space_deliveries
            .get(&round)
            .map_or(0, Vec::len);
        if after > before {
            scheduled += 1;
        }
    }
    scheduled
}

/// Layer 0: the single canonical structure of public game state.
///
/// Every path that reads or writes public state (engine, dispatcher, apply,
/// validation, MCTS, replay) must go through this struct — there is no second
/// copy of any field here. Fields that used to live as `Game` mirrors with a
/// duplicate in `Observation` (`well_food_schedule`, `card_uses`) now live
/// only here; `Game::observation` projects them to the observer together with
/// the rest of the struct.
///
/// Deliberately NOT part of Layer 0:
/// - `Game::pending` / `event_budget` / `next_decision_id`: transition
///   machinery (decision bookkeeping), not public state; restructured by the
///   dispatcher two-axis design.
/// - `Game::card_use_limits`: immutable derived data (`CardDefinition::use_limit`
///   over the public card set); it never changes during play, so it is a
///   cache next to its source, not state.
/// - `Game::delayed_well`: the private source of truth; the public mirror of
///   it is `well_food_schedule` below.
/// - `Game::log`: the replay record; its integrity is enforced by the event
///   hash chain and `load_json` replay verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicState {
    pub round: u8,
    pub active_player: usize,
    pub start_player: usize,
    pub used: BTreeSet<Space>,
    /// Per-player used spaces for C117 補助作業員 (Legworker): which spaces
    /// each player has workers on. Index matches player index.
    #[serde(default, skip_serializing_if = "used_by_player_is_empty")]
    pub used_by_player: Vec<BTreeSet<Space>>,
    pub revealed: Vec<RoundCard>,
    pub accumulations: BTreeMap<Space, u32>,
    pub animal_accumulations: BTreeMap<Space, u32>,
    /// Number of workers placed on each space this round. Used by A025/A026
    /// to check space occupancy. Cleared at round start.
    #[serde(default)]
    pub space_occupants: BTreeMap<Space, u8>,
    /// A025 Bassinet: the first NON-accumulating space a worker was placed
    /// on this round, in chronological use order. `space_occupants` is a
    /// BTreeMap and carries no time information, so the "first used" space
    /// (official text: 各労働フェイズに最初に使われた累積でないアクションスペース)
    /// is recorded here instead of being derived from pool order.
    /// Cleared at round start; `serde(default)` keeps pre-A025 saves loading.
    #[serde(default)]
    pub first_non_accum_space_used: Option<Space>,
    /// A025/A026 shared entry: the first player who placed a worker on each
    /// space this round. The official texts let the owner enter a space that
    /// ANOTHER player is using alone (「他のプレイヤーが1人で使っている場合」),
    /// so a player may never re-enter a space their own worker already
    /// occupies — the first occupant identity makes that checkable. Cleared
    /// at round start; `serde(default)` + `skip_serializing_if` keep
    /// pre-A025 saves byte-identical (PR #327 pattern).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub space_occupant_owner: BTreeMap<Space, usize>,
    /// C129: player whose first placement of the round opened Urgent Wish
    /// for sharing. Later placements on other spaces do not change this fact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c129_urgent_wish_first_worker: Option<usize>,
    pub players: Vec<Player>,
    pub improvement_market: Vec<Improvement>,
    pub work_quota: Vec<u8>,
    pub workers_placed: Vec<u8>,
    /// Per-seat temporary round-only worker grants (Issue #3083: Wave 1b
    /// shared mechanism for A022/B022/D022). Each entry is `(source_card_id,
    /// return_policy)`. Cleared at round boundary during returning home and
    /// excluded from `work_quota`, feeding, and family-size scoring.
    /// Excluded from `PublicStateHashMaterialV5` so pre-existing v5 hashes
    /// remain invariant.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub temporary_workers: BTreeMap<
        usize,
        Vec<(
            String,
            crate::worker_placement_ops::TemporaryWorkerReturnPolicy,
        )>,
    >,
    /// Per-seat B024 offer, declaration and pair progress (engine/work.rs).
    /// Missing entries are inactive. Cleared at each round
    /// boundary. Skipped when empty so pre-existing saves, the
    /// `initial_public_state` snapshot and `LOG_VERSION=5` `state_hash`
    /// stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consecutive_bonus_remaining: Vec<u8>,
    /// Per-seat A094 怠惰な種まき (Lazy Sowman) follow-up placement stage
    /// (engine/work.rs; `A094_STAGE_*` in engine.rs). Missing entries are
    /// inactive, `1` means the owner declined an unconditional Sow on their
    /// own turn and owes one follow-up placement at the end of that turn, and
    /// `2` means the follow-up placement turn is open (every action space is
    /// enterable, even an occupied one). Cleared at each round boundary and
    /// when the follow-up placement commits. Skipped when empty so
    /// pre-existing saves, the `initial_public_state` snapshot and the
    /// `LOG_VERSION=5` `state_hash` stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub a094_followup_stage: Vec<u8>,
    pub additional_action_space_enabled: bool,
    /// D085 読書家 (Reader): whether this game uses a draft variant for card
    /// selection. The printed threshold is 6 played occupations in a
    /// non-draft random-hand game but 7 when a draft variant is used
    /// (BGA's simplified Keep 7 out of 10 counts as draft variant, BGA bug
    /// #195340). Set at game construction from the selection mode
    /// (`Game::with_cards_and_hands*` are drafted-hand entries and default
    /// to `true`; `draft_game::start_game_from_draft` overrides it from the
    /// `DraftMode`, where `Deal7` is the non-draft random deal). Excluded
    /// from `PublicStateHashMaterialV5` so v5 state hashes stay identical;
    /// `serde(default)` + skip-when-false keeps pre-D085 saves byte-identical.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub draft_variant_enabled: bool,
    pub finished: bool,
    /// Public mirror of `Game::delayed_well` (Finding A, PR #265): which
    /// player receives one food at which future round from a Well purchase.
    /// Well purchases are public actions, so the schedule is public state.
    /// `serde(default)` keeps pre-aggregation saves loading.
    #[serde(default)]
    pub well_food_schedule: BTreeMap<u8, Vec<usize>>,
    /// Per-card use counts in the current round. Card plays are public
    /// actions, so the ledger is public state. Cleared at each round
    /// boundary; `serde(default)` keeps pre-aggregation saves loading.
    /// Key format: "card_id:EventKind" (e.g., "TEST_LIMITED:WorkerPlaced"),
    /// allowing per-(card, event_kind) limits within the same round period.
    #[serde(default)]
    pub card_uses: BTreeMap<String, u32>,
    /// Per-card use counts for the entire game. Used for "once_per_game"
    /// frequency effects (e.g., A018 Wheel Plow). Never cleared.
    /// `serde(default)` keeps pre-aggregation saves loading.
    #[serde(default)]
    pub card_uses_game: BTreeMap<String, u32>,
    /// Per-card resource accumulations on played cards. Cards that place
    /// resources on themselves (e.g., "place 1 wood on this card each round")
    /// store their accumulations here. Keyed by player index, then card ID,
    /// then resource type. `serde(default)` keeps pre-aggregation saves loading.
    /// `skip_serializing_if = "BTreeMap::is_empty"` keeps empty ledger out of
    /// JSON so pre-card_accumulations saves stay byte-identical (PR #327 pattern).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    /// Returning-home phase & round-end tracking ledger (Issues #633 & #685).
    /// Excluded from `PublicStateHashMaterialV5` so `LOG_VERSION=5` `state_hash`
    /// stays byte-identical while saves and `Observation` carry full fidelity.
    #[serde(
        default,
        skip_serializing_if = "crate::returning_home::ReturningHomeRoundLedger::is_empty",
        deserialize_with = "deserialize_returning_home"
    )]
    pub returning_home: crate::returning_home::ReturningHomeRoundLedger,
    /// V07 typed card-local storage (unordered bag, irretrievable bank, ordered
    /// LIFO stack, unique set, heterogeneous pairs, non-resource tokens, and
    /// one-shot empty-trigger latch; `docs/vocab-design/card-storage-and-stacks.md`
    /// §4.2 Option B). Omitted when empty and excluded from `PublicStateHashMaterialV5`
    /// so v5 `state_hash` and pre-V07 saves stay byte-identical; covered by
    /// `integrity_hash` when non-empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_storage: BTreeMap<usize, BTreeMap<String, crate::card_storage::CardStorageState>>,
    /// Per-round chronological worker placement history, blocked-after-retrieval
    /// spaces, and card-hosted workers (Issue #593 foundation). Cleared at each
    /// round boundary; excluded from `PublicStateHashMaterialV5` so
    /// `LOG_VERSION=5` `state_hash` values remain invariant.
    #[serde(
        default,
        skip_serializing_if = "crate::worker_relocation::RoundPlacementHistory::is_empty"
    )]
    pub round_placement_history: crate::worker_relocation::RoundPlacementHistory,
    /// Multi-occupant action-space ledger (Issue #592). Cleared at each round
    /// boundary; excluded from `PublicStateHashMaterialV5` so `LOG_VERSION=5`
    /// `state_hash` values remain invariant when empty.
    #[serde(
        default,
        skip_serializing_if = "crate::worker_placement_ops::SpaceOccupancyLedger::is_empty"
    )]
    pub space_occupancy_ledger: crate::worker_placement_ops::SpaceOccupancyLedger,
    /// Idempotency guard for other-player action-space reactions (Issue #2586).
    /// Tracks which action UIDs have already triggered reactions to prevent
    /// double-firing on resume paths. Cleared at each round boundary.
    #[serde(default, skip_serializing_if = "ReactionExecutionGuard::is_empty")]
    pub reaction_execution_guard: ReactionExecutionGuard,
    /// Per-card token stacks/multisets on played cards. Cards that place
    /// ordered stacks (LIFO) or token multisets on themselves store them here.
    /// Keyed by (player, card_id). `serde(default)` keeps pre-aggregation saves loading.
    /// `skip_serializing_if` keeps empty ledger out of
    /// JSON so pre-card_stacks saves stay byte-identical.
    #[serde(default, skip_serializing_if = "CardStackRegistry::is_empty")]
    pub card_stacks: CardStackRegistry,
    /// Extra (heterogeneous or bonus) goods placed on any action space
    /// (accumulating or non-accumulating) by card effects (Issue #794:
    /// e.g. C093, C114, C130, D101, E015). Collected alongside the space's
    /// native goods when the next worker uses that space.
    /// Excluded from `PublicStateHashMaterialV5` with `serde(default)` and
    /// `skip_serializing_if = "BTreeMap::is_empty"` so `LOG_VERSION=5`
    /// `state_hash`, legacy saves, and MCTS digests remain byte-identical
    /// when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub space_extra_goods: BTreeMap<Space, BTreeMap<Good, u32>>,
    /// Registry of card-provided action spaces (A039, A162, D116, E161).
    /// Cleared at each round boundary; excluded from `PublicStateHashMaterialV5`
    /// so `LOG_VERSION=5` `state_hash` values remain invariant when empty.
    #[serde(
        default,
        skip_serializing_if = "crate::card_action_space_ops::CardActionSpaceRegistry::is_empty"
    )]
    pub card_action_spaces: crate::card_action_space_ops::CardActionSpaceRegistry,
}

/// Cell as the LOG_VERSION=5 hash tuple serialized it (three fields).
/// `Cell::field_stones` (C006 石取り作業, PR #363) is deliberately excluded:
/// its serde bytes must not shift v5 `state_hash` values, so legacy fixtures
/// keep verifying (same pattern as 332f8114 `PlayerHashMaterialV5`).
#[derive(Serialize)]
pub(crate) struct CellHashMaterialV5<'a> {
    tile: &'a Tile,
    stable: &'a bool,
    stable_animal: &'a Option<Animal>,
}

/// Player as the LOG_VERSION=5 hash tuple serialized it, in declaration
/// order, projecting `farm` through [`CellHashMaterialV5`]. Field additions
/// after v5 that carry serde `default`/`skip_serializing_if` attributes
/// (e.g. `field_goods_before_final_harvest`) are serialized here with the
/// same attributes so hash values stay identical to the v5 byte stream.
#[derive(Serialize)]
pub(crate) struct PlayerHashMaterialV5<'a> {
    id: &'a usize,
    family: &'a u8,
    newborns: &'a u8,
    house: &'a House,
    supply: &'a Supply,
    farm: Vec<CellHashMaterialV5<'a>>,
    pastures: &'a Vec<Pasture>,
    pet: &'a Option<Animal>,
    fences: &'a BTreeSet<(u8, u8)>,
    improvements: &'a Vec<Improvement>,
    played_cards: &'a Vec<String>,
    card_points: &'a i32,
    pasture_capacity_bonus: &'a u32,
    free_fence_wood: &'a u32,
    improvement_wood_discount: &'a u32,
    wooden_room_cost: &'a Option<u32>,
    room_material_cost: &'a Option<u32>,
    major_stone_discount_by_rooms: &'a bool,
    stone_cost_discount: &'a u32,
    extra_housing: &'a u8,
    begging: &'a u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    field_goods_before_final_harvest: &'a Option<u32>,
    #[serde(skip_serializing_if = "usize_ref_is_zero")]
    stables_removed_from_stock: &'a usize,
}

fn usize_ref_is_zero(n: &&usize) -> bool {
    **n == 0
}

/// The exact `PublicState` field set the LOG_VERSION=5 `state_hash` tuple
/// serialized, in declaration order. Serializing this mirror produces
/// byte-identical JSON to serializing the 13-field v5 `PublicState`, so
/// `state_hash` VALUES are unchanged by the Layer-0 aggregation even though
/// `PublicState` grew. The aggregated fields (`well_food_schedule`,
/// `card_uses`, `card_accumulations`) are deliberately excluded here — their
/// integrity is enforced by `integrity_hash` instead. Do not reorder or add fields.
#[derive(Serialize)]
pub(crate) struct PublicStateHashMaterialV5<'a> {
    round: &'a u8,
    active_player: &'a usize,
    start_player: &'a usize,
    used: &'a BTreeSet<Space>,
    revealed: &'a Vec<RoundCard>,
    accumulations: &'a BTreeMap<Space, u32>,
    animal_accumulations: &'a BTreeMap<Space, u32>,
    players: Vec<PlayerHashMaterialV5<'a>>,
    improvement_market: &'a Vec<Improvement>,
    work_quota: &'a Vec<u8>,
    workers_placed: &'a Vec<u8>,
    additional_action_space_enabled: &'a bool,
    finished: &'a bool,
}

impl PublicState {
    /// Round-only persons granted on top of the family for `seat`.
    ///
    /// E093 牽引役 (Motivator) may place one person from the supply in a round
    /// without growing the family (`docs/rule-decisions.md` 2026-12-24). The
    /// engine expresses that as one extra `work_quota` slot recorded in
    /// `temporary_workers`, and the round boundary rebuilds the quota from
    /// `Player::family` and clears the ledger, so this is the only value that
    /// may lift the `work_quota <= family` bound.
    pub fn granted_persons(&self, seat: usize) -> u8 {
        use crate::worker_placement_ops::seat_temporary_workers_remaining;
        let remaining = seat_temporary_workers_remaining(self, seat);
        u8::try_from(remaining).unwrap_or(u8::MAX)
    }

    /// A094 怠惰な種まき (Lazy Sowman) follow-up placement stage for `seat`
    /// (`A094_STAGE_*` in engine.rs). Missing entries are inactive.
    pub fn a094_stage(&self, seat: usize) -> u8 {
        self.a094_followup_stage.get(seat).copied().unwrap_or(0)
    }

    /// v5-pinned hash material for this state (see [`PublicStateHashMaterialV5`]).
    fn hash_material_v5(&self) -> PublicStateHashMaterialV5<'_> {
        PublicStateHashMaterialV5 {
            round: &self.round,
            active_player: &self.active_player,
            start_player: &self.start_player,
            used: &self.used,
            revealed: &self.revealed,
            accumulations: &self.accumulations,
            animal_accumulations: &self.animal_accumulations,
            players: self
                .players
                .iter()
                .map(|p| PlayerHashMaterialV5 {
                    id: &p.id,
                    family: &p.family,
                    newborns: &p.newborns,
                    house: &p.house,
                    supply: &p.supply,
                    farm: p
                        .farm
                        .iter()
                        .map(|c| CellHashMaterialV5 {
                            tile: &c.tile,
                            stable: &c.stable,
                            stable_animal: &c.stable_animal,
                        })
                        .collect(),
                    pastures: &p.pastures,
                    pet: &p.pet,
                    fences: &p.fences,
                    improvements: &p.improvements,
                    played_cards: &p.played_cards,
                    card_points: &p.card_points,
                    pasture_capacity_bonus: &p.pasture_capacity_bonus,
                    free_fence_wood: &p.free_fence_wood,
                    improvement_wood_discount: &p.improvement_wood_discount,
                    wooden_room_cost: &p.wooden_room_cost,
                    room_material_cost: &p.room_material_cost,
                    major_stone_discount_by_rooms: &p.major_stone_discount_by_rooms,
                    stone_cost_discount: &p.stone_cost_discount,
                    extra_housing: &p.extra_housing,
                    begging: &p.begging,
                    field_goods_before_final_harvest: &p.field_goods_before_final_harvest,
                    stables_removed_from_stock: &p.stables_removed_from_stock,
                })
                .collect(),
            improvement_market: &self.improvement_market,
            work_quota: &self.work_quota,
            workers_placed: &self.workers_placed,
            additional_action_space_enabled: &self.additional_action_space_enabled,
            finished: &self.finished,
        }
    }

    /// Open or close every player's count of work-phase building resources.
    /// Closing keeps the total until the next round starts.
    pub(crate) fn count_work_phase_building_gains(&mut self, counting: bool) {
        for player in &mut self.players {
            player.supply.work_phase_building_gains.counting = counting;
        }
    }

    /// Read-only lookup for a player's V07 `CardStorageState`.
    pub fn card_storage(
        &self,
        player: usize,
        card_id: &str,
    ) -> Option<&crate::card_storage::CardStorageState> {
        self.card_storage
            .get(&player)
            .and_then(|cards| cards.get(card_id))
    }

    /// Mutable lookup for a player's V07 `CardStorageState`, inserting a default
    /// entry if absent. Call [`Self::prune_empty_card_storage`] after mutations
    /// that may empty the state.
    pub fn card_storage_mut(
        &mut self,
        player: usize,
        card_id: &str,
    ) -> &mut crate::card_storage::CardStorageState {
        self.card_storage
            .entry(player)
            .or_default()
            .entry(card_id.to_owned())
            .or_default()
    }

    /// Remove an empty `CardStorageState` entry (only when `is_empty_for_pruning`
    /// is true, preserving latched `empty_trigger_fired` flags; §4.2).
    pub fn prune_empty_card_storage(&mut self, player: usize, card_id: &str) {
        if let Some(cards) = self.card_storage.get_mut(&player) {
            if cards
                .get(card_id)
                .is_some_and(crate::card_storage::CardStorageState::is_empty_for_pruning)
            {
                cards.remove(card_id);
            }
            if cards.is_empty() {
                self.card_storage.remove(&player);
            }
        }
    }

    /// Sum of non-resource tokens of `kind` currently stored across all cards
    /// owned by `player` (e.g., total `CardTokenKind::Fence` held on cards).
    pub fn total_card_tokens(
        &self,
        player: usize,
        kind: crate::card_storage::CardTokenKind,
    ) -> usize {
        self.card_storage
            .get(&player)
            .map(|cards| {
                cards
                    .values()
                    .map(|state| state.token_count(kind) as usize)
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Count `good` in the personal supply plus every card-storage container
    /// owned by `player` (bag, irretrievable bank, LIFO stack, unique types,
    /// and heterogeneous pairs). D107 釣鐘鋳造師 uses this for 「レンガ全て」.
    pub fn count_owned_good_including_card_storage(
        &self,
        player: usize,
        good: crate::model::Good,
    ) -> u32 {
        use crate::card_storage::CardStorageItem;
        let mut total = self
            .players
            .get(player)
            .map(|p| p.supply.get(good))
            .unwrap_or(0);
        if let Some(cards) = self.card_storage.get(&player) {
            for state in cards.values() {
                total = total.saturating_add(state.bag_count(good));
                total = total.saturating_add(state.bank_count(good));
                total = total.saturating_add(
                    state
                        .stack
                        .iter()
                        .filter(|item| matches!(item, CardStorageItem::Good(g) if *g == good))
                        .count() as u32,
                );
                total = total.saturating_add(u32::from(
                    state.unique_types.contains(&CardStorageItem::Good(good)),
                ));
                total = total.saturating_add(
                    state
                        .pairs
                        .iter()
                        .map(|(a, b)| u32::from(*a == good) + u32::from(*b == good))
                        .sum::<u32>(),
                );
            }
        }
        total
    }

    /// Discard every `good` from the personal supply and every card-storage
    /// container owned by `player`, returning the total discarded count.
    pub fn discard_all_owned_good_including_card_storage(
        &mut self,
        player: usize,
        good: crate::model::Good,
    ) -> u32 {
        use crate::card_storage::CardStorageItem;
        let mut discarded: u32 = 0;
        if let Some(p) = self.players.get_mut(player) {
            let amount = p.supply.get(good);
            if amount > 0 {
                let _ = p.supply.pay(good, amount);
                discarded = discarded.saturating_add(amount);
            }
        }
        let remove_player = if let Some(cards) = self.card_storage.get_mut(&player) {
            for state in cards.values_mut() {
                discarded = discarded.saturating_add(state.take_all_bag(good));
                let bank = state.bank_count(good);
                if bank > 0 {
                    let _ = state.discard_from_bank(good, bank);
                    discarded = discarded.saturating_add(bank);
                }
                let before_stack = state.stack.len();
                state
                    .stack
                    .retain(|item| *item != CardStorageItem::Good(good));
                discarded = discarded
                    .saturating_add((before_stack.saturating_sub(state.stack.len())) as u32);
                if state.unique_types.remove(&CardStorageItem::Good(good)) {
                    discarded = discarded.saturating_add(1);
                }
                let pair_hits = state
                    .pairs
                    .iter()
                    .map(|(a, b)| u32::from(*a == good) + u32::from(*b == good))
                    .sum::<u32>();
                state.pairs.retain(|(a, b)| *a != good && *b != good);
                discarded = discarded.saturating_add(pair_hits);
            }
            cards.retain(|_, state| !state.is_empty_for_pruning());
            cards.is_empty()
        } else {
            false
        };
        if remove_player {
            self.card_storage.remove(&player);
        }
        discarded
    }
}

impl PublicState {
    /// Compute the set of available action spaces for this public state.
    /// Used by both `Game::validate` (full validation) and
    /// `crate::validation::check_incremental` (incremental validation)
    /// to ensure the same availability logic is applied consistently.
    pub(crate) fn available_spaces(
        &self,
        players: usize,
        additional_action_space_enabled: bool,
        card_set_enabled: bool,
    ) -> BTreeSet<Space> {
        let mut available: BTreeSet<_> = Space::regular_for(players).into_iter().collect();
        if card_set_enabled {
            available.insert(Space::Lessons);
            if players >= 3 {
                available.insert(Space::ExtraLessons);
                available.insert(Space::HardworkingMan);
            }
        }
        available.extend(self.revealed.iter().copied().map(Space::from));
        // B023 最終章 lets its owner use round 14's action space before it is
        // revealed; Game::available_spaces exposes that early option, so
        // structural validation must accept the same use by an owner.
        if card_set_enabled
            && self.round < 14
            && self
                .players
                .iter()
                .any(|player| player.played_cards.iter().any(|id| id == "B023"))
        {
            available.insert(Space::FarmRedevelopment);
        }
        available.extend(self.card_action_spaces.registered_spaces());
        // This is the structural board used by validation, not the active
        // player's placement menu (Game::available_spaces).
        if card_set_enabled && crate::card_action_space_ops::a162_is_in_play(self) {
            available.insert(Space::ForestClayGap);
        }
        if card_set_enabled
            && crate::d023_pioneering_spirit_ops::structural_space_available(
                &self.players,
                self.round,
            )
        {
            available.insert(Space::PioneeringSpirit);
        }
        if additional_action_space_enabled {
            available.extend(Space::extra_for(players));
        }
        available
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RngStreams {
    pub round: ChaCha8Rng,
    pub ai: ChaCha8Rng,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub config: Config,
    pub public: PublicState,
    #[serde(default, skip_serializing_if = "TurnFlowState::is_empty")]
    pub turn_flow: TurnFlowState,
    /// Private: never expose these to policies.
    pub hidden_round_deck: Vec<RoundCard>,
    pub rng: RngStreams,
    pub delayed_well: BTreeMap<u8, Vec<usize>>,
    /// The public mirror of `delayed_well` lives in
    /// [`PublicState::well_food_schedule`] (Layer-0 aggregation): one single
    /// canonical copy instead of separate `Game` and `Observation` mirrors.
    #[serde(
        default,
        serialize_with = "serialize_arc",
        deserialize_with = "deserialize_arc"
    )]
    pub card_set: Arc<IndexedCardSet>,
    #[serde(default)]
    pub cards: CardState,
    pub log: GameLog,
    /// Search-only fast path. When false, `apply`/`apply_free` skip state
    /// hashing and event logging for hypothetical MCTS positions. It is never
    /// serialized and defaults to true, so committed games, saves and replays
    /// always keep a complete, hash-checked event log.
    #[serde(skip, default = "record_events_by_default")]
    pub record_events: bool,
    /// Pending decision awaiting player resolution (Interrupt phase).
    /// Included in state_hash for save/restore/resume integrity.
    #[serde(default)]
    pub pending: Option<PendingDecision>,
    /// Event chain budget: max effect resolutions per action (default 64).
    /// Replenished at the start of every committed action, so it bounds a
    /// single effect chain (loop guard) rather than the whole game.
    #[serde(default = "default_event_budget")]
    pub event_budget: u32,
    /// Declared per-card use limits (card ID -> max resolutions per period).
    /// A card absent from this map has no per-period limit. Kept in `Game` so
    /// the limit is data, not a magic constant at the call site: an empty map
    /// is skipped when serializing, so existing v5 saves stay byte-identical.
    /// (The per-round use *counts* are public state and live in
    /// [`PublicState::card_uses`]; this map is immutable derived data and
    /// never changes during play.)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_use_limits: BTreeMap<String, u32>,
    /// Next decision ID for PendingDecision.
    #[serde(default)]
    pub next_decision_id: u64,
    /// Number of free actions executed in the current turn (V10 loop guard).
    /// Reset when a work action commits or a new round starts; skipped when 0
    /// so existing v5 saves stay byte-identical.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub free_actions_this_turn: u16,
    /// Per-turn use counts for AnytimeFrequency::OncePerTurn cards:
    /// (player, card_id) -> uses. Reset on turn/round advance and skipped
    /// when empty so existing v5 saves stay byte-identical.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_uses_turn: BTreeMap<(usize, String), u32>,
    /// Optional harvest-phase decision offers queued for the next matching
    /// `HarvestSubStage` (Issue #871). Skipped when empty so v5 saves stay
    /// byte-identical and `PublicStateHashMaterialV5` is unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queued_harvest_offers: Vec<crate::harvest_window_and_adjacency::QueuedHarvestOffer>,
    /// Player index granted an immediate consecutive worker turn (e.g. C093/C130).
    /// Skipped when None for `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immediate_extra_worker_player: Option<usize>,
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

/// Only carried by a child decision inside a chosen order. Its normal
/// PostWork continuation still points past the whole simultaneous group.
#[derive(Serialize, Deserialize)]
pub(super) struct OrderedEffects {
    card_owner: usize,
    phase: crate::card_events::TriggerPhase,
    trigger_data: crate::card_events::PhaseTriggerData,
    effects: Vec<crate::card_events::TriggerableEffect>,
}

/// Maximum effect resolutions inside one action's effect chain (loop guard).
pub const DEFAULT_EVENT_BUDGET: u32 = 64;

pub fn default_event_budget() -> u32 {
    DEFAULT_EVENT_BUDGET
}

fn record_events_by_default() -> bool {
    true
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub player: Option<usize>,
    pub kind: String,
    pub payload: serde_json::Value,
    pub before: String,
    pub after: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameLog {
    pub log_version: u32,
    pub engine_version: String,
    pub rules_version: String,
    pub config: Config,
    pub start_player: usize,
    /// None is the historical game-seed draw; Some fixes the pre-draft draw.
    #[serde(default)]
    pub initial_start_player_override: Option<usize>,
    pub initial_state_hash: String,
    #[serde(default)]
    pub initial_public_state: Option<PublicState>,
    pub round_seed: u64,
    pub action_seed: u64,
    #[serde(
        default,
        serialize_with = "serialize_arc",
        deserialize_with = "deserialize_arc"
    )]
    pub card_set: Arc<IndexedCardSet>,
    /// Explicit starting hands for a draft-seeded game (#104). `None` means the
    /// engine dealt from `config.seed`. Stored so save/load and replay rebuild
    /// the exact initial card state instead of re-dealing randomly.
    #[serde(default)]
    pub initial_hands: Option<Vec<Vec<String>>>,
    pub events: Vec<Event>,
    /// Step 3 bookkeeping integrity, stamped when the save is written and
    /// verified on load. Absent in pre-Step3 (v5) saves, which is why it is
    /// optional: old saves keep loading, new saves cannot have their
    /// PendingDecision / use ledger / event budget silently tampered with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity_hash: Option<String>,
}
/// The observer-side projection of Layer 0 plus the viewer's private hand.
/// `public` carries the complete canonical [`PublicState`] — including the
/// well-food schedule and per-card use ledger, which used to be duplicated as
/// separate `Observation` mirrors (Layer-0 aggregation removed those
/// duplicates). Per-card use limits are not projected: they derive from
/// `card_definitions` (`CardDefinition::use_limit`), exactly as
/// `Game::from_card_state` and the MCTS reconstruction derive them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub player_id: usize,
    pub public: PublicState,
    /// Only this viewer's own cards. Neither opponent hands nor undealt IDs appear.
    pub hand: Vec<String>,
    pub hand_counts: Vec<usize>,
    /// Ordered discard IDs are visible only to the seat that discarded them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_discarded: Vec<String>,
    /// Public discard counts by seat; omitted when no cards have been discarded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discard_counts: Vec<usize>,
    /// The implemented card vocabulary is public; its randomized locations are not.
    pub card_definitions: Vec<CardDefinition>,
}

#[derive(Clone, Copy)]
pub(super) enum RoomEventSource<'a> {
    Live,
    Preview,
    GrainSequenceBeforeHarvest,
    PostWorkBeforeHarvest(Space),
    Replay {
        recorded: Option<&'a crate::room_renovation_events::RoomConstructionEvent>,
        expected_after: &'a str,
    },
}

impl Game {
    pub fn new(config: Config) -> Self {
        Self::with_cards(config, CardSet::default()).expect("default cardless setup")
    }
    pub fn with_cards(config: Config, card_set: CardSet) -> Result<Self, String> {
        if !(2..=4).contains(&config.players) {
            return Err("players must be 2..=4".into());
        }
        // Player-count projection happens exactly once, here at the game
        // entry point: every game owns a set already projected for its
        // player count, and raw/unprojectable sets are rejected instead of
        // being treated as validated (PR #368 close verdict).
        let card_set = card_set.projected_for_players(config.players)?;
        card_set.validate(config.players)?;
        let cards = CardState::deal(&card_set, config.seed, config.players);
        // A seed-based random deal is the non-draft random hand (D085
        // threshold 6; BGA bug #195340).
        Self::from_card_state(
            config,
            Arc::new(IndexedCardSet::new(card_set)),
            cards,
            None,
            None,
            false,
        )
    }
    /// Start a game from explicit, already-drafted hands instead of the random
    /// [`CardState::deal`]. This is the M11 draft-to-game bridge (#104): only
    /// the private card state is seeded here, and the caller must have obtained
    /// the hands from a completed draft. The draft's observation history stays
    /// with the draft session, not with the game.
    pub fn with_cards_and_hands(
        config: Config,
        card_set: impl Into<CardSet>,
        hands: Vec<Vec<String>>,
    ) -> Result<Self, String> {
        let card_set: CardSet = card_set.into();
        if !(2..=4).contains(&config.players) {
            return Err("players must be 2..=4".into());
        }
        // Projection happens exactly once at this game entry point, matching
        // Game::with_cards (PR #368 close verdict).
        let card_set = card_set.projected_for_players(config.players)?;
        card_set.validate(config.players)?;
        if hands.len() != config.players {
            return Err("explicit hands must match the player count".into());
        }
        let cards = CardState::from_hands(&card_set, &hands)?;
        // Explicit hands are drafted hands, so the draft-variant reading
        // (D085 threshold 7) applies unless the draft bridge overrides it
        // for a non-draft selection mode (`Deal7`, see
        // `draft_game::start_game_from_draft`).
        Self::from_card_state(
            config,
            Arc::new(IndexedCardSet::new(card_set)),
            cards,
            Some(hands),
            None,
            true,
        )
    }
    /// Reuse a start player selected and announced *before* drafting. The
    /// round deck keeps its own game seed and independent shuffle stream.
    pub fn with_cards_and_hands_with_start_player(
        config: Config,
        card_set: impl Into<CardSet>,
        hands: Vec<Vec<String>>,
        start_player: usize,
    ) -> Result<Self, String> {
        let card_set: CardSet = card_set.into();
        if !(2..=4).contains(&config.players) || start_player >= config.players {
            return Err("invalid drafted start player or player count".into());
        }
        // Projection happens exactly once at this game entry point, matching
        // Game::with_cards (PR #368 close verdict).
        let card_set = card_set.projected_for_players(config.players)?;
        card_set.validate(config.players)?;
        if hands.len() != config.players {
            return Err("explicit hands must match the player count".into());
        }
        let cards = CardState::from_hands(&card_set, &hands)?;
        // Explicit hands are drafted hands (see `with_cards_and_hands`).
        Self::from_card_state(
            config,
            Arc::new(IndexedCardSet::new(card_set)),
            cards,
            Some(hands),
            Some(start_player),
            true,
        )
    }

    /// Replace this game's immutable card set with a newly indexed [`CardSet`],
    /// returning the previous `Arc<IndexedCardSet>`.
    ///
    /// Intended for scoped temporary overrides (e.g. materialized choice effects)
    /// and test fixtures: this skips `projected_for_players` / `validate` and
    /// does not mutate `self.log.card_set` or `self.card_use_limits`.
    pub fn replace_card_set(&mut self, card_set: CardSet) -> Arc<IndexedCardSet> {
        std::mem::replace(&mut self.card_set, Arc::new(IndexedCardSet::new(card_set)))
    }

    fn from_card_state(
        config: Config,
        card_set: Arc<IndexedCardSet>,
        cards: CardState,
        initial_hands: Option<Vec<Vec<String>>>,
        initial_start_player_override: Option<usize>,
        draft_variant_enabled: bool,
    ) -> Result<Self, String> {
        let round_seed = config.seed ^ 0x38DB_3BE3_DF45_3FAF;
        let action_seed = config.seed ^ 0x6A09_E667_F3BC_C909;
        let mut rng = RngStreams {
            round: ChaCha8Rng::seed_from_u64(round_seed),
            ai: ChaCha8Rng::seed_from_u64(action_seed),
        };
        // Keep the game RNG stream stable even when a draft already selected
        // the first seat with its separate, domain-separated draw.
        let drawn_start_player = rng.round.gen_range(0..config.players);
        let start_player = initial_start_player_override.unwrap_or(drawn_start_player);
        if start_player >= config.players {
            return Err("drafted start player out of range".into());
        }
        let mut deck = Vec::new();
        for stage in 1..=6 {
            let mut cards = RoundCard::ALL
                .iter()
                .copied()
                .filter(|c| c.stage() == stage)
                .collect::<Vec<_>>();
            cards.shuffle(&mut rng.round);
            deck.extend(cards);
        }
        deck.reverse();
        let players = (0..config.players)
            .map(|id| Player::new(id, if id == start_player { 2 } else { 3 }))
            .collect();
        let public = PublicState {
            round: 0,
            active_player: start_player,
            start_player,
            used: BTreeSet::new(),
            used_by_player: Vec::new(),
            revealed: vec![],
            accumulations: BTreeMap::new(),
            animal_accumulations: BTreeMap::new(),
            space_occupants: BTreeMap::new(),
            space_occupant_owner: BTreeMap::new(),
            c129_urgent_wish_first_worker: None,
            first_non_accum_space_used: None,
            players,
            improvement_market: Improvement::ALL.to_vec(),
            work_quota: vec![2; config.players],
            workers_placed: vec![0; config.players],
            temporary_workers: BTreeMap::new(),
            consecutive_bonus_remaining: Vec::new(),
            a094_followup_stage: Vec::new(),
            additional_action_space_enabled: config.additional_action_space_enabled,
            draft_variant_enabled,
            finished: false,
            well_food_schedule: BTreeMap::new(),
            card_uses: BTreeMap::new(),
            card_uses_game: BTreeMap::new(),
            card_accumulations: BTreeMap::new(),
            returning_home: Default::default(),
            card_storage: BTreeMap::new(),
            round_placement_history: crate::worker_relocation::RoundPlacementHistory::default(),
            card_stacks: CardStackRegistry::new(),
            space_extra_goods: BTreeMap::new(),
            space_occupancy_ledger: crate::worker_placement_ops::SpaceOccupancyLedger::new(),
            reaction_execution_guard: ReactionExecutionGuard::default(),
            card_action_spaces: crate::card_action_space_ops::CardActionSpaceRegistry::default(),
        };
        let log = GameLog {
            log_version: LOG_VERSION,
            engine_version: ENGINE_VERSION.into(),
            rules_version: RULES_VERSION.into(),
            config: config.clone(),
            start_player,
            initial_start_player_override,
            initial_state_hash: String::new(),
            initial_public_state: None,
            round_seed,
            action_seed,
            card_set: card_set.clone(),
            initial_hands: initial_hands.clone(),
            events: vec![],
            integrity_hash: None,
        };
        let mut result = Self {
            config,
            public,
            hidden_round_deck: deck,
            turn_flow: TurnFlowState::default(),
            rng,
            delayed_well: BTreeMap::new(),
            card_set,
            cards,
            log,
            record_events: true,
            pending: None,
            event_budget: default_event_budget(),
            card_use_limits: Default::default(),
            next_decision_id: 0,
            free_actions_this_turn: 0,
            card_uses_turn: BTreeMap::new(),
            queued_harvest_offers: Vec::new(),
            immediate_extra_worker_player: None,
        };
        // Per-card use limits are card data (`CardDefinition::use_limit`), so
        // the engine reads them from the set instead of a hard-coded table.
        result.card_use_limits = result
            .card_set
            .definitions
            .iter()
            .filter_map(|card| card.use_limit.map(|limit| (card.id.clone(), limit)))
            .collect();
        result.start_round()?;
        result.log.initial_state_hash = result.state_hash();
        result.log.initial_public_state = Some(result.public.clone());
        Ok(result)
    }
    /// Project public state for one seat. E096's round-one reservation and
    /// offered marker describe a still-private hand card, not a played
    /// card. Keep them in canonical state for deterministic continuation and
    /// replay, but do not expose them to other players.
    pub(crate) fn public_for_player(&self, player_id: usize) -> PublicState {
        let mut public = self.public.clone();
        public.card_uses.retain(|key, _| {
            key.strip_prefix("E096:work_start_offer:")
                .is_none_or(|seat| seat.parse::<usize>().ok() == Some(player_id))
        });
        for (seat, player) in public.players.iter_mut().enumerate() {
            if seat == player_id {
                continue;
            }
            if let Some(entries) = player.round_space_deliveries.get_mut(&1) {
                let original_len = entries.len();
                entries.retain(|entry| entry.card_id != "E096");
                if original_len != entries.len() && entries.is_empty() {
                    player.round_space_deliveries.remove(&1);
                }
            }
        }
        public
    }

    pub fn observation(&self, player_id: usize) -> Result<Observation, String> {
        if player_id >= self.public.players.len() {
            return Err("invalid player".into());
        }
        Ok(Observation {
            player_id,
            public: self.public_for_player(player_id),
            hand: self.cards.hands[player_id].clone(),
            hand_counts: self.cards.hands.iter().map(Vec::len).collect(),
            own_discarded: self.cards.discarded_for(player_id).to_vec(),
            discard_counts: self.cards.discard_counts(),
            card_definitions: self.card_set.definitions.clone(),
        })
    }

    /// Build an identical [`Observation`] while reusing a cached `Vec<CardDefinition>`
    /// when `self.card_set` points to the exact same `Arc<IndexedCardSet>` allocation.
    /// Call [`Self::recycle_observation_definitions`] after reading the observation
    /// so subsequent search plies avoid deep-cloning every card definition.
    pub(crate) fn observation_cached(
        &self,
        player_id: usize,
        cache: &mut Option<(Arc<IndexedCardSet>, Vec<CardDefinition>)>,
    ) -> Result<Observation, String> {
        if player_id >= self.public.players.len() {
            return Err("invalid player".into());
        }
        let card_definitions = match cache.take() {
            Some((cached_set, defs)) if Arc::ptr_eq(&cached_set, &self.card_set) => defs,
            _ => self.card_set.definitions.clone(),
        };
        Ok(Observation {
            player_id,
            public: self.public_for_player(player_id),
            hand: self.cards.hands[player_id].clone(),
            hand_counts: self.cards.hands.iter().map(Vec::len).collect(),
            own_discarded: self.cards.discarded_for(player_id).to_vec(),
            discard_counts: self.cards.discard_counts(),
            card_definitions,
        })
    }

    /// Return `obs.card_definitions` to `cache` for reuse on the next ply.
    pub(crate) fn recycle_observation_definitions(
        &self,
        obs: Observation,
        cache: &mut Option<(Arc<IndexedCardSet>, Vec<CardDefinition>)>,
    ) {
        debug_assert_eq!(obs.card_definitions, self.card_set.definitions);
        *cache = Some((Arc::clone(&self.card_set), obs.card_definitions));
    }

    /// Count how many of `player`'s family members are currently occupying an
    /// accumulation space in the active work phase (used by `before_bake_bread`
    /// cards such as B067 手押し台車).
    pub fn count_player_workers_on_accumulation_spaces(&self, player: usize) -> u32 {
        let players = self.config.players;
        let cards_enabled = self.card_set.enabled();
        self.public
            .space_occupant_owner
            .iter()
            .filter(|(&space, &owner)| {
                owner == player && space.is_accumulation_space(players, cards_enabled)
            })
            .count() as u32
    }

    pub fn state_hash(&self) -> String {
        // Event log is intentionally omitted; this is the full game state, including hidden cards and RNG.
        // LOG_VERSION=5 compatibility: the hash tuple MUST stay identical to the
        // v5 format (7 fields, tests/fixtures/v5/*). New bookkeeping fields
        // (well_food_schedule, pending, event_budget, card_uses, card_uses_game,
        // card_accumulations, next_decision_id) are serialized into saves via
        // serde defaults, but are deliberately EXCLUDED from the hash so legacy
        // v5 fixtures keep verifying.
        // well_food_schedule, card_uses, and card_accumulations are Layer-0 public state and are
        // serialized into saves inside `public`; for the hash the public state
        // is projected onto its v5 field set (`hash_material_v5`), so hash
        // VALUES stay identical to the pre-aggregation format. Pending
        // decisions are excluded from the hash; their integrity is enforced by
        // PendingDecision::state_hash_before checks in the resume path, and the
        // aggregated fields by `integrity_hash` below.
        let mut hasher = Sha256Writer::new();
        hasher.write_raw(b"[");
        serde_json::to_writer(&mut hasher, &self.config).expect("state serialization");
        hasher.write_raw(b",");
        serde_json::to_writer(&mut hasher, &self.public.hash_material_v5())
            .expect("state serialization");
        hasher.write_raw(b",");
        serde_json::to_writer(&mut hasher, &self.hidden_round_deck).expect("state serialization");
        hasher.write_raw(b",");
        serde_json::to_writer(&mut hasher, &self.rng).expect("state serialization");
        hasher.write_raw(b",");
        serde_json::to_writer(&mut hasher, &self.delayed_well).expect("state serialization");
        hasher.write_raw(b",");
        with_cached_card_set_json(&self.card_set, |bytes| hasher.write_raw(bytes));
        hasher.write_raw(b",");
        serde_json::to_writer(&mut hasher, &self.cards).expect("state serialization");
        hasher.write_raw(b"]");
        // Replay compares state_hash at event boundaries. Every integrity_hash
        // tuple starts with it, so saves cover the same windows exactly once.
        // Empty windows add no bytes to the original v5 input.
        if !self.turn_flow.is_empty() {
            hasher.write_raw(b"\0turn_flow\0");
            let tf = self.turn_flow.canonical_digest_json().expect("turn flow");
            hasher.write_raw(tf.as_bytes());
        }
        hasher.finalize_hex()
    }

    /// Full integrity hash covering the whole `Game`, including the Step 3
    /// bookkeeping fields (`well_food_schedule`, `pending`, `event_budget`,
    /// `card_uses`, `card_uses_game`, `card_accumulations`, `next_decision_id`)
    /// that `state_hash` deliberately omits for LOG_VERSION=5 compatibility.
    ///
    /// Use this for save/restore/resume integrity checks on NEW saves:
    /// `state_hash` keeps the v5 replay contract, while `integrity_hash` proves
    /// that an interrupted PendingDecision survives a save/load round-trip
    /// byte-for-byte (Issue #266 acceptance: "PendingDecision save/restore/resume
    /// with a consistent state hash").
    ///
    /// `card_accumulations` is included only when non-empty (PR #371 backward
    /// compatibility): empty ledger uses the 8-element tuple, non-empty ledger
    /// uses the 9-element tuple and any tampering is detected. The round-space
    /// delivery schedule (`Player::round_space_deliveries`, the
    /// `place_on_round_spaces` cards A019/A044/A047/B020/B045/D043) follows the same
    /// non-empty pattern: a game where every seat scheduled nothing keeps the
    /// 8-element tuple, and any non-empty schedule adds the per-seat material
    /// so a tampered future-round delivery is rejected on load. `card_uses_game`
    /// (once-per-game counters, PR #392) is always covered: it is public state
    /// whose integrity cannot be enforced by the v5-pinned `state_hash`.
    pub fn integrity_hash(&self) -> String {
        let state_hash = self.state_hash();
        self.integrity_hash_with_state_hash(&state_hash)
    }

    pub(crate) fn integrity_hash_with_state_hash(&self, state_hash: &str) -> String {
        // Backward compatibility: when card_accumulations is empty, compute hash
        // from the shorter tuple. All v5 fixtures stamp `integrity_hash: null`,
        // so the check is skipped for them and they keep loading unchanged.
        // Round-space deliveries follow the same non-empty rule, so a save
        // from before any delivery scheduling keeps its exact hash.
        // card_stacks follows the same non-empty-tuple pattern as
        // card_accumulations and round-space deliveries.
        // space_extra_goods follows the same non-empty-tuple pattern.
        let data = match (
            self.public.card_accumulations.is_empty(),
            self.any_deliveries_scheduled(),
            self.public.card_stacks.is_empty(),
            self.public.space_extra_goods.is_empty(),
        ) {
            // Nothing scheduled anywhere: the historical 8-element tuple.
            (true, false, true, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Round-space deliveries only: the ledger gains the per-seat
            // schedule material.
            (true, true, true, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.round_space_delivery_material(),
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // card_accumulations only: the PR #371 tuple, unchanged.
            (false, false, true, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // card_stacks only: new tuple with card_stacks.
            (true, false, false, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_stacks,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // space_extra_goods only: new tuple with space_extra_goods.
            (true, false, true, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Both accumulations and stacks (no deliveries, no space_extra_goods): both ledgers.
            (false, false, false, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.public.card_stacks,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Accumulations and space_extra_goods (no deliveries, no stacks).
            (false, false, true, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Stacks and space_extra_goods (no accumulations, no deliveries).
            (true, false, false, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_stacks,
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Deliveries and stacks (no accumulations, no space_extra_goods).
            (true, true, false, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.round_space_delivery_material(),
                &self.public.card_stacks,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Accumulations and deliveries (no stacks, no space_extra_goods).
            (false, true, true, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.round_space_delivery_material(),
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Deliveries and space_extra_goods (no accumulations, no stacks).
            (true, true, true, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.round_space_delivery_material(),
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // All three ledgers (accumulations, deliveries, stacks) but no space_extra_goods.
            (false, true, false, true) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.round_space_delivery_material(),
                &self.public.card_stacks,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Accumulations, deliveries, space_extra_goods (no stacks).
            (false, true, true, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.round_space_delivery_material(),
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Accumulations, stacks, space_extra_goods (no deliveries).
            (false, false, false, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.public.card_stacks,
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // Deliveries, stacks, space_extra_goods (no accumulations).
            (true, true, false, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.round_space_delivery_material(),
                &self.public.card_stacks,
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
            // All four ledgers in use: accumulations, deliveries, stacks, space_extra_goods.
            (false, true, false, false) => serde_json::to_vec(&(
                state_hash,
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.round_space_delivery_material(),
                &self.public.card_stacks,
                &self.public.space_extra_goods,
                &self.card_use_limits,
                self.next_decision_id,
            )),
        }
        .expect("integrity serialization");
        let mut combined = data;
        if !self.public.card_storage.is_empty() {
            let storage_bytes =
                serde_json::to_vec(&self.public.card_storage).expect("card_storage serialization");
            combined.extend_from_slice(&storage_bytes);
        }
        // An unused reserve retains the exact historical v5 digest.
        if self
            .public
            .players
            .iter()
            .any(|player| player.fences_paid != 0)
        {
            let spending = self
                .public
                .players
                .iter()
                .map(|p| p.fences_paid)
                .collect::<Vec<_>>();
            combined.extend_from_slice(
                &serde_json::to_vec(&("fence_reserve_spent", spending))
                    .expect("fence reserve serialization"),
            );
        }
        // placement.newborn@1: bind the per-placement newborn attribution
        // (A035 水泳教室's contract) whenever it is non-empty, so a save that
        // carries attribution cannot be edited without recomputing the stamp.
        // A game without attribution keeps the historical digest exactly (the
        // same non-empty pattern `card_storage` established).
        if self
            .public
            .returning_home
            .placements
            .iter()
            .any(|rec| rec.newborns_created != 0)
        {
            let attribution = self
                .public
                .returning_home
                .placements
                .iter()
                .map(|rec| rec.newborns_created)
                .collect::<Vec<_>>();
            combined.extend_from_slice(
                &serde_json::to_vec(&("placement_newborns", attribution))
                    .expect("placement newborn attribution serialization"),
            );
        }
        format!("{:x}", Sha256::digest(&combined))
    }

    /// Whether any seat has a non-empty `round_space_deliveries` schedule
    /// (the `integrity_hash` inclusion switch for that field).
    fn any_deliveries_scheduled(&self) -> bool {
        self.public
            .players
            .iter()
            .any(|player| !player.round_space_deliveries.is_empty())
    }

    /// Every seat's round-space delivery schedule, in seat order: the
    /// `integrity_hash` material that makes a tampered future-round
    /// delivery detectable on load (the non-empty-tuple pattern
    /// `card_accumulations` established).
    fn round_space_delivery_material(&self) -> Vec<&BTreeMap<u8, Vec<RoundSpaceDelivery>>> {
        self.public
            .players
            .iter()
            .map(|player| &player.round_space_deliveries)
            .collect()
    }

    // One bank-funded building material repeated at every target. Compare
    // just these automatic schedules, not field tiles, optional actions or
    // markers from unrelated sources. The lookup uses the saved definitions,
    // so an old set without the effect keeps its old interpretation.
    fn recurring_round_materials(&self) -> Vec<(usize, u8, &RoundSpaceDelivery)> {
        use crate::cards::CardEffect;
        use crate::on_play_immediate_ops::is_building_resource;

        let recurring = |card_id: &str| {
            self.card_set.definition(card_id).is_some_and(|card| {
                card.effects.iter().any(|effect| match effect {
                    CardEffect::OnPlayPlaceOnRoundSpaces {
                        action: None,
                        from_supply: false,
                        payloads,
                        ..
                    } => matches!(payloads.as_slice(),
                        [RoundSpacePayload::Good { good, .. }] if is_building_resource(*good)),
                    _ => false,
                })
            })
        };
        let mut entries = Vec::new();
        for (seat, player) in self.public.players.iter().enumerate() {
            for (&round, deliveries) in &player.round_space_deliveries {
                for entry in deliveries {
                    if recurring(&entry.card_id) {
                        entries.push((seat, round, entry));
                    }
                }
            }
        }
        entries
    }

    /// Stacking reservations earned by using a matching worker action space.
    /// Read their source from the saved definitions, just like the rule that
    /// produces the reservation. Leave unrelated legacy grants alone.
    fn worker_round_deliveries(&self) -> Vec<(usize, u8, &RoundSpaceDelivery)> {
        use crate::cards::CardEffect;

        let mut entries = Vec::new();
        for (seat, player) in self.public.players.iter().enumerate() {
            for (&round, deliveries) in &player.round_space_deliveries {
                for entry in deliveries {
                    if entry.action.is_none()
                        && self
                            .card_set
                            .definition(&entry.card_id)
                            .is_some_and(|card| {
                                card.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. }
                                    )
                                })
                            })
                    {
                        entries.push((seat, round, entry));
                    }
                }
            }
        }
        entries
    }

    /// Create a lightweight clone for search (MCTS/PUCT).
    /// This avoids cloning the event log and shares the card definitions via Arc.
    /// The returned game has `record_events = false` and an empty event log.
    pub fn search_clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            public: self.public.clone(),
            hidden_round_deck: self.hidden_round_deck.clone(),
            turn_flow: self.turn_flow.clone(),
            rng: self.rng.clone(),
            delayed_well: self.delayed_well.clone(),
            card_set: self.card_set.clone(),
            cards: self.cards.clone(),
            log: GameLog {
                log_version: self.log.log_version,
                engine_version: self.log.engine_version.clone(),
                rules_version: self.log.rules_version.clone(),
                config: self.log.config.clone(),
                start_player: self.log.start_player,
                initial_start_player_override: self.log.initial_start_player_override,
                initial_state_hash: self.log.initial_state_hash.clone(),
                initial_public_state: self.log.initial_public_state.clone(),
                round_seed: self.log.round_seed,
                action_seed: self.log.action_seed,
                card_set: self.log.card_set.clone(), // Arc shared
                initial_hands: self.log.initial_hands.clone(),
                events: Vec::new(),
                integrity_hash: None,
            },
            record_events: false,
            pending: self.pending.clone(),
            event_budget: self.event_budget,
            card_use_limits: self.card_use_limits.clone(),
            next_decision_id: self.next_decision_id,
            free_actions_this_turn: self.free_actions_this_turn,
            card_uses_turn: self.card_uses_turn.clone(),
            queued_harvest_offers: self.queued_harvest_offers.clone(),
            immediate_extra_worker_player: self.immediate_extra_worker_player,
        }
    }
    /// Create a search-only position from pre-sampled components.
    /// Skips: start player draw, round deck shuffle, Player::new × N,
    /// start_round(), state_hash (full JSON+SHA256), log CardSet duplication.
    /// The caller MUST ensure the inputs form a valid game state;
    /// this constructor does NOT run validate().
    #[allow(clippy::too_many_arguments)] // pre-sampled parts mirror the Game field list
    pub fn search_from_parts(
        config: Config,
        public: PublicState,
        hidden_round_deck: Vec<RoundCard>,
        rng: RngStreams,
        delayed_well: BTreeMap<u8, Vec<usize>>,
        card_set: Arc<IndexedCardSet>,
        cards: CardState,
        pending: Option<PendingDecision>,
        event_budget: u32,
        card_use_limits: BTreeMap<String, u32>,
        next_decision_id: u64,
    ) -> Self {
        let start_player = public.start_player;
        let round_seed = config.seed ^ 0x38DB_3BE3_DF45_3FAF;
        let action_seed = config.seed ^ 0x6A09_E667_F3BC_C909;
        Self {
            config: config.clone(),
            public,
            hidden_round_deck,
            turn_flow: TurnFlowState::default(),
            rng,
            delayed_well,
            card_set: card_set.clone(),
            cards,
            log: GameLog {
                log_version: LOG_VERSION,
                engine_version: ENGINE_VERSION.into(),
                rules_version: RULES_VERSION.into(),
                config,
                start_player,
                initial_start_player_override: None,
                initial_state_hash: String::new(),
                initial_public_state: None,
                round_seed,
                action_seed,
                card_set: card_set.clone(), // Arc shared
                initial_hands: None,
                events: Vec::new(),
                integrity_hash: None,
            },
            record_events: false,
            pending,
            event_budget,
            card_use_limits,
            next_decision_id,
            free_actions_this_turn: 0,
            card_uses_turn: BTreeMap::new(),
            queued_harvest_offers: Vec::new(),
            immediate_extra_worker_player: None,
        }
    }
    /// Queues a harvest-phase decision offer for the next matching `HarvestSubStage`
    /// (Issue #871).
    pub fn enqueue_harvest_offer(
        &mut self,
        offer: crate::harvest_window_and_adjacency::QueuedHarvestOffer,
    ) {
        self.queued_harvest_offers.push(offer);
    }
    pub fn save_json(&self) -> Result<String, String> {
        // Stamp the Step 3 bookkeeping integrity into the log before writing,
        // so load_json can reject a tampered PendingDecision / use ledger /
        // event budget even though state_hash() predates those fields.
        let mut stamped = self.clone();
        stamped.log.integrity_hash = Some(self.integrity_hash());
        serde_json::to_string_pretty(&stamped).map_err(|e| e.to_string())
    }
    /// The same stamped save as [`Self::save_json`], kept as a JSON value so
    /// callers that embed the game in a larger payload do not have to parse the
    /// text back into a DOM.
    pub fn save_value(&self) -> Result<serde_json::Value, String> {
        let mut stamped = self.clone();
        stamped.log.integrity_hash = Some(self.integrity_hash());
        serde_json::to_value(&stamped).map_err(|e| e.to_string())
    }
    pub fn load_json(text: &str) -> Result<Self, String> {
        // Direct streaming deserialization without an intermediate `serde_json::Value` DOM.
        // Legacy top-level `well_food_schedule` / `card_uses` keys and presence of
        // `public.returning_home` are captured on the fly.
        let mut de = serde_json::Deserializer::from_str(text);
        let mut legacy_well_schedule: Option<serde_json::Value> = None;
        let mut legacy_card_uses: Option<serde_json::Value> = None;
        let mut public_has_returning_home = false;
        let result: Self = Self::deserialize(LoadJsonDeserializer {
            inner: &mut de,
            legacy_well_schedule: &mut legacy_well_schedule,
            legacy_card_uses: &mut legacy_card_uses,
            public_has_returning_home: &mut public_has_returning_home,
        })
        .map_err(|e| e.to_string())?;
        de.end().map_err(|e| e.to_string())?;
        Self::validate_loaded(
            result,
            legacy_well_schedule,
            legacy_card_uses,
            public_has_returning_home,
        )
    }
    /// Validate an already-parsed save value exactly as [`Self::load_json`]
    /// does, skipping the text serialization and re-parse of the game payload.
    pub fn load_value(value: &serde_json::Value) -> Result<Self, String> {
        let mut legacy_well_schedule: Option<serde_json::Value> = None;
        let mut legacy_card_uses: Option<serde_json::Value> = None;
        let mut public_has_returning_home = false;
        let result: Self = Self::deserialize(LoadJsonDeserializer {
            inner: value,
            legacy_well_schedule: &mut legacy_well_schedule,
            legacy_card_uses: &mut legacy_card_uses,
            public_has_returning_home: &mut public_has_returning_home,
        })
        .map_err(|e| e.to_string())?;
        Self::validate_loaded(
            result,
            legacy_well_schedule,
            legacy_card_uses,
            public_has_returning_home,
        )
    }
    fn validate_loaded(
        mut result: Self,
        legacy_well_schedule: Option<serde_json::Value>,
        legacy_card_uses: Option<serde_json::Value>,
        public_has_returning_home: bool,
    ) -> Result<Self, String> {
        if let Some(well_schedule) = legacy_well_schedule {
            if result.public.well_food_schedule.is_empty() {
                result.public.well_food_schedule =
                    serde_json::from_value(well_schedule).map_err(|e| e.to_string())?;
            }
        }
        if let Some(card_uses) = legacy_card_uses {
            if result.public.card_uses.is_empty() {
                result.public.card_uses =
                    serde_json::from_value(card_uses).map_err(|e| e.to_string())?;
            }
        }

        let omitted_home_ledger = !public_has_returning_home;
        result.validate()?;
        if result.log.log_version != LOG_VERSION
            || result.log.rules_version != RULES_VERSION
            || result.log.engine_version != ENGINE_VERSION
            || result.log.config != result.config
            || *result.log.card_set != *result.card_set
        {
            return Err("saved game metadata/version mismatch".into());
        }
        // Deduplicate `card_set` between `result` and `result.log`, and reuse
        // the same `Arc<IndexedCardSet>` for `initial`/`replayed`. Because
        // `result.validate()` already validated `result.card_set` for
        // `result.config.players`, `projected_for_players` is guaranteed to be
        // the identity transform, and sharing the `Arc` avoids deep-cloning the
        // card set while keeping `with_cached_card_set_json` pointer-hits across
        // `initial`, `replayed`, and `result`.
        result.log.card_set = Arc::clone(&result.card_set);
        let initial = match (
            result.log.initial_hands.clone(),
            result.log.initial_start_player_override,
        ) {
            (Some(hands), Some(starter)) => {
                if starter >= result.config.players {
                    return Err("invalid drafted start player or player count".into());
                }
                if hands.len() != result.config.players {
                    return Err("explicit hands must match the player count".into());
                }
                let cards = CardState::from_hands(&result.card_set, &hands)?;
                Game::from_card_state(
                    result.config.clone(),
                    Arc::clone(&result.card_set),
                    cards,
                    Some(hands),
                    Some(starter),
                    result.public.draft_variant_enabled,
                )?
            }
            (Some(hands), None) => {
                if hands.len() != result.config.players {
                    return Err("explicit hands must match the player count".into());
                }
                let cards = CardState::from_hands(&result.card_set, &hands)?;
                Game::from_card_state(
                    result.config.clone(),
                    Arc::clone(&result.card_set),
                    cards,
                    Some(hands),
                    None,
                    result.public.draft_variant_enabled,
                )?
            }
            (None, None) => {
                let cards =
                    CardState::deal(&result.card_set, result.config.seed, result.config.players);
                Game::from_card_state(
                    result.config.clone(),
                    Arc::clone(&result.card_set),
                    cards,
                    None,
                    None,
                    result.public.draft_variant_enabled,
                )?
            }
            (None, Some(_)) => return Err("start player override requires draft hands".into()),
        };
        let initial_state_hash = initial.state_hash();
        if result.log.start_player != initial.public.start_player
            || result.log.initial_state_hash != initial_state_hash
            || result.log.round_seed != initial.log.round_seed
            || result.log.action_seed != initial.log.action_seed
        {
            return Err("saved game initial state mismatch".into());
        }
        let snapshot = result
            .log
            .initial_public_state
            .as_ref()
            .ok_or("saved game initial state snapshot missing")?;
        if *snapshot != initial.public {
            return Err("saved game initial state snapshot mismatch".into());
        }
        // Check the complete event chain, rather than trusting only the
        // last event hash; otherwise earlier tampering could go unnoticed.
        // Reuse the already-constructed & validated `initial` game instead of
        // re-projecting, re-validating, and re-dealing the full card set.
        let mut replayed = initial;
        let expect_pause_at_end = result.pending.is_some();
        // Before #3628 a paid B003 play of C140 omitted the stored rule.
        // Reproduce that representation before later events freeze a Player
        // in WorkCompletion. Never edit the save or relax pending equality.
        let mut legacy_owner = result.public.players.iter().position(|p| {
            p.alternative_action_rules.is_empty() && p.played_cards.iter().any(|id| id == "C140")
        });
        let mut moonshine_seat = None;
        // Each boundary state hash is computed once: its `after` check and the
        // next event's `before` check share the same value.
        let mut boundary_hash = initial_state_hash;
        for index in 0..result.log.events.len() {
            if moonshine_seat.is_none() {
                moonshine_seat = legacy_owner.filter(|&seat| {
                    replayed.cards.hands.get(seat).is_some_and(|hand| {
                        hand.iter().any(|id| id == "B003") && hand.iter().any(|id| id == "C140")
                    })
                });
            }
            let event = &result.log.events[index];
            if event.before != boundary_hash {
                return Err("replay prestate hash mismatch".into());
            }
            replayed.apply_recorded_at_verified(&result.log.events, index, expect_pause_at_end)?;
            boundary_hash = replayed.state_hash();
            if boundary_hash != event.after {
                return Err("replay poststate hash mismatch".into());
            }
            if let Some(seat) = moonshine_seat {
                let owner = &mut replayed.public.players[seat];
                if !replayed.cards.hands[seat].iter().any(|id| id == "B003")
                    && owner.played_cards.iter().any(|id| id == "C140")
                {
                    owner
                        .alternative_action_rules
                        .retain(|r| r.card_id != "C140");
                    legacy_owner = None;
                    moonshine_seat = None;
                    boundary_hash = replayed.state_hash();
                }
            }
        }
        let result_state_hash = result.state_hash();
        if replayed.state_hash() != result_state_hash {
            return Err("saved game differs from logged action replay".into());
        }
        // A152 uses data outside the legacy V5 hash. The saved data must
        // reproduce normal play; a valid snapshot stamp alone is not enough.
        let is_home_choice = |game: &Game| {
            game.pending().is_some_and(|pending| {
                matches!(
                    pending.continuation,
                    crate::pending::Continuation::ReturningHome(_)
                        | crate::pending::Continuation::AfterWorkPhaseRooms
                )
            })
        };
        let home_continuation_differs = (is_home_choice(&result) || is_home_choice(&replayed))
            && result.pending != replayed.pending;
        let uses_night_school = result.config.players == 4
            && (0..result.public.players.len()).any(|owner| {
                crate::returning_home::night_school_cost(&result, owner).is_some()
                    || crate::returning_home::night_school_cost(&replayed, owner).is_some()
            });
        if uses_night_school
            && (result.public.returning_home != replayed.public.returning_home
                || result.pending != replayed.pending)
        {
            return Err(
                "saved Night-School Student state differs from logged action replay".into(),
            );
        }
        if home_continuation_differs {
            return Err("saved returning-home decision differs from logged action replay".into());
        }
        if (result
            .pending()
            .and_then(crate::pending::PendingDecision::asset_value_options)
            .is_some()
            || replayed
                .pending()
                .and_then(crate::pending::PendingDecision::asset_value_options)
                .is_some())
            && result.pending != replayed.pending
        {
            return Err("saved B082 purchase differs from logged action replay".into());
        }
        if replayed.public.c129_urgent_wish_first_worker
            != result.public.c129_urgent_wish_first_worker
        {
            return Err("saved game C129 placement order differs from logged action replay".into());
        }
        if (result
            .pending()
            .is_some_and(crate::pending::PendingDecision::is_d132_exemption_offer)
            || replayed
                .pending()
                .is_some_and(crate::pending::PendingDecision::is_d132_exemption_offer))
            && result.pending != replayed.pending
        {
            return Err("saved D132 offer differs from logged action replay".into());
        }
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, actual)| {
                saved.unused_space_food_exemptions != actual.unused_space_food_exemptions
            })
        {
            return Err("saved D132 exemption differs from logged action replay".into());
        }
        if (result
            .pending()
            .is_some_and(crate::pending::PendingDecision::is_c099_garden_designer_offer)
            || replayed
                .pending()
                .is_some_and(crate::pending::PendingDecision::is_c099_garden_designer_offer))
            && result.pending != replayed.pending
        {
            return Err("saved C099 offer differs from logged action replay".into());
        }
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, actual)| {
                saved.garden_designer_food_on_fields != actual.garden_designer_food_on_fields
            })
        {
            return Err("saved C099 garden food differs from logged action replay".into());
        }
        // Virtual card fields are not in the state hash. Restore only the
        // per-seat fields, including their rules and crops, that normal play
        // reproduced from the recorded actions.
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, actual)| saved.card_fields != actual.card_fields)
        {
            return Err("saved card fields differ from logged action replay".into());
        }
        // Reconstruct the owner of the retained turn from the B094 answer.
        // Older saves may omit placement history, which is not needed here.
        result.public.round_placement_history.retained_work_turn_for = replayed
            .public
            .round_placement_history
            .retained_work_turn_for;
        // Worker positions are omitted from the v5 hash. In sets where
        // positions determine whether a card can be played, check them against
        // the canonical replay, including the history used when workers move
        // or return. All-empty positions may be omitted from the saved JSON.
        let a162_played = [&result.public, &replayed.public]
            .into_iter()
            .any(crate::card_action_space_ops::a162_is_in_play);
        if result.card_set.requires_worker_positions() || a162_played {
            let saved = &result.public.used_by_player;
            let rebuilt = &replayed.public.used_by_player;
            let positions_match = saved == rebuilt
                || (used_by_player_is_empty(saved) && used_by_player_is_empty(rebuilt));
            if !positions_match
                || result.public.round_placement_history != replayed.public.round_placement_history
            {
                return Err("saved worker placements differ from logged action replay".into());
            }
        }
        // The legacy state hash omits the card space registry. Collector's
        // next reward depends on its persistent use count.
        let saved_spaces = &result.public.card_action_spaces;
        let replay_spaces = &replayed.public.card_action_spaces;
        if saved_spaces.get("C104") != replay_spaces.get("C104")
            || saved_spaces.space_for_card("C104") != replay_spaces.space_for_card("C104")
        {
            return Err("saved C104 space differs from logged action replay".into());
        }
        if a162_played
            && !crate::card_action_space_ops::a162_replay_state_matches(
                &result.public,
                &replayed.public,
            )
        {
            return Err("saved Forest Tallyman state differs from logged action replay".into());
        }
        use crate::cards::CardEffect;
        let effects = || {
            result
                .card_set
                .definitions
                .iter()
                .flat_map(|card| &card.effects)
        };
        // B140's work-phase receipt is not part of the legacy v5 hash,
        // but determines a later end-of-work food reward. A player can
        // learn B140 after placing goods in the same phase, so compare every
        // seat whenever this effect is available, not only current owners.
        if effects().any(|effect| {
            matches!(
                effect,
                CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { .. }
            )
        }) && result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, actual)| {
                saved.work_phase_farmyard_goods_placed != actual.work_phase_farmyard_goods_placed
            })
        {
            return Err(
                "saved B140 farmyard placement receipt differs from logged action replay".into(),
            );
        }
        let b124_cards: Vec<String> = result
            .card_set
            .definitions
            .iter()
            .filter(|card| {
                card.effects
                    .iter()
                    .any(|effect| matches!(effect, CardEffect::AfterFenceNewPastureGain { .. }))
            })
            .map(|card| card.id.clone())
            .collect();
        if b124_cards.iter().any(|card_id| {
            (0..result.public.players.len()).any(|seat| {
                let key = format!("{card_id}:once_per_work_phase:{seat}");
                result.public.card_uses.get(&key) != replayed.public.card_uses.get(&key)
            })
        }) {
            return Err("saved B124 work-phase cap differs from logged action replay".into());
        }
        let skimmer_enabled = effects().any(|effect| {
            matches!(
                effect,
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::SowFieldGoodsReduction { .. }
                }
            )
        });
        if skimmer_enabled
            && result
                .public
                .players
                .iter()
                .zip(&replayed.public.players)
                .any(|(saved, actual)| saved.sow_yield_delta != actual.sow_yield_delta)
        {
            return Err("saved sow yield differs from logged action replay".into());
        }
        let field_food_cost_enabled = effects().any(|effect| {
            matches!(
                effect,
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::FieldTileFoodCost(..)
                }
            )
        });
        if field_food_cost_enabled
            && result
                .public
                .players
                .iter()
                .zip(&replayed.public.players)
                .any(|(saved, actual)| {
                    saved.field_tile_food_cost_per_tile != actual.field_tile_food_cost_per_tile
                })
        {
            return Err("saved field tile food cost differs from logged action replay".into());
        }
        let animal_placement = |pending: &Option<crate::pending::PendingDecision>| {
            pending.as_ref().is_some_and(|p| {
                matches!(
                    &p.kind,
                    crate::pending::PendingKind::ChooseAnimalPlacement { .. }
                )
            })
        };
        if (animal_placement(&result.pending) || animal_placement(&replayed.pending))
            && result.pending != replayed.pending
        {
            return Err("saved animal placement offer differs from logged action replay".into());
        }
        let c015_fence = |decision: &crate::pending::PendingDecision| {
            matches!(&decision.kind, crate::pending::PendingKind::GrantedAction { source_card, .. }
                if source_card == "C015")
                || decision.is_c015_market_placement()
        };
        if (result.pending().is_some_and(c015_fence) || replayed.pending().is_some_and(c015_fence))
            && result.pending != replayed.pending
        {
            return Err("saved C015 fencing choice differs from logged action replay".into());
        }
        let field_bonus_enabled =
            effects().any(|effect| matches!(effect, CardEffect::HarvestFieldBonusExchange { .. }));
        let final_bonus_enabled =
            effects().any(|effect| matches!(effect, CardEffect::HarvestFinalBonusExchange { .. }));
        if (field_bonus_enabled || final_bonus_enabled) && result.pending != replayed.pending {
            return Err("saved field decision differs from logged action replay".into());
        }
        let fence_exchange_enabled =
            effects().any(|effect| matches!(effect, CardEffect::AfterFenceBuildExchange { .. }));
        if fence_exchange_enabled && result.pending != replayed.pending {
            return Err("saved fence exchange decision differs from logged action replay".into());
        }
        // The v5 state hash omits spent reserve; compare the actual per-seat
        // balances produced by normal actions. Older saves have zero here.
        if !fence_reserves_match(&result.public.players, &replayed.public.players) {
            return Err("saved fence reserve differs from logged action replay".into());
        }
        // The v5 hashes omit the running bonus balance. For sets including
        // these bonus effects, verify each seat's entire balance against
        // normal play, including points earned from other cards.
        if final_bonus_enabled
            && result
                .public
                .players
                .iter()
                .zip(&replayed.public.players)
                .any(|(saved, replay)| saved.played_card_rounds != replay.played_card_rounds)
        {
            return Err("saved play rounds differ from logged action replay".into());
        }
        // C143 uses the recorded entry round to gate its recurring purchase.
        // This historical ledger is not part of the v5 player hash, so the
        // live canonical save must agree with the replayed C143 entry round.
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, replay)| {
                saved.played_card_rounds.get("C143") != replay.played_card_rounds.get("C143")
            })
        {
            return Err("saved C143 play round differs from logged action replay".into());
        }
        let e097_offer = |pending: &Option<crate::pending::PendingDecision>| {
            pending.as_ref().is_some_and(|p| {
                matches!(&p.kind, crate::pending::PendingKind::Custom { source_card, .. }
                    if source_card == "E097")
            })
        };
        if (e097_offer(&result.pending) || e097_offer(&replayed.pending))
            && result.pending != replayed.pending
        {
            return Err("saved E097 offer differs from logged action replay".into());
        }
        let paper_knife = |pending: &Option<crate::pending::PendingDecision>| {
            pending
                .as_ref()
                .is_some_and(|p| crate::paper_knife::web_offer(p).is_some())
        };
        if (paper_knife(&result.pending) || paper_knife(&replayed.pending))
            && result.pending != replayed.pending
        {
            return Err("saved Paper Knife decision differs from logged action replay".into());
        }
        let after_bake_exchange = |decision: &crate::pending::PendingDecision| {
            matches!(
                &decision.kind,
                crate::pending::PendingKind::AfterBakeBreadOptionalExchange { .. }
            )
        };
        if (result.pending().is_some_and(after_bake_exchange)
            || replayed.pending().is_some_and(after_bake_exchange))
            && result.pending != replayed.pending
        {
            return Err("saved after-bake exchange differs from logged action replay".into());
        }
        // A genuine Bake Bread grant may accept either physical or minor
        // typed allocations. Never allow saved data to substitute its source
        // or continuation, regardless of whether minor ovens are registered.
        let bake_grant = |pending: &Option<crate::pending::PendingDecision>| {
            pending.as_ref().is_some_and(|decision| {
                matches!(
                    &decision.kind,
                    crate::pending::PendingKind::GrantedAction {
                        action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
                        ..
                    }
                ) || ((matches!(
                    &decision.kind,
                    crate::pending::PendingKind::BakeBread { .. }
                ) || matches!(&decision.kind,
                    crate::pending::PendingKind::Custom { source_card, .. }
                    if source_card == "B130"))
                    && result.card_set.definitions.iter().any(|definition| {
                        definition.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                crate::cards::CardEffect::Passive {
                                    rule: crate::cards::PassiveRule::MinorBakingSlot(_),
                                }
                            )
                        })
                    }))
            })
        };
        if (bake_grant(&result.pending) || bake_grant(&replayed.pending))
            && result.pending != replayed.pending
        {
            return Err("saved typed baking grant differs from logged action replay".into());
        }
        if (result
            .pending()
            .is_some_and(crate::pending::PendingDecision::is_d159_reed_seller_offer)
            || replayed
                .pending()
                .is_some_and(crate::pending::PendingDecision::is_d159_reed_seller_offer))
            && result.pending != replayed.pending
        {
            return Err("saved D159 offer differs from logged action replay".into());
        }
        let c080_purchase = |pending: &Option<crate::pending::PendingDecision>| {
            pending.as_ref().is_some_and(|decision| {
                matches!(&decision.kind, crate::pending::PendingKind::SpendResource {
                    source_card, ..
                } if source_card == "C080")
            })
        };
        if (c080_purchase(&result.pending) || c080_purchase(&replayed.pending))
            && result.pending != replayed.pending
        {
            return Err("saved C080 purchase differs from logged action replay".into());
        }
        let references_c071 = |game: &Game| {
            game.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id=="C071")
            || matches!(&pending.continuation, crate::pending::Continuation::HarvestWindow(window)
                if window.remaining_offers.iter().any(|offer| offer.offer.card_id=="C071"))
        })
        };
        if result
            .queued_harvest_offers
            .iter()
            .any(|offer| offer.offer.card_id == "C071")
        {
            return Err("saved external C071 sow offer is not allowed".into());
        }
        if (references_c071(&result) || references_c071(&replayed))
            && result.pending != replayed.pending
        {
            return Err("saved C071 breeding sow offer differs from logged action replay".into());
        }
        let references_d115 = |game: &Game| {
            game.pending().is_some_and(|pending| {
                matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
                    if payload.offer.card_id == "D115")
                    || matches!(&pending.continuation, crate::pending::Continuation::HarvestWindow(window)
                        if window.remaining_offers.iter().any(|offer| offer.offer.card_id == "D115"))
            })
        };
        if result
            .queued_harvest_offers
            .iter()
            .any(|offer| offer.offer.card_id == "D115")
        {
            return Err("saved external D115 sow offer is not allowed".into());
        }
        if (references_d115(&result) || references_d115(&replayed))
            && result.pending != replayed.pending
        {
            return Err("saved D115 breeding sow offer differs from logged action replay".into());
        }
        let references_c099 = |game: &Game| {
            game.pending().is_some_and(|pending| {
                matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
                    if payload.offer.card_id == "C099")
                    || matches!(&pending.continuation, crate::pending::Continuation::HarvestWindow(window)
                        if window.remaining_offers.iter().any(|offer| offer.offer.card_id == "C099"))
            })
        };
        if result
            .queued_harvest_offers
            .iter()
            .any(|offer| offer.offer.card_id == "C099")
        {
            return Err("saved external C099 garden designer offer is not allowed".into());
        }
        if (references_c099(&result) || references_c099(&replayed))
            && result.pending != replayed.pending
        {
            return Err(
                "saved C099 garden designer offer differs from logged action replay".into(),
            );
        }
        let free_renovation = |pending: &Option<crate::pending::PendingDecision>| {
            pending.as_ref().is_some_and(|p| {
                matches!(
                    &p.continuation,
                    crate::pending::Continuation::FreeRenovation { .. }
                )
            })
        };
        if (free_renovation(&result.pending) || free_renovation(&replayed.pending))
            && result.pending != replayed.pending
        {
            return Err(
                "saved non-worker renovation decision differs from logged action replay".into(),
            );
        }
        let replay_bonus = field_bonus_enabled
            || final_bonus_enabled
            || fence_exchange_enabled
            || effects().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OnPlayFirstOccupationImprovementBonus
                        | CardEffect::AfterAnyWorkerBonusPoints { .. }
                        | CardEffect::OnPlayUnstartedStageBonus
                )
            });
        if replay_bonus
            && result
                .public
                .players
                .iter()
                .zip(&replayed.public.players)
                .any(|(saved, replayed)| saved.bonus_points != replayed.bonus_points)
        {
            return Err("saved bonus points differ from logged action replay".into());
        }
        // A deferred Fishing skip alters future rotation, but special_ops is
        // outside the legacy hash. The log must reconstruct the exact debt,
        // including absence on a player who did not trigger D134.
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, replayed)| {
                saved.special_ops.d134_skip_next_placements
                    != replayed.special_ops.d134_skip_next_placements
            })
        {
            return Err("saved D134 skip debt differs from logged action replay".into());
        }
        // Animal acquisition scores live outside bonus_points and the legacy
        // v5 hash. Compare the score and the once-only ledger, as either can
        // diverge independently of the ordinary scored farm and hand.
        if effects()
            .any(|effect| matches!(effect, CardEffect::AfterAnimalAcquisitionBonusPoints { .. }))
            && result
                .public
                .players
                .iter()
                .zip(&replayed.public.players)
                .any(|(saved, replayed)| {
                    saved.animal_acquisition_bonus_points
                        != replayed.animal_acquisition_bonus_points
                        || saved.animal_acquisition_bonus_fired
                            != replayed.animal_acquisition_bonus_fired
                })
        {
            return Err("saved animal acquisition bonus differs from logged action replay".into());
        }
        // The legacy v5 state hash omits per-game use counters. A paid
        // fifth-person reward must remain spent on restore, and vice versa.
        if result.card_set.definitions.iter().any(|card| {
            card.effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::AfterOtherPlayerFifthPersonGain { .. }))
                && result.public.card_uses_game.get(&card.id)
                    != replayed.public.card_uses_game.get(&card.id)
        }) {
            return Err("saved fifth-person reward differs from logged action replay".into());
        }
        // The old state hash excludes the card ledger, and its integrity
        // hash doesn't cover the event annotations. In a non-harvest A149
        // turn, changing just the new annotation wouldn't change that
        // turn's state hash. Verify only E052's ledger against real replay;
        // legitimate unannotated A149 logs still reproduce their old totals.
        let has_cubbyhole = result.card_set.definition("E052").is_some_and(|card| {
            card.effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::AfterRoomBuildPlaceOnCard { .. }))
        });
        // Compare every good, including missing or extra entries after restamping.
        let counters_differ = |id: &str| {
            (0..result.public.players.len()).any(|seat| {
                result
                    .public
                    .card_accumulations
                    .get(&seat)
                    .and_then(|cards| cards.get(id))
                    != replayed
                        .public
                        .card_accumulations
                        .get(&seat)
                        .and_then(|cards| cards.get(id))
            })
        };
        if counters_differ("B048") {
            return Err("saved B048 counters differ from logged action replay".into());
        }
        if has_cubbyhole && counters_differ("E052") {
            return Err("saved E052 counters differ from logged action replay".into());
        }
        if result.card_set.definition("C019").is_some() {
            if counters_differ("C019") {
                return Err("saved C019 field tiles differ from logged action replay".into());
            }
            let is_c019_offer = |pending: &Option<crate::pending::PendingDecision>| {
                matches!(
                    pending.as_ref().map(|pending| &pending.kind),
                    Some(crate::pending::PendingKind::PlowFields { source_card, .. })
                        if source_card == "C019"
                )
            };
            if (is_c019_offer(&result.pending) || is_c019_offer(&replayed.pending))
                && result.pending != replayed.pending
            {
                return Err("saved C019 field offer differs from logged action replay".into());
            }
        }
        if counters_differ("A081") {
            return Err("saved A081 counters differ from logged action replay".into());
        }
        if counters_differ("B055") {
            return Err("saved B055 counters differ from logged action replay".into());
        }
        if counters_differ("A144") {
            return Err("saved A144 deposit differs from logged action replay".into());
        }
        if counters_differ("B019") {
            return Err("saved B019 field tiles differ from logged action replay".into());
        }
        if counters_differ("D020") {
            return Err("saved D020 field tiles differ from logged action replay".into());
        }
        if counters_differ("D156") {
            return Err("saved D156 reserve differs from logged action replay".into());
        }
        if counters_differ("D158") {
            return Err("saved D158 food reserve differs from logged action replay".into());
        }
        if counters_differ("D118") {
            return Err("saved D118 wood reserve differs from logged action replay".into());
        }
        if counters_differ("E110") {
            return Err("saved E110 wood reserve differs from logged action replay".into());
        }
        if counters_differ("E162") {
            return Err("saved E162 food reserve differs from logged action replay".into());
        }
        if counters_differ("E031") {
            return Err("saved E031 reed reserve differs from logged action replay".into());
        }
        if counters_differ("C115") {
            return Err("saved C115 reed reserve differs from logged action replay".into());
        }
        if counters_differ("E027") {
            return Err("saved E027 food reserve differs from logged action replay".into());
        }
        if result.public.card_uses.get("E022") != replayed.public.card_uses.get("E022") {
            return Err("saved E022 round use differs from logged action replay".into());
        }
        if counters_differ("E022") {
            return Err("saved E022 food reserve differs from logged action replay".into());
        }
        if counters_differ("E051") {
            return Err("saved E051 food reserve differs from logged action replay".into());
        }
        if counters_differ("E038") {
            return Err("saved E038 wood reserve differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            crate::card_stack::get_stack(&result.public.card_stacks, seat, "E040")
                != crate::card_stack::get_stack(&replayed.public.card_stacks, seat, "E040")
        }) {
            return Err("saved E040 stack differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            crate::card_stack::get_stack(&result.public.card_stacks, seat, "A102")
                != crate::card_stack::get_stack(&replayed.public.card_stacks, seat, "A102")
        }) {
            return Err("saved A102 stack differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            crate::card_stack::get_stack(&result.public.card_stacks, seat, "B083")
                != crate::card_stack::get_stack(&replayed.public.card_stacks, seat, "B083")
        }) {
            return Err("saved B083 stack differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            crate::card_stack::get_stack(&result.public.card_stacks, seat, "D126")
                != crate::card_stack::get_stack(&replayed.public.card_stacks, seat, "D126")
        }) {
            return Err("saved D126 stack differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            crate::card_stack::get_stack(&result.public.card_stacks, seat, "E123")
                != crate::card_stack::get_stack(&replayed.public.card_stacks, seat, "E123")
        }) {
            return Err("saved E123 stack differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            crate::card_stack::get_stack(&result.public.card_stacks, seat, "C081")
                != crate::card_stack::get_stack(&replayed.public.card_stacks, seat, "C081")
        }) {
            return Err("saved C081 stack differs from logged action replay".into());
        }
        if (0..result.public.players.len()).any(|seat| {
            result.public.card_storage(seat, "D124") != replayed.public.card_storage(seat, "D124")
        }) {
            return Err("saved D124 storage differs from logged action replay".into());
        }
        if counters_differ("D114") {
            return Err("saved D114 stock differs from logged action replay".into());
        }
        if counters_differ("B021") {
            return Err("saved B021 counters differ from logged action replay".into());
        }
        // B021's once-only growth latch is independent of the food ledger.
        if (0..result.public.players.len()).any(|seat| {
            let key = format!("B021:empty_trigger:Food:{seat}");
            result.public.card_uses_game.get(&key) != replayed.public.card_uses_game.get(&key)
        }) {
            return Err("saved B021 growth latch differs from logged action replay".into());
        }
        // The historical state hash excludes the reservation ledger. New
        // action-bearing entries must additionally match the replay, or a
        // save could fabricate a future action while keeping the v5 hash.
        let has_reservation_actions = |game: &Game| {
            game.public.players.iter().any(|p| {
                p.round_space_deliveries
                    .values()
                    .flatten()
                    .any(|entry| entry.action.is_some())
            })
        };
        let schedules_differ =
            result.round_space_delivery_material() != replayed.round_space_delivery_material();
        if (has_reservation_actions(&result) || has_reservation_actions(&replayed))
            && (schedules_differ || result.pending != replayed.pending)
        {
            return Err("saved reservation state differs from logged action replay".into());
        }
        // The integrity stamp describes the supplied snapshot, not who
        // earned the deliveries. Keep v5 hashes intact and check the
        // replayed owner, round, placing card, payload and multiplicity.
        if schedules_differ
            && result.recurring_round_materials() != replayed.recurring_round_materials()
        {
            return Err("saved material deliveries differ from logged action replay".into());
        }
        if schedules_differ
            && result.worker_round_deliveries() != replayed.worker_round_deliveries()
        {
            return Err(
                "saved worker-triggered deliveries differ from logged action replay".into(),
            );
        }
        // A restriction changes future legal crops even when the field is empty.
        // Check each seat's markers against the recorded actions, not the save stamp.
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, actual)| saved.vegetable_only_fields != actual.vegetable_only_fields)
        {
            return Err("saved vegetable-only fields differ from logged action replay".into());
        }
        // placement.newborn@1 (A035 水泳教室): the per-placement newborn
        // attribution is derived from placement events and excluded from the
        // v5 `state_hash` (like the reservation ledger above), so a save that
        // carries attribution must match what the logged actions replay, or a
        // save could fabricate newborns while keeping the v5 hash. Saves with
        // zero attribution throughout are pre-contract saves: they are
        // re-derived from the replay below instead of rejected.
        let saved_attribution = result
            .public
            .returning_home
            .placements
            .iter()
            .map(|rec| rec.newborns_created)
            .collect::<Vec<_>>();
        let replayed_attribution = replayed
            .public
            .returning_home
            .placements
            .iter()
            .map(|rec| rec.newborns_created)
            .collect::<Vec<_>>();
        if saved_attribution.iter().any(|&count| count != 0)
            && saved_attribution != replayed_attribution
        {
            return Err(
                "saved placement newborn attribution differs from logged action replay".into(),
            );
        }
        // The count alone does not identify the returning person: owner,
        // origin, ordering, and completed stages also drive later home effects.
        // Accept the existing pre-attribution shape only when replacing those
        // absent counts makes the *whole* ledger agree with canonical replay.
        let saved_home = &result.public.returning_home;
        let replayed_home = &replayed.public.returning_home;
        if !omitted_home_ledger && saved_home != replayed_home {
            let old_shape_matches = if saved_attribution.iter().all(|&count| count == 0) {
                let mut restored = saved_home.clone();
                for (saved, actual) in restored
                    .placements
                    .iter_mut()
                    .zip(&replayed_home.placements)
                {
                    saved.newborns_created = actual.newborns_created;
                }
                restored == *replayed_home
            } else {
                false
            };
            if !old_shape_matches {
                return Err("saved returning-home ledger differs from logged action replay".into());
            }
        }
        // C024's one-shot reservation changes the next harvest even when
        // the saved board and the v5 state hash are otherwise identical.
        if result
            .public
            .players
            .iter()
            .zip(&replayed.public.players)
            .any(|(saved, actual)| {
                saved.c024_next_harvest_family_growth != actual.c024_next_harvest_family_growth
            })
        {
            return Err("saved C024 harvest reservation differs from logged action replay".into());
        }
        // Step 3 bookkeeping is outside state_hash (LOG_VERSION=5 keeps that
        // tuple fixed), so verify it against the hash stamped at save time.
        // Absent for pre-Step3 saves, which therefore keep loading unchanged.
        if let Some(expected) = result.log.integrity_hash.clone() {
            let actual = result.integrity_hash_with_state_hash(&result_state_hash);
            if actual != expected {
                return Err("saved game bookkeeping integrity mismatch".into());
            }
        } else if result.pending.is_some() {
            // A legacy save can never carry a pending decision; if one shows up
            // the file was tampered with.
            return Err("legacy save must not carry a pending decision".into());
        }
        if result.public.card_uses_game.get("A018") != replayed.public.card_uses_game.get("A018") {
            return Err("saved A018 game use differs from logged action replay".into());
        }
        if result.public.card_uses_game.get("E146") != replayed.public.card_uses_game.get("E146") {
            return Err("saved E146 game use differs from logged action replay".into());
        }
        if result.public.card_uses_game.get("A017") != replayed.public.card_uses_game.get("A017") {
            return Err("saved A017 game use differs from logged action replay".into());
        }
        if result.public.card_uses_game.get("E092") != replayed.public.card_uses_game.get("E092") {
            return Err("saved E092 game use differs from logged action replay".into());
        }
        if result.public.card_uses_game.get("E151") != replayed.public.card_uses_game.get("E151") {
            return Err("saved E151 game use differs from logged action replay".into());
        }
        if result.public.card_uses_game.get("D087") != replayed.public.card_uses_game.get("D087") {
            return Err("saved D087 game use differs from logged action replay".into());
        }
        // No save of any age holds this count; the replayed gains supply it.
        for (seat, player) in result.public.players.iter_mut().enumerate() {
            let rebuilt = &replayed.public.players[seat].supply;
            player.supply.work_phase_building_gains = rebuilt.work_phase_building_gains;
        }
        // placement.newborn@1 old-save restoration: saves written before the
        // per-placement newborn attribution existed carry the placement
        // records without `newborns_created` (the field defaults to zero).
        // Re-derive it from the logged action replay, but only now — after
        // the original saved integrity stamp and event chain have been
        // validated — so the reconstruction cannot launder a forged save.
        if omitted_home_ledger {
            // An older snapshot may omit this derived value entirely. Rebuild
            // it from the same validated replay, rather than accepting an
            // empty ledger that changes the rest of this round.
            result.public.returning_home = replayed.public.returning_home.clone();
        } else if saved_attribution != replayed_attribution
            && saved_attribution.iter().all(|&count| count == 0)
        {
            for (record, replayed_record) in result
                .public
                .returning_home
                .placements
                .iter_mut()
                .zip(&replayed.public.returning_home.placements)
            {
                record.newborns_created = replayed_record.newborns_created;
            }
        }
        Ok(result)
    }
    pub fn start_round(&mut self) -> Result<(), String> {
        // A decision cannot span a round boundary: no production effect pauses
        // the round-start trigger, and carrying a stale decision into a new
        // round would make its `state_hash_before` meaningless.
        if self.pending.is_some() {
            return Err("pending decision must be resolved before round start".into());
        }

        // A144 係争物取り扱い人: snapshot farm counts before round-start
        // effects run so a round-start plow/pasture crossing settles below
        // (see `crate::a144_milestone`).
        let a144_before = crate::a144_milestone::snapshot(self);
        self.public.round += 1;
        let card = self.hidden_round_deck.pop().expect("14 rounds only");
        // Check if the newly revealed round card is a Quarry (stone accumulation space).
        // D116 Tree Inspector: "when a Quarry is newly revealed, all wood on this card is discarded".
        let is_quarry_revealed =
            matches!(card, RoundCard::WesternQuarry | RoundCard::EasternQuarry);
        self.public.revealed.push(card);
        self.public.used.clear();
        self.public.used_by_player.clear();
        self.public.returning_home.reset_for_new_round();
        // Reset per-round Bassinet (A025) flag for all players.
        for p in &mut self.public.players {
            p.bassinet_first_occupied_used = false;
            // D024 simultaneous-pair progress is per-round as well.
            p.special_ops.simultaneous_placement_stage = 0;
            p.special_ops.d134_skip_next_placements = 0;
            crate::cards::per_card_generated::d074::discard_payment(p);
            p.work_phase_used_spaces.clear();
            p.work_phase_farmyard_goods_placed = 0;
            // B029 料理教室: the round's first work turn begins here, so no
            // Lessons/cooking pair from the previous round can leak in.
            p.cookery_lesson_turn = CookeryLessonTurnActivity::default();
            p.special_ops.c053_cooking_goods_this_turn = 0;
            p.supply.work_phase_building_gains = WorkPhaseBuildingGains::default();
        }
        // Reset per-round space occupancy tracker for A025/A026 (counts and
        // first-occupant identities).
        self.public.space_occupants.clear();
        self.public.space_occupant_owner.clear();
        self.public.c129_urgent_wish_first_worker = None;
        self.public.round_placement_history.clear();
        self.public.space_occupancy_ledger.clear();
        // Clear the other-player reaction execution guard for the new round.
        self.public.reaction_execution_guard.clear_round();
        // Clear card action space occupancy for the new round.
        self.public.card_action_spaces.clear_round_occupancy();
        // Reset the chronological first-non-accumulating-space record for
        // A025 (next work phase starts from scratch).
        self.public.first_non_accum_space_used = None;
        // Per-card use limits use the round as their period, so the ledger is
        // cleared when a new round opens.
        self.public.card_uses.clear();
        self.free_actions_this_turn = 0;
        self.card_uses_turn.clear();
        self.public.start_player = self.public.start_player.min(self.public.players.len() - 1);
        self.public.active_player = self.public.start_player;
        self.public.workers_placed = vec![0; self.public.players.len()];
        self.public.work_quota = self.public.players.iter().map(|p| p.family).collect();
        self.public.temporary_workers.clear();
        self.public.consecutive_bonus_remaining = Vec::new();
        // A094 怠惰な種まき's follow-up placement is a within-turn state, so a
        // new round never inherits it.
        self.public.a094_followup_stage = Vec::new();
        // Grant B024 投げ縄's consecutive-placement bonus to the starting
        // player when conditions are met; subsequent turns are covered by
        // `next_worker_or_round` in `src/engine/work.rs`.
        self.grant_b024_consecutive_bonus(self.public.start_player);
        // E093 牽引役 (Motivator): one extra placement from the supply for
        // every seat whose farmyard is already full when the round opens.
        // The quota is rebuilt from `family` above, so the grant is repeated
        // round by round and never leaks into feeding or scoring; see
        // `Game::grant_e093_extra_person` for the timing rationale.
        for seat in 0..self.public.players.len() {
            self.grant_e093_extra_person(seat);
        }
        for p in &mut self.public.players {
            p.newborns = 0;
        }
        let players = self.config.players;
        let mut spaces = Space::regular_for(players);
        spaces.extend(self.public.revealed.iter().copied().map(Space::from));
        if self.config.additional_action_space_enabled {
            spaces.extend(Space::extra_for(players));
        }
        if self.card_set.enabled() {
            spaces.push(Space::Lessons);
            if players >= 3 {
                spaces.push(Space::ExtraLessons);
            }
        }
        for space in spaces {
            if space == Space::MeetingPlace && self.card_set.enabled() {
                continue;
            }
            if let Some((_, n)) = space.accumulation_for(players) {
                *self.public.accumulations.entry(space).or_default() += n
            }
        }
        // Refill card action space accumulations (e.g., D116 Tree Inspector).
        self.public.card_action_spaces.refill_round_accumulations();
        // D116 Tree Inspector: when a Quarry is newly revealed, discard accumulated wood.
        if is_quarry_revealed {
            let _ = self
                .public
                .card_action_spaces
                .on_stone_accumulation_space_revealed();
        }
        for space in [Space::SheepMarket, Space::PigMarket, Space::CattleMarket] {
            if self.public.revealed.contains(&round_for_space(space)) {
                *self.public.animal_accumulations.entry(space).or_default() += 1
            }
        }
        // Dispatch consumes explicit plans (including Skip). Never offer them twice.
        let planned_fencers: Vec<_> = self
            .public
            .players
            .iter()
            .filter_map(|p| {
                p.round_start_plans
                    .plans_by_card_and_round
                    .get("E088")?
                    .contains_key(&self.public.round)
                    .then_some(p.id)
            })
            .collect();
        // Round-start triggers go through the phase dispatcher so the event
        // budget and per-card use limits apply here too. The budget is reset
        // for a new round: a round boundary is not part of one action's chain.
        // The delayed-well grant for this round must land AFTER this dispatch:
        // C111 小動物飼育員 judges the food stock "before the start of each
        // round" (official card text, data/bga-card-specs/C111.json;
        // docs/impl-source-check.md H-10), so a holder with 7 food and a well
        // reservation for round 8 must be judged at 7, not at the 8 the
        // reservation is about to add. Pinned by tests/c111_well_food_timing.rs.
        if self.card_set.enabled() {
            self.event_budget = default_event_budget();
            // B018 草地鍬 delivers its tile automatically; the free plow of
            // A019 手押し鋤 / B020 鎖状農具 is an owner choice queued below
            // (queue_due_round_space, Issues #2723/#2610). Snapshot only
            // players with a due action-less field delivery.
            let due_fields: Vec<_> = self
                .public
                .players
                .iter()
                .filter(|player| {
                    player
                        .round_space_deliveries
                        .get(&self.public.round)
                        .is_some_and(|entries| {
                            entries.iter().any(|entry| {
                                entry.action.is_none()
                                    && matches!(entry.payload, RoundSpacePayload::FieldTile)
                            })
                        })
                })
                .cloned()
                .collect();
            let family_before: Vec<_> = self.public.players.iter().map(|p| p.family).collect();
            // dispatch_start_round already walks every player, so one call covers them all.
            let _ = crate::card_events::dispatch_start_round_with_accumulations(
                &self.card_set,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.cards,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                self.public.start_player,
                &self.public.used,
                &mut self.public.accumulations,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &mut self.public.card_uses_game,
                &self.card_use_limits,
                &mut self.pending,
                &self.public.revealed,
            )
            // Before this change the same failure was a panic here; keeping the
            // expect would turn a rules error into a crash, so record it as a
            // game-log event and leave the state usable instead.
            .unwrap_or_else(|err| {
                debug_assert!(false, "round-start card reward failed: {err}");
                Transition::Completed
            });
            // A022 電報 / D022 労働許可証: an action-less Marker delivery is a
            // person parked on the marked round from the general supply. When
            // that round starts it becomes one extra placement for this round
            // only; the round boundary rebuilds work_quota from family and
            // clears temporary_workers, so the person returns to the supply.
            for seat in 0..players {
                let due_persons: Vec<String> = self.public.players[seat]
                    .round_space_deliveries
                    .get_mut(&self.public.round)
                    .map(|entries| {
                        let mut due = Vec::new();
                        entries.retain(|delivery| {
                            if delivery.action.is_none()
                                && matches!(
                                    &delivery.payload,
                                    crate::model::RoundSpacePayload::Marker
                                )
                            {
                                due.push(delivery.card_id.clone());
                                false
                            } else {
                                true
                            }
                        });
                        due
                    })
                    .unwrap_or_default();
                if self.public.players[seat]
                    .round_space_deliveries
                    .get(&self.public.round)
                    .is_some_and(|entries| entries.is_empty())
                {
                    self.public.players[seat]
                        .round_space_deliveries
                        .remove(&self.public.round);
                }
                for source_card in due_persons {
                    if self.public.players[seat].family
                        >= crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS
                    {
                        continue;
                    }
                    if let Some(quota) = self.public.work_quota.get_mut(seat) {
                        *quota = quota.saturating_add(1);
                    }
                    crate::worker_placement_ops::grant_temporary_worker_to_seat(
                        &mut self.public,
                        seat,
                        source_card,
                        crate::worker_placement_ops::TemporaryWorkerReturnPolicy::ReturnToSupply,
                    );
                }
            }
            // Drain automatic deliveries left by sources without a collection hook.
            for offset in 0..players {
                let seat = (self.public.start_player + offset) % players;
                crate::card_events::collect_round_deliveries(
                    &mut self.public.players[seat],
                    self.public.round,
                    None,
                    &self.card_set,
                    &mut self.public.card_accumulations,
                    &mut self.public.card_uses_game,
                )?;
            }
            // Automatic crop receipts can complete B021 during either dispatch or fallback.
            // Settle each seat once, including other-seat reactions to a fifth person.
            for (seat, before) in family_before.into_iter().enumerate() {
                if self.public.players[seat].family > before {
                    crate::card_events::settle_family_growth(self, seat, before)?;
                }
            }
            // Keep pre-round stock checks (e.g. C111) ahead of field income.
            for before in &due_fields {
                crate::field_sow_occ_ops::settle_field_gains(
                    self,
                    before,
                    crate::field_sow_occ_ops::FieldGainSource::RoundSpaceFieldDelivery,
                    &[],
                )?;
            }
        }
        // E102 acts at the start of the round, not before round-start
        // income. Its owner may take the Well payment before buying.
        // Leave the existing timing for every other seat and for checks
        // explicitly printed "before the start" (such as C111) unchanged.
        if let Some(due) = self.delayed_well.get_mut(&self.public.round) {
            due.retain(|&id| {
                let player = &mut self.public.players[id];
                if player.played_cards.iter().any(|card| card == "E102") {
                    player.supply.gain(Good::Food, 1);
                    false
                } else {
                    true
                }
            });
            if let Some(mirror) = self.public.well_food_schedule.get_mut(&self.public.round) {
                mirror.retain(|&id| {
                    !self.public.players[id]
                        .played_cards
                        .iter()
                        .any(|card| card == "E102")
                });
            }
        }
        crate::a144_milestone::settle(self, &a144_before);
        if matches!(
            crate::round_boundary::start_opening_offers(self, &planned_fencers)?,
            Transition::Paused(_)
        ) {
            return Ok(());
        }
        self.finish_round_opening().map(|_| ())
    }

    pub(super) fn finish_round_opening(&mut self) -> Result<Transition, String> {
        // E152 must finish before work-phase income and before C125.
        if let Transition::Paused(pending) = self.queue_due_round_space(true)? {
            return Ok(Transition::Paused(pending));
        }
        // The work phase opens here. Its own start-of-phase gains (A076) count
        // for A053; the start-of-round deliveries before this point do not.
        self.public.count_work_phase_building_gains(true);
        if self.card_set.enabled() {
            // Work-phase-start triggers (A076 わら粘土「各労働フェイズのはじめに」):
            // a distinct, later point than the round-start dispatch. The
            // preparation phase (round card reveal + accumulation refill) is
            // over, the work phase opens, and no worker of the round has been
            // placed yet. `public.used` is still the empty set the round
            // boundary just produced, which is exactly the "before the first
            // placement" snapshot the printed timing describes. A fresh
            // budget: this is a new event site, not a continuation of the
            // round-start chain.
            self.event_budget = default_event_budget();
            let _ = crate::card_events::dispatch_work_phase_start_with_board_spaces(
                &self.card_set,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.cards,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                self.public.start_player,
                &self.public.used,
                &mut self.public.accumulations,
                &mut self.public.space_extra_goods,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &mut self.public.card_uses_game,
                &self.card_use_limits,
                &mut self.pending,
                &self.public.revealed,
            )
            .unwrap_or_else(|err| {
                debug_assert!(false, "work-phase-start card reward failed: {err}");
                Transition::Completed
            });
        }
        // Consume any delayed well for this round and grant the food. The
        // schedule mirror entry is removed UNCONDITIONALLY: delayed_well is the
        // source of truth, but a legacy save can carry a well_food_schedule
        // entry whose delayed_well entry is already gone, and dropping the
        // grant inside `if let` left such orphan schedule entries behind
        // forever (P1-4 + PR #341 review P3). The grant itself runs after the
        // round-start dispatch so the "before the start of each round" cards
        // (C111 小動物飼育員) are judged on the pre-distribution food stock —
        // see the comment above the dispatch.
        for id in self
            .delayed_well
            .remove(&self.public.round)
            .unwrap_or_default()
        {
            self.public.players[id].supply.food += 1;
        }
        self.public.well_food_schedule.remove(&self.public.round);
        // A076 わら粘土: the optional work-phase-start exchange is an owner
        // choice; headless callers resolve it with the confirm default. It is
        // offered before the round-space reservation queue, matching the
        // original work-phase-start dispatch order, so a due reservation can
        // never swallow the offer.
        self.offer_work_phase_start_optional_exchange()?;
        if let Some(pending) = self.pending.clone() {
            return Ok(Transition::Paused(Box::new(pending)));
        }
        // C103 青果商: the six printed exchanges are a real owner choice.
        self.offer_work_phase_start_choose_exchange()?;
        if let Some(pending) = self.pending.clone() {
            return Ok(Transition::Paused(Box::new(pending)));
        }
        // E096 is a hand card, not a played round-start effect. Schedule
        // its own optional free occupation reservation at the real R1 work
        // opening, before any ordinary worker. The standard reservation
        // queue owns the pause, decline, commit and replay lifecycle.
        self.queue_e096_elder_at_work_start();
        if let Transition::Paused(pending) = self.queue_due_round_space(false)? {
            return Ok(Transition::Paused(pending));
        }
        // C125 夜間労働者 (Nightworker): at the start of each work phase the
        // owner may place one person on a building-material accumulation
        // space before the phase's regular placements. The offer is created
        // at the tail of the work-phase opening so it is surfaced by the
        // action tails as the round's first pause (both tails convert a
        // stored pending into `Transition::Paused`, and the one-shot path
        // resolves the offer's deterministic decline default).
        self.offer_before_work_phase_placement()?;
        if let Some(pending) = self.pending.clone() {
            return Ok(Transition::Paused(Box::new(pending)));
        }
        Ok(Transition::Completed)
    }

    fn queue_e096_elder_at_work_start(&mut self) {
        if self.public.round != 1
            || self.public.workers_placed.iter().any(|&n| n != 0)
            || !self.card_set.definition("E096").is_some_and(|card| {
                card.kind == crate::cards::CardKind::Occupation
                    && card.effects.iter().any(|effect| {
                        matches!(effect, crate::cards::CardEffect::FreePlayRoundOneLaborStart)
                    })
            })
        {
            return;
        }
        for seat in 0..self.public.players.len() {
            if !self.cards.hands[seat].iter().any(|id| id == "E096") {
                continue;
            }
            let marker = format!("E096:work_start_offer:{seat}");
            if self.public.card_uses.contains_key(&marker) {
                continue;
            }
            self.public.card_uses.insert(marker, 1);
            self.public.players[seat]
                .round_space_deliveries
                .entry(1)
                .or_default()
                .push(RoundSpaceDelivery {
                    card_id: "E096".to_owned(),
                    payload: RoundSpacePayload::Marker,
                    action: Some(RoundSpaceAction::ChooseAction {
                        options: vec![RoundSpaceGrantedAction::FreeOccupation],
                    }),
                });
        }
    }

    /// Finish a granted minor's immediate action before its after-play
    /// observers, then resume the same reservation queue.
    pub(super) fn finish_reserved_action(
        &mut self,
        previous: &Self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<Transition, String> {
        use crate::cards::per_card_generated::c016;
        use crate::engine::Detail;
        if matches!(
            pending.context.get("type").and_then(|value| value.as_str()),
            Some("a076_work_phase_start_exchange" | "c103_round_start_exchange")
        ) {
            if let Transition::Paused(pending) = self.queue_due_round_space(false)? {
                return Ok(Transition::Paused(pending));
            }
            self.offer_before_work_phase_placement()?;
            return Ok(match self.pending.clone() {
                Some(pending) => Transition::Paused(Box::new(pending)),
                None => Transition::Completed,
            });
        }
        let player = pending.player;
        let before = &previous.public.players[player];
        let owner = &mut self.public.players[player];
        let detail = match (&pending.kind, resolution) {
            (
                PendingKind::RoundSpace { .. },
                PendingResolution::RoundSpace {
                    detail: Some(detail),
                    ..
                },
            ) => Some(detail.clone()),
            // The optional fencing choice is over. A paid plow may still
            // follow the same hand play, whether or not fencing was accepted.
            (PendingKind::GrantedAction { source_card, .. }, _) if source_card == "C016" => {
                Some(Detail::PlayMinor {
                    card_id: source_card.clone(),
                })
            }
            _ => None,
        };
        if let Some(detail) = detail {
            let mut offer = c016::reserved_offer(&self.card_set, before, owner);
            if offer.is_none() {
                offer = crate::field_sow_special_ops::after_minor_plow_offer(
                    &self.card_set,
                    before,
                    owner,
                    Space::MajorImprovement,
                    &detail,
                    None,
                )
                .map(|(_, decision)| decision);
            }
            if let Some(mut dec) = offer {
                if self.pending.is_some() {
                    return Err("another decision is pending".into());
                }
                dec.id = self.next_decision_id;
                self.next_decision_id = dec.id.checked_add(1).ok_or("decision ID overflow")?;
                dec.state_hash_before = self.state_hash();
                if pending.context["before_work_phase"] == true {
                    dec.context["before_work_phase"] = true.into();
                }
                dec.continuation = crate::pending::Continuation::RoundSpace;
                self.pending = Some(dec.clone());
                return Ok(Transition::Paused(Box::new(dec)));
            }
        }
        if pending.context["before_work_phase"] == true {
            return self.finish_round_opening();
        }
        self.queue_due_round_space(false)
    }

    /// Offer the first player's due reservations in starting-player order.
    /// That player chooses their own resolution order. Ordinary work does not
    /// resume until every due reservation has been consumed.
    fn queue_due_round_space(&mut self, before_work_phase: bool) -> Result<Transition, String> {
        if self.pending.is_some() {
            return Err("cannot queue a reservation while a decision is pending".into());
        }
        let round = self.public.round;
        for offset in 0..self.public.players.len() {
            let player = (self.public.start_player + offset) % self.public.players.len();
            let entries: Vec<_> = self.public.players[player]
                .round_space_deliveries
                .get(&round)
                .into_iter()
                .flatten()
                .filter(|entry| {
                    entry.action.is_some() && (entry.card_id == "E152") == before_work_phase
                })
                .cloned()
                .collect();
            if entries.is_empty() {
                continue;
            }
            let id = self.next_decision_id;
            self.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
            let context = if before_work_phase {
                serde_json::json!({"before_work_phase": true})
            } else {
                Self::free_plow_context(&self.public.players[player], &entries)
            };
            let pending = PendingDecision {
                id,
                player,
                kind: PendingKind::RoundSpace { round, entries },
                state_hash_before: self.state_hash(),
                context,
                continuation: crate::pending::Continuation::RoundSpace,
            };
            self.pending = Some(pending.clone());
            // Due reservations are start-of-round income, not work-phase gains.
            self.public.count_work_phase_building_gains(false);
            return Ok(Transition::Paused(Box::new(pending)));
        }
        if !before_work_phase {
            self.public.count_work_phase_building_gains(true);
        }
        Ok(Transition::Completed)
    }

    /// A019 手押し鋤 / B020 鎖状農具: the free round-start plow offer keeps the
    /// engine's deterministic auto-placement policy on the one-shot headless
    /// path (`apply` cannot represent a pause — the former action-less
    /// delivery simply plowed the first legal cell). When the queued decision
    /// contains such a free reservation, the first legal cell
    /// ([`crate::engine::place_auto_fields`]) is frozen into the decision
    /// context so `headless_default_resolution` can accept the offer without
    /// game-state access; with no legal cell no default is stored and the
    /// shared decline default consumes the reservation. Interactive callers
    /// (`apply_with_decisions`, the Web session) never read the stored cell:
    /// they present the printed choice instead. Nothing mutates the farm
    /// between queueing and the headless resolution (every other reservation
    /// default declines), so the frozen cell is exactly the cell
    /// `execute_round_space_delivery` plows.
    fn free_plow_context(player: &Player, entries: &[RoundSpaceDelivery]) -> serde_json::Value {
        if !entries
            .iter()
            .any(crate::round_boundary::is_free_plow_reservation)
        {
            return serde_json::Value::Null;
        }
        let mut preview = player.clone();
        let planned = crate::engine::place_auto_fields(&mut preview, 1, true).unwrap_or_default();
        match planned.first() {
            Some(&cell) => serde_json::json!({ "a019_default_cell": cell }),
            None => serde_json::Value::Null,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let p = &self.public;
        if !(2..=4).contains(&self.config.players) || p.players.len() != self.config.players {
            return Err("player count mismatch".into());
        }
        self.card_set.validate(self.config.players)?;
        // Running-position check: the initial 7+7 deal count is a setup
        // property, so a state reached by play is validated on the location
        // partition + card score only (Issue #269 P1-D).
        self.cards.validate_in_game(&self.card_set, &p.players)?;
        if self.config.additional_action_space_enabled != p.additional_action_space_enabled {
            return Err("setting mutated".into());
        }
        if p.round < 1 || p.round > 14 {
            return Err("invalid round".into());
        }
        if p.active_player >= p.players.len() || p.start_player >= p.players.len() {
            return Err("invalid active/start player".into());
        }
        if p.revealed.len() != p.round as usize {
            return Err("round/revealed count mismatch".into());
        }
        if p.revealed.len() + self.hidden_round_deck.len() != 14 {
            return Err("round deck corruption".into());
        }
        if p.work_quota.len() != p.players.len() || p.workers_placed.len() != p.players.len() {
            return Err("worker array mismatch".into());
        }
        // A physical major improvement has exactly one location: market
        // or a player's table, never both or duplicated.
        let cards = p
            .improvement_market
            .iter()
            .copied()
            .chain(
                p.players
                    .iter()
                    .flat_map(|player| player.improvements.iter().copied()),
            )
            .collect::<Vec<_>>();
        if cards.len() != Improvement::ALL.len()
            || cards.iter().copied().collect::<BTreeSet<_>>()
                != Improvement::ALL.into_iter().collect()
        {
            return Err("major improvement duplicated or missing".into());
        }
        for (i, player) in p.players.iter().enumerate() {
            // E093 牽引役 (Motivator) grants one round-only person on top of
            // the family; the temporary ledger is the only place that may
            // lift the `work_quota <= family` bound.
            let granted = p.granted_persons(i);
            validate_player_state_with_granted_persons(
                &p.work_quota,
                &p.workers_placed,
                granted,
                i,
                player,
            )?;
        }
        if !self.config.additional_action_space_enabled
            && p.used.iter().any(|s| s.additional_for(self.config.players))
        {
            return Err("disabled additional space used".into());
        }
        if p.used
            .iter()
            .filter(|s| s.additional_for(self.config.players))
            .count()
            > 1
        {
            return Err("multiple mutually-exclusive additional spaces used".into());
        }
        let available = p.available_spaces(
            self.config.players,
            self.config.additional_action_space_enabled,
            self.card_set.enabled(),
        );
        if !p.used.is_subset(&available) {
            return Err("a non-revealed action space was used".into());
        }
        if !crate::card_action_space_ops::a162_gap_history_is_valid(p) {
            return Err("invalid Forest Tallyman placement history".into());
        }
        if p.finished && (p.round != 14 || p.workers_placed != p.work_quota) {
            return Err("game ended before all workers were placed".into());
        }
        // A025 Bassinet / A026 Sleeping Corner re-entry: two workers may
        // share one already-used space, so the placement total can exceed
        // `used.len()` by the shared entries recorded in `space_occupants`.
        // The incremental validator proves exactly this case legal, and its
        // soundness contract forbids `validate_full` from rejecting a state
        // it passes. Saves written before the occupancy map existed carry
        // none, so the strict count stands for them.
        let placed: usize = p.workers_placed.iter().map(|&n| usize::from(n)).sum();
        // C023 雇用契約: one placed person dual-occupies Day Laborer and
        // Lessons (`PlacementStatus::DualOccupied`), so each dual record
        // contributes one extra occupant (and one extra used space) beyond
        // `workers_placed`. Count those secondaries on top of the placed
        // total instead of rejecting the state as a placement mismatch.
        let dual_secondaries = p
            .round_placement_history
            .records
            .iter()
            .filter(|record| {
                matches!(
                    record.status,
                    crate::worker_relocation::PlacementStatus::DualOccupied { .. }
                )
            })
            .count();
        // A worker placed on a card (D103) consumes quota without a board
        // space, even after returning home. Temporary supply workers use a
        // board space and remain part of the ordinary occupancy count.
        let history = &p.round_placement_history;
        let card_workers = history
            .card_hosted_workers
            .iter()
            .chain(&history.returned_card_workers)
            .filter(|w| w.card_id != "TEMPORARY_SUPPLY");
        let mut off_board = [0usize; 4];
        for worker in card_workers {
            if worker.round != p.round || worker.player >= p.players.len() {
                return Err("invalid card worker placement".into());
            }
            off_board[worker.player] += 1;
            if off_board[worker.player] > usize::from(p.workers_placed[worker.player]) {
                return Err("card workers exceed placed workers".into());
            }
        }
        let placed = placed - off_board.iter().sum::<usize>() + dual_secondaries;
        let occupants: usize = p.space_occupants.values().map(|&n| usize::from(n)).sum();
        let placements_ok = if p.space_occupants.is_empty() {
            p.used.len() == placed
        } else {
            occupants == placed && p.used.len() <= placed
        };
        if !placements_ok {
            return Err("worker placements do not match used spaces".into());
        }
        // A025/A026 shared-entry occupancy bounds: each recorded space holds
        // its original occupant plus at most one sharer (2 people — official
        // texts cover exactly "another player uses the space alone"), and a
        // zero entry can never exist because the map is only written on
        // placement. Legacy states without the map keep the strict count
        // above untouched.
        for (&space, &n) in &p.space_occupants {
            if n == 0 || usize::from(n) > self.config.players {
                return Err(format!(
                    "space_occupants[{space:?}]={n} outside 1..={}",
                    self.config.players
                ));
            }
        }
        let all_cards = p
            .revealed
            .iter()
            .copied()
            .chain(self.hidden_round_deck.iter().copied())
            .collect::<BTreeSet<_>>();
        if all_cards != RoundCard::ALL.into_iter().collect() {
            return Err("round deck contains duplicate or missing cards".into());
        }
        // Validate card_accumulations: player index must be valid, card must be played by that player.
        for (player_idx, card_map) in &p.card_accumulations {
            if *player_idx >= p.players.len() {
                return Err(format!(
                    "card_accumulations: invalid player index {player_idx}"
                ));
            }
            let player = &p.players[*player_idx];
            for (card_id, resource_map) in card_map {
                let base_card_id = card_id
                    .strip_suffix("_empty_fired")
                    .or_else(|| card_id.strip_suffix("_boar_on_card"))
                    .unwrap_or(card_id);
                if !player.played_cards.iter().any(|c| c == base_card_id) {
                    return Err(format!(
                        "card_accumulations: player {player_idx} has accumulation on unplayed card {card_id}"
                    ));
                }
                // Resource amounts are u32 (non-negative by type), but check for zero entries that shouldn't exist.
                for &amount in resource_map.values() {
                    if amount == 0 {
                        return Err(format!(
                            "card_accumulations: player {player_idx} card {card_id} has zero amount"
                        ));
                    }
                }
            }
        }
        // Validate V07 card_storage: valid player index, played card, no zero counts.
        for (player_idx, card_map) in &p.card_storage {
            if *player_idx >= p.players.len() {
                return Err(format!("card_storage: invalid player index {player_idx}"));
            }
            let player = &p.players[*player_idx];
            for (card_id, storage) in card_map {
                if !player.played_cards.contains(card_id) {
                    return Err(format!(
                        "card_storage: player {player_idx} has storage on unplayed card {card_id}"
                    ));
                }
                if storage.bag.values().any(|&amt| amt == 0)
                    || storage.irretrievable_bank.values().any(|&amt| amt == 0)
                    || storage.tokens.values().any(|&amt| amt == 0)
                {
                    return Err(format!(
                        "card_storage: player {player_idx} card {card_id} has zero entry"
                    ));
                }
            }
        }
        // Validate card_stacks: player index must be valid, card must be played by that player.
        for (key, stack) in &p.card_stacks {
            if key.player >= p.players.len() {
                return Err(format!("card_stacks: invalid player index {}", key.player));
            }
            let player = &p.players[key.player];
            if !player.played_cards.contains(&key.card_id) {
                return Err(format!(
                    "card_stacks: player {} has stack on unplayed card {}",
                    key.player, key.card_id
                ));
            }
            if stack.is_empty() {
                return Err(format!(
                    "card_stacks: player {} card {} has empty stack",
                    key.player, key.card_id
                ));
            }
            if let CardStackMode::Multiset = stack.mode() {
                let total_count: u32 = stack.counts.values().sum();
                if total_count as usize != stack.items.len() {
                    return Err(format!(
                        "card_stacks: player {} card {} multiset counts mismatch",
                        key.player, key.card_id
                    ));
                }
                for &count in stack.counts.values() {
                    if count == 0 {
                        return Err(format!(
                            "card_stacks: player {} card {} has zero count in multiset",
                            key.player, key.card_id
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod fence_reserve_replay_tests {
    use super::{fence_reserves_match, Player};

    #[test]
    fn fence_reserves_must_match_per_seat_not_just_in_total() {
        let empty = vec![Player::new(0, 0), Player::new(1, 0)];
        let mut paid = empty.clone();
        paid[0].pay_fence_materials(1).unwrap();
        let mut wrong_seat = empty.clone();
        wrong_seat[1].pay_fence_materials(1).unwrap();

        assert!(fence_reserves_match(&empty, &empty));
        assert!(fence_reserves_match(&paid, &paid));
        assert!(!fence_reserves_match(&empty, &paid));
        assert!(!fence_reserves_match(&wrong_seat, &paid));
    }
}

#[cfg(test)]
mod load_json_fast_path_tests {
    use super::{Config, Game};
    use std::sync::Arc;

    #[test]
    fn load_json_shares_card_set_arc_and_preserves_hashes() {
        let game = Game::with_cards(
            Config {
                seed: 42,
                additional_action_space_enabled: false,
                players: 2,
            },
            crate::cards::card_set_for_game(2, true),
        )
        .expect("2p game with default cards");
        let saved = game.save_json().expect("save_json");
        let loaded = Game::load_json(&saved).expect("load_json");

        assert!(Arc::ptr_eq(&loaded.card_set, &loaded.log.card_set));
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
    }

    #[test]
    fn d134_real_fishing_skip_debt_must_match_logged_replay() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let set = card_set_for_game(3, true);
        let mut hands = vec![vec!["D134".to_owned()], Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "D134");
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 134,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D134".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.active_player, 1);
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 2);
        assert_eq!(game.public.players[0].bonus_points, 1);
        assert_eq!(
            game.public.players[0].special_ops.d134_skip_next_placements,
            1
        );

        let saved = game.save_json().unwrap();
        let mut restored = Game::load_json(&saved).unwrap();
        assert_eq!(restored.public, game.public);
        for (seat, count) in [(0, 0), (0, 2), (1, 1)] {
            let mut forged = restored.clone();
            forged.public.players[seat]
                .special_ops
                .d134_skip_next_placements = count;
            assert_eq!(forged.state_hash(), restored.state_hash());
            assert_eq!(forged.integrity_hash(), restored.integrity_hash());
            let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
            assert!(error.contains("D134 skip debt"), "{error}");
        }

        let mut forged = restored.clone();
        forged.public.players[0].bonus_points = 0;
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("bonus points"), "{error}");

        for (space, next) in [(Space::Forest, 1), (Space::Grove, 2), (Space::ClayPit, 0)] {
            restored
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            assert_eq!(restored.public.active_player, next);
            assert_eq!(restored.public.workers_placed[0], 1);
            assert_eq!(
                restored.public.players[0]
                    .special_ops
                    .d134_skip_next_placements,
                0
            );
        }
        restored
            .apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(restored.public.round, 2);
        assert_eq!(
            restored.public.players[0]
                .special_ops
                .d134_skip_next_placements,
            0
        );
        assert_eq!(
            Game::load_json(&restored.save_json().unwrap())
                .unwrap()
                .public,
            restored.public
        );
    }

    #[test]
    fn d134_legacy_v5_fixture_rejects_injected_skip_without_integrity_stamp() {
        let fixture = include_str!("../tests/fixtures/v5/cards_2p_seed7_r3.json");
        let mut game = Game::load_json(fixture).unwrap();
        assert!(game.log.integrity_hash.is_none());
        let hash = game.state_hash();
        game.public.players[1].special_ops.d134_skip_next_placements = 1;
        assert_eq!(game.state_hash(), hash);
        // save_json would add an integrity stamp to this legacy save.
        let error = Game::load_json(&serde_json::to_string(&game).unwrap()).unwrap_err();
        assert!(error.contains("D134 skip debt"), "{error}");
    }

    #[test]
    fn load_json_rejects_trailing_non_whitespace_tokens() {
        let game = Game::new(Config {
            seed: 7,
            additional_action_space_enabled: false,
            players: 2,
        });
        let mut saved = game.save_json().expect("save_json");
        saved.push_str(" trailing");
        assert!(Game::load_json(&saved).is_err());
    }

    #[test]
    fn load_json_migrates_legacy_top_level_well_and_card_uses_only_when_public_is_empty() {
        let game = Game::new(Config {
            seed: 11,
            additional_action_space_enabled: false,
            players: 2,
        });
        let saved = game.save_json().expect("save_json");
        let mut value: serde_json::Value = serde_json::from_str(&saved).expect("parse value");
        value["well_food_schedule"] = serde_json::json!({ "3": [0] });
        value["card_uses"] = serde_json::json!({ "A001": 1 });
        // Clear public copies so legacy migration kicks in.
        value["public"]["well_food_schedule"] = serde_json::json!({});
        value["public"]["card_uses"] = serde_json::json!({});
        let mutated = serde_json::to_string(&value).expect("serialize");
        // Tampered schedule/uses diverge from replay state_hash -> must still fail cleanly,
        // proving the legacy top-level fields were actually migrated into `public` before
        // validation/replay comparison rather than silently dropped.
        let err = Game::load_json(&mutated).expect_err("migrated state differs from replay");
        assert!(
            err.contains("replay") || err.contains("integrity"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn save_value_and_load_value_match_the_text_path() {
        let game = Game::new(Config {
            seed: 11,
            additional_action_space_enabled: false,
            players: 2,
        });
        let saved = game.save_json().expect("save_json");
        let value = game.save_value().expect("save_value");
        assert_eq!(
            value,
            serde_json::from_str::<serde_json::Value>(&saved).expect("parse save_json"),
            "save_value must hold the same JSON value as save_json"
        );
        let loaded = Game::load_value(&value).expect("load_value");
        let from_text = Game::load_json(&saved).expect("load_json");
        assert_eq!(loaded.state_hash(), from_text.state_hash());
        assert_eq!(loaded.integrity_hash(), from_text.integrity_hash());
        assert_eq!(loaded.public, from_text.public);

        let mut forged = value.clone();
        forged["log"]["log_version"] = serde_json::json!(999);
        let from_value = Game::load_value(&forged).expect_err("forged state must fail");
        let from_text = Game::load_json(&serde_json::to_string(&forged).unwrap())
            .expect_err("forged state must fail");
        assert_eq!(from_value, from_text);
    }

    #[test]
    fn load_value_migrates_legacy_top_level_well_and_card_uses_like_load_json() {
        let game = Game::new(Config {
            seed: 11,
            additional_action_space_enabled: false,
            players: 2,
        });
        let saved = game.save_json().expect("save_json");
        let mut value: serde_json::Value = serde_json::from_str(&saved).expect("parse value");
        value["well_food_schedule"] = serde_json::json!({ "3": [0] });
        value["card_uses"] = serde_json::json!({ "A001": 1 });
        value["public"]["well_food_schedule"] = serde_json::json!({});
        value["public"]["card_uses"] = serde_json::json!({});
        let err = Game::load_value(&value).expect_err("migrated state differs from replay");
        assert!(
            err.contains("replay") || err.contains("integrity"),
            "unexpected error: {err}"
        );
    }
}

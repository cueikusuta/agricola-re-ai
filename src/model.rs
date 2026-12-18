//! Public model types and private game state. No card text is bundled.
use crate::card_stack::{CardStackMode, CardStackRegistry};
use crate::cards::{CardDefinition, CardSet, CardState};
use crate::engine::is_bake_bread_detail;
use crate::harvest::HarvestDetailPolicy;
use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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
fn good_from_debug_name(name: &str) -> Result<Good, String> {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supply {
    pub wood: u32,
    pub clay: u32,
    pub reed: u32,
    pub stone: u32,
    pub food: u32,
    pub grain: u32,
    pub vegetable: u32,
}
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
    /// C016 畑の柵 (Field Fences): one-shot flag — the next fencing action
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
    /// D036: whether any sheep were converted to food during the game.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub sheep_converted_to_food: bool,
    /// E033 ビーバーの巣 (Beaver Colony): one pasture with a stable must stay
    /// empty of animals until game end.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub must_have_empty_stable_pasture: bool,
    /// E036 ハーブ園 (Herbal Garden): at least this many pastures must stay
    /// empty of animals until game end.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub must_have_empty_pasture: u32,
    /// C035 ランタンの家 (Lantern House): cards left in hand at scoring
    /// (-1 point each). Maintained by the card-zone move helpers.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub hand_size: u32,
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
    /// E012 家畜の寝床: +2 animals per pasture that contains a stable.
    #[serde(default)]
    pub pasture_with_stable_bonus: u32,
    /// B115 板金工の親方: extra crops placed on each sown field.
    #[serde(default)]
    pub extra_sow_crop_per_field: u32,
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
    /// C108 居候 (Layabout) one-shot skip flag for the next harvest.
    /// Excluded from `PlayerHashMaterialV5` and skipped when unarmed for
    /// `LOG_VERSION=5` compatibility.
    #[serde(default, skip_serializing_if = "Player::c108_skip_is_unarmed")]
    pub c108_next_harvest_skip: crate::field_crop_batch3_ops::C108NextHarvestSkip,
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
    /// A123 梁打ち (Frame Builder): when building a clay/stone room (once per room)
    /// or renovating to clay/stone (once per action), may replace 2 clay or 2 stone
    /// with 1 wood. Excluded from `PlayerHashMaterialV5` and skipped when false so
    /// `LOG_VERSION=5` `state_hash`, saves, and MCTS digests stay byte-identical.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub frame_builder_substitution: bool,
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

impl Player {
    pub fn new(id: usize, food: u32) -> Self {
        let mut farm = vec![Cell::default(); FARM_CELLS];
        farm[0].tile = Tile::Room;
        farm[5].tile = Tile::Room;
        Self {
            id,
            family: 2,
            newborns: 0,
            house: House::Wood,
            supply: Supply {
                food,
                ..Supply::default()
            },
            farm,
            pastures: vec![],
            pet: None,
            fences: BTreeSet::new(),
            fences_paid: 0,
            improvements: vec![],
            played_cards: vec![],
            work_phase_used_spaces: BTreeSet::new(),
            card_points: 0,
            bonus_points: 0,
            animal_acquisition_bonus_points: 0,
            animal_acquisition_bonus_fired: BTreeSet::new(),
            pasture_capacity_bonus: 0,
            free_fence_wood: 0,
            improvement_wood_discount: 0,
            wooden_room_cost: None,
            room_material_cost: None,
            major_stone_discount_by_rooms: false,
            stone_cost_discount: 0,
            stone_room_cost_discount: 0,
            extra_housing: 0,
            bassinet_first_occupied_used: false,
            has_sleeping_corner: false,
            has_homekeeper: false,
            has_conservator: false,
            first_renovation_stone: None,
            renovation_reed_discount: 0,
            begging: 0,
            future_building_site: false,
            palisade_perimeter_fences: false,
            perimeter_fence_wood_substitutions: 0,
            free_outer_edge_fences: false,
            free_field_fences_once: false,
            timber_shingle_maker: false,
            has_discarded_from_hand: false,
            sheep_gained_excluding_breeding: 0,
            sheep_converted_to_food: false,
            must_have_empty_stable_pasture: false,
            must_have_empty_pasture: 0,
            hand_size: 0,
            prohibit_hand_discard: false,
            orthogonal_adjacent_wood: false,
            field_goods_before_final_harvest: None,
            vegetable_only_fields: BTreeSet::new(),
            round_space_deliveries: BTreeMap::new(),
            card_animal_holdings: Vec::new(),
            card_fields: Vec::new(),
            feeding_phases_completed: 0,
            pasture_without_stable_bonus: 0,
            lawn_fertilizer_size_one: false,
            unfenced_stable_bonus: 0,
            pasture_with_stable_bonus: 0,
            extra_sow_crop_per_field: 0,
            sheep_breeding_requirement: None,
            cost_substitutions: Vec::new(),
            card_play_rounds: BTreeMap::new(),
            renovation_forbidden: false,
            card_housing_latches: BTreeSet::new(),
            stables_removed_from_stock: 0,
            last_sow_payload: None,
            special_ops: crate::card_special_ops::CardSpecialOpsState::default(),
            alternative_action_rules: Vec::new(),
            major_access_rules: Vec::new(),
            occupation_cost_substitutions: Vec::new(),
            room_construction_cost_rules: Vec::new(),
            room_renovation_triggers: Vec::new(),
            before_pay_occupation_rules: Vec::new(),
            board_space_occ_payment_rules: Vec::new(),
            space_scoped_discounts: Vec::new(),
            flexible_cost_substitutions: Vec::new(),
            sow_yield_delta: 0,
            c108_next_harvest_skip: crate::field_crop_batch3_ops::C108NextHarvestSkip::default(),
            round_gated_gain_rules: Vec::new(),
            same_good_accumulation_rules: Vec::new(),
            per_animal_gained_rules: Vec::new(),
            accumulation_threshold_rules: Vec::new(),
            action_prohibitions: Vec::new(),
            conditional_housing_rules: Vec::new(),
            temporary_housing_rules: Vec::new(),
            cost_waivers: Vec::new(),
            future_delivery_windows: crate::future_delivery_ops::FutureDeliveryWindowState::default(
            ),
            action_timing_rules: Vec::new(),
            played_card_rounds: BTreeMap::new(),
            field_sow_special: crate::field_sow_special_ops::FieldSowSpecialState::default(),
            frame_builder_substitution: false,
        }
    }

    fn c108_skip_is_unarmed(skip: &crate::field_crop_batch3_ops::C108NextHarvestSkip) -> bool {
        !skip.armed
    }

    // D117 is the only grouped wood-to-food substitution on improvements.
    // Its typed registration keeps it separate from one-for-one rules.
    pub(crate) fn wood_expert_discount(&self, scope: CostSubstitutionScope) -> bool {
        scope == CostSubstitutionScope::ImprovementCost
            && self
                .flexible_cost_substitutions
                .iter()
                .any(|rule| rule.source_card == "D117")
    }

    /// Resolve a post-discount cost map using either an explicit player-chosen
    /// [`CostSubstitutionPlan`] (`Some(plan)`) or the deterministic automatic
    /// shortfall-only fallback (`None`).
    ///
    /// When `plan` is `Some(plan)`:
    /// - Every entry must have `amount > 0` and `material_from != material_to`.
    /// - Duplicate `(material_from, material_to)` pairs are rejected.
    /// - Total substituted units per `material_from` must not exceed the base cost
    ///   of `material_from` (no chained substitutions).
    /// - Each entry must be authorized by active `CostSubstitutionRule`s for `scope`
    ///   without exceeding their `max_per_action` caps.
    /// - Resulting net payment must be affordable from `self.supply`.
    pub fn resolve_cost_with_substitution_plan(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
        plan: Option<&CostSubstitutionPlan>,
    ) -> Result<BTreeMap<Good, u32>, String> {
        let Some(plan) = plan else {
            return self
                .resolve_cost_with_substitutions_auto(scope, base_costs)
                .ok_or_else(|| "insufficient goods to pay cost".to_string());
        };
        let mut actual_payment: BTreeMap<Good, u32> = base_costs
            .iter()
            .filter(|(_, &amount)| amount > 0)
            .map(|(&good, &amount)| (good, amount))
            .collect();
        if !plan.substitutions.is_empty() {
            let mut base_remaining = actual_payment.clone();
            let mut rule_remaining: Vec<Option<u32>> = self
                .cost_substitutions
                .iter()
                .map(|r| r.max_per_action)
                .collect();
            let mut seen_pairs = BTreeSet::<(Good, Good)>::new();
            for entry in &plan.substitutions {
                if entry.amount == 0 {
                    return Err("cost substitution amount must be positive".into());
                }
                if entry.material_from == entry.material_to {
                    return Err("cost substitution source and target goods must differ".into());
                }
                if !seen_pairs.insert((entry.material_from, entry.material_to)) {
                    return Err("duplicate cost substitution pair in plan".into());
                }
                let base_avail = base_remaining
                    .get(&entry.material_from)
                    .copied()
                    .unwrap_or(0);
                if entry.amount > base_avail {
                    return Err(format!(
                        "cannot substitute {} {:?}: only {} {:?} in base cost",
                        entry.amount, entry.material_from, base_avail, entry.material_from
                    ));
                }
                let grouped_wood = self.wood_expert_discount(scope)
                    && entry.material_from == Good::Wood
                    && entry.material_to == Good::Food;
                let mut needed = entry.amount;
                let mut matched_any = grouped_wood;
                if grouped_wood {
                    needed = needed.saturating_sub(2);
                } else {
                    for (idx, rule) in self.cost_substitutions.iter().enumerate() {
                        if rule.scope != scope
                            || rule.material_from != entry.material_from
                            || rule.material_to != entry.material_to
                        {
                            continue;
                        }
                        matched_any = true;
                        match rule_remaining[idx] {
                            None => {
                                needed = 0;
                                break;
                            }
                            Some(rem) => {
                                let take = needed.min(rem);
                                rule_remaining[idx] = Some(rem - take);
                                needed -= take;
                                if needed == 0 {
                                    break;
                                }
                            }
                        }
                    }
                }
                if !matched_any {
                    return Err(format!(
                        "no active {:?} substitution rule allows {:?} -> {:?}",
                        scope, entry.material_from, entry.material_to
                    ));
                }
                if needed > 0 {
                    return Err(format!(
                        "cost substitution {:?} -> {:?} exceeds active per-action cap",
                        entry.material_from, entry.material_to
                    ));
                }
                base_remaining.insert(entry.material_from, base_avail - entry.amount);
                let cur_from = actual_payment
                    .get(&entry.material_from)
                    .copied()
                    .unwrap_or(0);
                let new_from = cur_from - entry.amount;
                if new_from == 0 {
                    actual_payment.remove(&entry.material_from);
                } else {
                    actual_payment.insert(entry.material_from, new_from);
                }
                let to_entry = actual_payment.entry(entry.material_to).or_default();
                *to_entry = to_entry
                    .checked_add(if grouped_wood { 1 } else { entry.amount })
                    .ok_or_else(|| "cost substitution payment overflow".to_string())?;
            }
        }
        for (&good, &needed) in &actual_payment {
            let avail = self.supply.get(good);
            if avail < needed {
                return Err(format!(
                    "insufficient {good:?} to pay cost: need {needed}, have {avail}"
                ));
            }
        }
        Ok(actual_payment)
    }

    /// Enumerate all legal, deterministic [`CostSubstitutionPlan`]s for `base_costs`
    /// under `scope`, `self.cost_substitutions`, and `self.supply`.
    pub fn enumerate_cost_substitution_plans(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Vec<CostSubstitutionPlan> {
        let mut plans = Vec::new();
        let empty = CostSubstitutionPlan::default();
        if self
            .resolve_cost_with_substitution_plan(scope, base_costs, Some(&empty))
            .is_ok()
        {
            plans.push(empty);
        }
        // Collect unique (material_from, material_to) pairs applicable to `scope` and `base_costs`.
        let mut pairs = BTreeSet::<(Good, Good)>::new();
        for rule in &self.cost_substitutions {
            if rule.scope == scope
                && rule.material_from != rule.material_to
                && base_costs.get(&rule.material_from).copied().unwrap_or(0) > 0
            {
                pairs.insert((rule.material_from, rule.material_to));
            }
        }
        if self.wood_expert_discount(scope) && base_costs.get(&Good::Wood).copied().unwrap_or(0) > 0
        {
            pairs.insert((Good::Wood, Good::Food));
        }
        let pair_list: Vec<(Good, Good)> = pairs.into_iter().collect();
        if pair_list.is_empty() {
            return plans;
        }
        struct EnumerateDfsCtx<'a> {
            player: &'a Player,
            scope: CostSubstitutionScope,
            base_costs: &'a BTreeMap<Good, u32>,
            pairs: &'a [(Good, Good)],
            base_rem: BTreeMap<Good, u32>,
            current: Vec<CostSubstitutionEntry>,
            out: Vec<CostSubstitutionPlan>,
        }
        fn dfs(ctx: &mut EnumerateDfsCtx<'_>, idx: usize) {
            if idx == ctx.pairs.len() {
                if !ctx.current.is_empty() {
                    let candidate = CostSubstitutionPlan::new(ctx.current.clone());
                    if ctx
                        .player
                        .resolve_cost_with_substitution_plan(
                            ctx.scope,
                            ctx.base_costs,
                            Some(&candidate),
                        )
                        .is_ok()
                    {
                        ctx.out.push(candidate);
                    }
                }
                return;
            }
            // Branch 0: do not use pair `idx`.
            dfs(ctx, idx + 1);
            let (from, to) = ctx.pairs[idx];
            let rem_from = ctx.base_rem.get(&from).copied().unwrap_or(0);
            let cap_sum: u32 = ctx
                .player
                .cost_substitutions
                .iter()
                .filter(|r| r.scope == ctx.scope && r.material_from == from && r.material_to == to)
                .fold(0u32, |acc, r| match r.max_per_action {
                    None => u32::MAX,
                    Some(c) => acc.saturating_add(c),
                });
            let max_amt = if from == Good::Wood
                && to == Good::Food
                && ctx.player.wood_expert_discount(ctx.scope)
            {
                rem_from.min(2)
            } else {
                rem_from.min(cap_sum).min(ctx.player.supply.get(to))
            };
            for amt in 1..=max_amt {
                ctx.base_rem.insert(from, rem_from - amt);
                ctx.current.push(CostSubstitutionEntry {
                    material_from: from,
                    material_to: to,
                    amount: amt,
                });
                dfs(ctx, idx + 1);
                ctx.current.pop();
                ctx.base_rem.insert(from, rem_from);
            }
        }
        let base_rem: BTreeMap<Good, u32> = base_costs
            .iter()
            .filter(|(_, &v)| v > 0)
            .map(|(&g, &v)| (g, v))
            .collect();
        let mut ctx = EnumerateDfsCtx {
            player: self,
            scope,
            base_costs,
            pairs: &pair_list,
            base_rem,
            current: Vec::new(),
            out: plans,
        };
        dfs(&mut ctx, 0);
        ctx.out
    }

    /// Resolve a post-discount cost map using active `CostSubstitutionRule`s for `scope`.
    ///
    /// Primary `material_from` goods are paid from `self.supply` first; any shortfall is
    /// covered by matching rules using remaining `material_to` supply without double-spending
    /// goods already committed to primary costs or earlier substitutions. Returns `None` if
    /// the cost cannot be paid in full.
    pub fn resolve_cost_with_substitutions(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Option<BTreeMap<Good, u32>> {
        self.resolve_cost_with_substitutions_auto(scope, base_costs)
    }

    fn resolve_cost_with_substitutions_auto(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Option<BTreeMap<Good, u32>> {
        let wood_expert = self.wood_expert_discount(scope);
        if self.cost_substitutions.is_empty() && !wood_expert {
            return base_costs
                .iter()
                .all(|(&good, &amount)| self.supply.get(good) >= amount)
                .then(|| base_costs.clone());
        }
        let mut remaining_supply = self.supply.clone();
        let mut actual_payment = BTreeMap::<Good, u32>::new();
        let mut shortfalls = BTreeMap::<Good, u32>::new();
        for (&good, &amount) in base_costs {
            if amount == 0 {
                continue;
            }
            let avail = remaining_supply.get(good);
            let primary = amount.min(avail);
            if primary > 0 {
                remaining_supply.set(good, avail - primary);
                *actual_payment.entry(good).or_default() += primary;
            }
            if amount > primary {
                shortfalls.insert(good, amount - primary);
            }
        }
        for (missing_good, mut shortfall) in shortfalls {
            if wood_expert && missing_good == Good::Wood && remaining_supply.food > 0 {
                // Printed food was reserved above. Pay the single extra food
                // here without discarding any other applicable substitutions.
                remaining_supply.pay(Good::Food, 1).ok()?;
                let food = actual_payment.entry(Good::Food).or_default();
                *food = food.checked_add(1)?;
                shortfall = shortfall.saturating_sub(2);
            }
            for rule in &self.cost_substitutions {
                if rule.scope != scope || rule.material_from != missing_good {
                    continue;
                }
                let avail = remaining_supply.get(rule.material_to);
                let cap = rule.max_per_action.unwrap_or(u32::MAX);
                let used = shortfall.min(avail).min(cap);
                if used > 0 {
                    remaining_supply.set(rule.material_to, avail - used);
                    let entry = actual_payment.entry(rule.material_to).or_default();
                    *entry = entry.checked_add(used)?;
                    shortfall -= used;
                }
                if shortfall == 0 {
                    break;
                }
            }
            if shortfall > 0 {
                return None;
            }
        }
        Some(actual_payment)
    }

    /// Pay `base_costs` from `self.supply`, applying either an explicit
    /// [`CostSubstitutionPlan`] or the automatic shortfall-only fallback.
    pub fn pay_with_substitution_plan(
        &mut self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
        plan: Option<&CostSubstitutionPlan>,
    ) -> Result<(), String> {
        let resolved = self.resolve_cost_with_substitution_plan(scope, base_costs, plan)?;
        for (good, amount) in resolved {
            self.supply.pay(good, amount)?;
        }
        Ok(())
    }

    /// Pay `base_costs` from `self.supply`, applying any active cost-substitution rules
    /// matching `scope`.
    pub fn pay_with_substitutions(
        &mut self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Result<(), String> {
        self.pay_with_substitution_plan(scope, base_costs, None)
    }

    /// Total fence segments affordable from wood, free fence wood, and any active
    /// `FenceBuilding` cost substitutions (e.g. A016 Rammed Clay: clay for wood).
    pub fn fence_material_budget(&self) -> u32 {
        let mut budget = self.supply.wood.saturating_add(self.free_fence_wood);
        if self.cost_substitutions.is_empty() {
            return budget;
        }
        let mut remaining_supply = self.supply.clone();
        remaining_supply.wood = 0;
        for rule in &self.cost_substitutions {
            if rule.scope != CostSubstitutionScope::FenceBuilding
                || rule.material_from != Good::Wood
            {
                continue;
            }
            let avail = remaining_supply.get(rule.material_to);
            let cap = rule.max_per_action.unwrap_or(u32::MAX);
            let usable = avail.min(cap);
            if usable > 0 {
                remaining_supply.set(rule.material_to, avail - usable);
                budget = budget.saturating_add(usable);
            }
        }
        budget
    }

    /// Schedule one delivery on a future round space for a played card
    /// (`place_on_round_spaces`). Rounds past the last one (14) are dropped
    /// and zero-amount goods are not stored, so nothing is ever scheduled
    /// for a round that never starts or grants nothing.
    pub fn schedule_round_space_delivery(
        &mut self,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
    ) {
        if round == 0 || round > 14 {
            return;
        }
        if matches!(
            payload,
            RoundSpacePayload::Good { amount: 0, .. } | RoundSpacePayload::Animal { amount: 0, .. }
        ) {
            return;
        }
        if payload == RoundSpacePayload::Stable && self.stables_budget_used() >= 4 {
            return;
        }
        self.round_space_deliveries
            .entry(round)
            .or_default()
            .push(RoundSpaceDelivery {
                card_id: card_id.to_owned(),
                payload,
                action: None,
            });
    }

    /// Reserve material belonging to the player. Unlike ordinary scheduled
    /// grants, goods are removed from stock at placement time. The round must
    /// still be in the future, and a stable must exist in the owner's supply.
    /// Failure leaves both stock and the schedule unchanged.
    pub fn reserve_round_space_delivery(
        &mut self,
        current_round: u8,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
    ) -> Result<(), String> {
        if round <= current_round || round > 14 || card_id.is_empty() {
            return Err("invalid future round reservation".into());
        }
        match payload {
            RoundSpacePayload::Good { good, amount } => {
                if amount == 0 {
                    return Err("zero-sized reservation".into());
                }
                self.supply.pay(good, amount)?;
            }
            RoundSpacePayload::Stable if self.stables_budget_used() >= 4 => {
                return Err("no stable in supply".into());
            }
            _ => {}
        }
        self.schedule_round_space_delivery(round, card_id, payload);
        Ok(())
    }

    /// Reserve an owned piece together with the action to offer on its round.
    pub fn reserve_round_space_action(
        &mut self,
        current_round: u8,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
        action: RoundSpaceAction,
    ) -> Result<(), String> {
        Self::check_round_space_action(payload, &action)?;
        self.reserve_round_space_delivery(current_round, round, card_id, payload)?;
        self.round_space_deliveries
            .get_mut(&round)
            .and_then(|entries| entries.last_mut())
            .expect("successful reservation inserted an entry")
            .action = Some(action);
        Ok(())
    }

    /// Place a bank-supplied grant and its action on a future round.
    pub fn schedule_round_space_grant_action(
        &mut self,
        current_round: u8,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
        action: RoundSpaceAction,
    ) -> Result<(), String> {
        Self::check_round_space_action(payload, &action)?;
        if round <= current_round
            || round > 14
            || card_id.is_empty()
            || matches!(
                payload,
                RoundSpacePayload::Good { amount: 0, .. }
                    | RoundSpacePayload::Animal { amount: 0, .. }
            )
            || matches!(payload, RoundSpacePayload::Stable)
        {
            return Err("invalid bank-supplied round-space grant".into());
        }
        self.schedule_round_space_delivery(round, card_id, payload);
        self.round_space_deliveries
            .get_mut(&round)
            .and_then(|entries| entries.last_mut())
            .expect("valid grant inserted an entry")
            .action = Some(action);
        Ok(())
    }

    fn check_round_space_action(
        payload: RoundSpacePayload,
        action: &RoundSpaceAction,
    ) -> Result<(), String> {
        let compatible = matches!(
            (&payload, &action),
            (RoundSpacePayload::Stable, RoundSpaceAction::BuildStable)
                | (RoundSpacePayload::Room, RoundSpaceAction::BuildRoom { .. })
                | (RoundSpacePayload::FieldTile, RoundSpaceAction::Plow { .. })
                | (
                    RoundSpacePayload::Good { .. } | RoundSpacePayload::Marker,
                    RoundSpaceAction::ChooseAction { .. }
                )
        );
        if !compatible
            || matches!(&action, RoundSpaceAction::ChooseAction { options } if options.is_empty())
        {
            return Err("incompatible round-space payload and action".into());
        }
        Ok(())
    }

    /// Built stables and pieces reserved on round spaces both consume supply.
    pub fn stables_committed(&self) -> usize {
        self.occupied_stables()
            + self
                .round_space_deliveries
                .values()
                .flatten()
                .filter(|entry| entry.payload == RoundSpacePayload::Stable)
                .count()
    }

    /// Total stables accounted for against the personal 4-stable limit:
    /// built stables + future-round reserved stables + stables permanently
    /// removed from stock (`docs/vocab-design/fence-stable-livestock-six-cards.md` D-4).
    pub fn stables_budget_used(&self) -> usize {
        self.stables_committed() + self.stables_removed_from_stock
    }

    /// Personal stock stables still available to build, reserve, or remove.
    pub fn stables_remaining_in_stock(&self) -> usize {
        4usize.saturating_sub(self.stables_budget_used())
    }

    /// Permanently remove `count` stables from the player's personal stock
    /// (`D-4`). Fails closed without mutating state if fewer than `count`
    /// stables remain in stock.
    pub fn remove_stables_from_stock(&mut self, count: usize) -> Result<(), String> {
        if self.stables_budget_used().saturating_add(count) > 4 {
            return Err("not enough stables in personal stock".into());
        }
        self.stables_removed_from_stock += count;
        Ok(())
    }

    /// Return built stables on `cells` from the farmyard back to the player's
    /// personal supply, optionally granting `gain_per_stable` per returned
    /// stable (`D-4` / §5.5).
    ///
    /// Atomic and fail-closed: rejects invalid/duplicate cells, cells without
    /// a stable, unenclosed stables currently holding an animal, or any
    /// removal that would leave a pasture over capacity.
    pub fn return_stables_to_supply(
        &mut self,
        cells: &[usize],
        gain_per_stable: Option<(Good, u32)>,
    ) -> Result<usize, String> {
        if cells.is_empty() {
            return Ok(0);
        }
        let mut candidate = self.clone();
        let mut seen = BTreeSet::new();
        for &cell in cells {
            if cell >= FARM_CELLS {
                return Err("stable cell index out of range".into());
            }
            if !seen.insert(cell) {
                return Err("duplicate stable cell".into());
            }
            if !candidate.farm[cell].stable {
                return Err("cell has no stable to return".into());
            }
            if candidate.farm[cell].stable_animal.is_some() {
                return Err("cannot return an unenclosed stable holding an animal".into());
            }
            candidate.farm[cell].stable = false;
        }
        for pasture in &candidate.pastures {
            if pasture.quantity > candidate.pasture_capacity(pasture) {
                return Err("returning stable would exceed pasture capacity".into());
            }
        }
        if let Some((good, amount)) = gain_per_stable {
            let total = amount.saturating_mul(cells.len() as u32);
            if total > 0 {
                candidate.supply.gain(good, total);
            }
        }
        *self = candidate;
        Ok(cells.len())
    }

    fn usize_is_zero(n: &usize) -> bool {
        *n == 0
    }
    /// Keep LOG_VERSION=5 `state_hash` stable for games where no card has
    /// granted bonus points yet: `bonus_points` is omitted from
    /// serialization while zero, so old fixtures and pre-B132 replays hash
    /// identically once the field stays unused.
    fn bonus_points_is_zero(p: &i32) -> bool {
        *p == 0
    }

    fn fences_paid_is_zero(f: &u32) -> bool {
        *f == 0
    }

    /// Total number of fence materials currently committed from the 15-fence
    /// personal supply (built fences on the farm plus fences paid to cards).
    pub fn fence_budget_used(&self) -> usize {
        self.fences.len().saturating_add(self.fences_paid as usize)
    }

    /// Whether a proposed final layout can coexist with pieces already spent.
    pub(crate) fn fence_layout_fits(&self, built_count: usize) -> bool {
        built_count.saturating_add(self.fences_paid as usize) <= 15
    }

    /// Remaining fence pieces available from the 15-fence personal supply.
    pub fn fence_materials_remaining(&self) -> u32 {
        15usize.saturating_sub(self.fence_budget_used()) as u32
    }

    /// Pay `amount` fence pieces from the player's 15-fence personal supply.
    pub fn pay_fence_materials(&mut self, amount: u32) -> Result<(), String> {
        if self.fence_materials_remaining() < amount {
            return Err("not enough fence materials remaining".into());
        }
        self.fences_paid = self
            .fences_paid
            .checked_add(amount)
            .ok_or("fences_paid overflow")?;
        Ok(())
    }

    pub fn rooms(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Room))
            .count()
    }
    /// Count physical field tiles placed on the 15-cell farmyard (excludes virtual card fields).
    pub fn farm_fields(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count()
    }
    /// Sum `counts_as_fields` across all virtual card fields (`V14_CARD_AS_FIELD`).
    pub fn card_field_count(&self) -> usize {
        self.card_fields
            .iter()
            .map(|cf| cf.counts_as_fields())
            .sum()
    }
    /// Total goods currently sitting on virtual card fields.
    pub fn total_card_field_goods(&self) -> u32 {
        self.card_fields.iter().map(|cf| cf.total_goods()).sum()
    }
    /// Whether wheat is growing on this player's farm or virtual card fields.
    /// Unplanted grain in supply does not qualify.
    pub(crate) fn has_growing_wheat_field(&self) -> bool {
        self.farm.iter().any(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1..,
                }
            )
        }) || self
            .card_fields
            .iter()
            .any(|field| field.crop_total(crate::card_field::CardFieldCrop::Grain) > 0)
    }

    pub fn fields(&self) -> usize {
        self.farm_fields() + self.card_field_count()
    }
    /// Plow one field on the first valid empty tile.
    /// Returns Ok(()) on success, Err if no valid spot.
    pub fn plow_field(&mut self) -> Result<(), String> {
        // Find first empty tile that can be a field (adjacent to existing farm field or any if no farm fields)
        let has_fields = self.farm_fields() > 0;
        for i in 0..FARM_CELLS {
            if matches!(self.farm[i].tile, Tile::Empty)
                && !self.farm[i].stable
                && (!has_fields
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(self.farm[j].tile, Tile::Field { .. })))
            {
                self.farm[i].tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
                return Ok(());
            }
        }
        Err("no valid field spot".into())
    }
    pub fn occupied_stables(&self) -> usize {
        self.farm.iter().filter(|c| c.stable).count()
    }
    pub fn animal_count(&self, kind: Animal) -> u32 {
        let in_pastures: u32 = self
            .pastures
            .iter()
            .filter(|p| p.animal == Some(kind))
            .map(|p| p.quantity)
            .sum();
        in_pastures
            + self
                .farm
                .iter()
                .filter(|c| c.stable_animal == Some(kind))
                .count() as u32
            + self
                .farm
                .iter()
                .filter(|c| c.stable_animal == Some(kind))
                .map(|c| c.stable_extra)
                .sum::<u32>()
            + self
                .card_animal_holdings
                .iter()
                .flat_map(|holding| holding.animals.iter())
                .filter(|a| **a == kind)
                .count() as u32
            + u32::from(self.pet == Some(kind))
    }
    /// Remove animals in pasture order, without changing the enclosures.
    /// A shortage leaves all livestock unchanged. Other housing is not
    /// touched by this pasture-only operation.
    pub fn remove_animals(&mut self, kind: Animal, count: u32) -> Result<(), String> {
        if count == 0 {
            return Ok(());
        }
        let available = self
            .pastures
            .iter()
            .filter(|pasture| pasture.animal == Some(kind))
            .fold(0u32, |total, pasture| {
                total.saturating_add(pasture.quantity)
            });
        if available < count {
            return Err("not enough animals to remove".into());
        }

        let mut remaining = count;
        for pasture in &mut self.pastures {
            if pasture.animal != Some(kind) {
                continue;
            }
            let take = remaining.min(pasture.quantity);
            pasture.quantity -= take;
            remaining -= take;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
            if remaining == 0 {
                break;
            }
        }
        Ok(())
    }
    /// Total animals on this farm, all species combined (card holdings,
    /// pastures, unfenced stables and the pet).
    pub fn animal_total(&self) -> u32 {
        [Animal::Sheep, Animal::Boar, Animal::Cattle]
            .into_iter()
            .map(|kind| self.animal_count(kind))
            .sum()
    }
    pub fn pasture_capacity(&self, p: &Pasture) -> u32 {
        let stables = p.cells.iter().filter(|&&i| self.farm[i].stable).count();
        let base = if self.lawn_fertilizer_size_one && p.cells.len() == 1 {
            3u32.saturating_mul(1u32 << stables)
        } else {
            (2 * p.cells.len() as u32).saturating_mul(1u32 << stables)
        };
        let bonus = if stables == 0 {
            self.pasture_without_stable_bonus
        } else {
            self.pasture_with_stable_bonus
        };
        base.saturating_add(bonus)
            .saturating_add(self.pasture_capacity_bonus)
    }
    /// How many animals one unfenced stable can hold: 1 by the base rule,
    /// raised by E012 家畜の寝床 (and later C089 厩の親方 for one chosen stable).
    pub fn unfenced_stable_capacity(&self) -> u32 {
        1 + self.unfenced_stable_bonus
    }
    /// Sheep required for one sheep birth in the breeding phase: 2 by the
    /// base rule, 1 while E084 ドリーの母 is played.
    pub fn sheep_breeding_threshold(&self) -> u32 {
        self.sheep_breeding_requirement.unwrap_or(2)
    }
    /// Number of harvest sites that will yield their final unit of this crop.
    pub(crate) fn fields_with_last_crop(&self, kind: Crop) -> u32 {
        let farm = self.farm.iter().filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(crop),
                    remaining: 1,
                } if crop == kind
            )
        });
        let card_crop = match kind {
            Crop::Grain => crate::card_field::CardFieldCrop::Grain,
            Crop::Vegetable => crate::card_field::CardFieldCrop::Vegetable,
        };
        let card_fields = self
            .card_fields
            .iter()
            .flat_map(|field| field.slots.iter().flatten())
            .filter(|planting| planting.crop == card_crop && planting.remaining == 1);
        (farm.count() + card_fields.count()) as u32
    }

    pub fn total_crop(&self, kind: Crop) -> u32 {
        let in_supply = match kind {
            Crop::Grain => self.supply.grain,
            Crop::Vegetable => self.supply.vegetable,
        };
        in_supply
            + self
                .farm
                .iter()
                .map(|c| match c.tile {
                    Tile::Field {
                        crop: Some(x),
                        remaining,
                    } if x == kind => remaining as u32,
                    _ => 0,
                })
                .sum::<u32>()
            + self
                .card_fields
                .iter()
                .map(|cf| {
                    let target = match kind {
                        Crop::Grain => crate::card_field::CardFieldCrop::Grain,
                        Crop::Vegetable => crate::card_field::CardFieldCrop::Vegetable,
                    };
                    cf.crop_total(target)
                })
                .sum::<u32>()
    }
    /// A085 Homekeeper: returns 1 if the player has the Homekeeper occupation
    /// and has at least one clay or stone room orthogonally adjacent to both
    /// a field and a pasture. Only one such room counts.
    pub fn homekeeper_extra_capacity(&self) -> u8 {
        if !self.has_homekeeper {
            return 0;
        }
        for (i, cell) in self.farm.iter().enumerate() {
            if matches!(cell.tile, Tile::Room) && self.house != House::Wood {
                let neighbors = neighbors(i);
                let has_field = neighbors
                    .iter()
                    .any(|&j| matches!(self.farm[j].tile, Tile::Field { .. }));
                let has_pasture = neighbors
                    .iter()
                    .any(|&j| matches!(self.farm[j].tile, Tile::Pasture { .. }));
                if has_field && has_pasture {
                    return 1;
                }
            }
        }
        0
    }

    /// D-3 (`docs/vocab-design/housing-and-renovation-exceptions.md`): single source of
    /// truth for person-housing capacity, combining built rooms, permanent bonuses
    /// (`extra_housing`), live derived room bonuses (`homekeeper_extra_capacity`), and
    /// active card-housing latches (`card_housing_latches`). Distinct from [`Self::rooms`],
    /// which counts physical room tiles for renovation cost and end-game scoring.
    pub fn housing_capacity(&self) -> usize {
        self.rooms()
            + usize::from(self.extra_housing)
            + usize::from(self.homekeeper_extra_capacity())
            + self.card_housing_latches.len()
    }

    /// D-4: latch `card_id` as an active card-housing slot (idempotent).
    pub fn grant_card_housing(&mut self, card_id: &str) {
        self.card_housing_latches.insert(card_id.to_owned());
    }

    /// D-4: remove `card_id` from active card-housing latches (e.g. expiring card housing).
    pub fn revoke_card_housing(&mut self, card_id: &str) -> bool {
        self.card_housing_latches.remove(card_id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Improvement {
    Fireplace2,
    Fireplace3,
    Hearth4,
    Hearth5,
    ClayOven,
    StoneOven,
    Well,
    Joinery,
    Pottery,
    Basketry,
}
impl Improvement {
    pub const ALL: [Self; 10] = [
        Self::Fireplace2,
        Self::Fireplace3,
        Self::Hearth4,
        Self::Hearth5,
        Self::ClayOven,
        Self::StoneOven,
        Self::Well,
        Self::Joinery,
        Self::Pottery,
        Self::Basketry,
    ];
    pub fn points(self) -> i32 {
        match self {
            Self::Fireplace2 | Self::Fireplace3 | Self::Hearth4 | Self::Hearth5 => 1,
            Self::ClayOven | Self::Joinery | Self::Pottery | Self::Basketry => 2,
            Self::StoneOven => 3,
            Self::Well => 4,
        }
    }
    pub fn cost(self) -> Vec<(Good, u32)> {
        match self {
            Self::Fireplace2 => vec![(Good::Clay, 2)],
            Self::Fireplace3 => vec![(Good::Clay, 3)],
            Self::Hearth4 => vec![(Good::Clay, 4)],
            Self::Hearth5 => vec![(Good::Clay, 5)],
            Self::ClayOven => vec![(Good::Clay, 3), (Good::Stone, 1)],
            Self::StoneOven => vec![(Good::Clay, 1), (Good::Stone, 3)],
            Self::Well => vec![(Good::Wood, 1), (Good::Stone, 3)],
            Self::Joinery => vec![(Good::Wood, 2), (Good::Stone, 2)],
            Self::Pottery => vec![(Good::Clay, 2), (Good::Stone, 2)],
            Self::Basketry => vec![(Good::Reed, 2), (Good::Stone, 2)],
        }
    }

    /// Stable, typed identifier for this improvement (used in A023's typed
    /// pending payload instead of a `Debug` string).
    pub fn id(&self) -> &'static str {
        match self {
            Self::Fireplace2 => "Fireplace2",
            Self::Fireplace3 => "Fireplace3",
            Self::Hearth4 => "Hearth4",
            Self::Hearth5 => "Hearth5",
            Self::ClayOven => "ClayOven",
            Self::StoneOven => "StoneOven",
            Self::Well => "Well",
            Self::Joinery => "Joinery",
            Self::Pottery => "Pottery",
            Self::Basketry => "Basketry",
        }
    }
    pub fn is_cooking(self) -> bool {
        matches!(
            self,
            Self::Fireplace2 | Self::Fireplace3 | Self::Hearth4 | Self::Hearth5
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundCard {
    MajorImprovement,
    Fencing,
    GrainUtilization,
    SheepMarket,
    FamilyGrowthWithRoom,
    HouseRedevelopment,
    WesternQuarry,
    VegetableSeeds,
    PigMarket,
    CattleMarket,
    EasternQuarry,
    FamilyGrowthNoRoom,
    Cultivation,
    FarmRedevelopment,
}
impl RoundCard {
    pub const ALL: [Self; 14] = [
        Self::MajorImprovement,
        Self::Fencing,
        Self::GrainUtilization,
        Self::SheepMarket,
        Self::FamilyGrowthWithRoom,
        Self::HouseRedevelopment,
        Self::WesternQuarry,
        Self::VegetableSeeds,
        Self::PigMarket,
        Self::CattleMarket,
        Self::EasternQuarry,
        Self::FamilyGrowthNoRoom,
        Self::Cultivation,
        Self::FarmRedevelopment,
    ];
    pub fn stage(self) -> u8 {
        match self {
            Self::MajorImprovement | Self::Fencing | Self::GrainUtilization | Self::SheepMarket => {
                1
            }
            Self::FamilyGrowthWithRoom | Self::HouseRedevelopment | Self::WesternQuarry => 2,
            Self::VegetableSeeds | Self::PigMarket => 3,
            Self::CattleMarket | Self::EasternQuarry => 4,
            Self::FamilyGrowthNoRoom | Self::Cultivation => 5,
            Self::FarmRedevelopment => 6,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Space {
    Forest,
    ClayPit,
    ReedBank,
    Fishing,
    DayLaborer,
    GrainSeeds,
    Farmland,
    FarmExpansion,
    MeetingPlace,
    Lessons,
    ExtraLessons,
    MajorImprovement,
    Fencing,
    GrainUtilization,
    SheepMarket,
    FamilyGrowthWithRoom,
    HouseRedevelopment,
    WesternQuarry,
    VegetableSeeds,
    PigMarket,
    CattleMarket,
    EasternQuarry,
    FamilyGrowthNoRoom,
    Cultivation,
    FarmRedevelopment,
    Copse,
    ResourceMarket,
    AnimalMarket,
    ModestFamilyGrowth,
    Grove,
    Hollow,
    TravelingPlayers,
}
impl From<RoundCard> for Space {
    fn from(x: RoundCard) -> Self {
        match x {
            RoundCard::MajorImprovement => Self::MajorImprovement,
            RoundCard::Fencing => Self::Fencing,
            RoundCard::GrainUtilization => Self::GrainUtilization,
            RoundCard::SheepMarket => Self::SheepMarket,
            RoundCard::FamilyGrowthWithRoom => Self::FamilyGrowthWithRoom,
            RoundCard::HouseRedevelopment => Self::HouseRedevelopment,
            RoundCard::WesternQuarry => Self::WesternQuarry,
            RoundCard::VegetableSeeds => Self::VegetableSeeds,
            RoundCard::PigMarket => Self::PigMarket,
            RoundCard::CattleMarket => Self::CattleMarket,
            RoundCard::EasternQuarry => Self::EasternQuarry,
            RoundCard::FamilyGrowthNoRoom => Self::FamilyGrowthNoRoom,
            RoundCard::Cultivation => Self::Cultivation,
            RoundCard::FarmRedevelopment => Self::FarmRedevelopment,
        }
    }
}
impl Space {
    pub const BASE: [Self; 9] = [
        Self::Forest,
        Self::ClayPit,
        Self::ReedBank,
        Self::Fishing,
        Self::DayLaborer,
        Self::GrainSeeds,
        Self::Farmland,
        Self::FarmExpansion,
        Self::MeetingPlace,
    ];
    pub fn additional(self) -> bool {
        matches!(
            self,
            Self::Copse | Self::ResourceMarket | Self::AnimalMarket | Self::ModestFamilyGrowth
        )
    }
    /// Spaces printed on the multiplayer boards (occupation-only Lessons
    /// are not playable without cards).
    pub fn regular_for(players: usize) -> Vec<Self> {
        let mut result = Self::BASE.to_vec();
        match players {
            3 => result.extend([Self::Grove, Self::Hollow, Self::ResourceMarket]),
            4 => result.extend([
                Self::Copse,
                Self::Grove,
                Self::Hollow,
                Self::ResourceMarket,
                Self::TravelingPlayers,
            ]),
            _ => {}
        }
        result
    }
    pub fn extra_for(players: usize) -> Vec<Self> {
        match players {
            2 => vec![
                Self::Copse,
                Self::ResourceMarket,
                Self::AnimalMarket,
                Self::ModestFamilyGrowth,
            ],
            3 | 4 => vec![Self::AnimalMarket, Self::ModestFamilyGrowth],
            _ => vec![],
        }
    }
    pub fn additional_for(self, players: usize) -> bool {
        Self::extra_for(players).contains(&self)
    }

    pub fn accumulation_for(self, players: usize) -> Option<(Good, u32)> {
        match self {
            Self::Hollow if players == 4 => Some((Good::Clay, 2)),
            _ => self.accumulation(),
        }
    }
    pub fn accumulation(self) -> Option<(Good, u32)> {
        match self {
            Self::Forest => Some((Good::Wood, 3)),
            Self::ClayPit => Some((Good::Clay, 1)),
            Self::ReedBank => Some((Good::Reed, 1)),
            Self::Fishing | Self::MeetingPlace => Some((Good::Food, 1)),
            Self::SheepMarket | Self::PigMarket | Self::CattleMarket => None,
            Self::WesternQuarry | Self::EasternQuarry => Some((Good::Stone, 1)),
            Self::Copse => Some((Good::Wood, 1)),
            Self::Grove => Some((Good::Wood, 2)),
            Self::Hollow => Some((Good::Clay, 1)),
            Self::TravelingPlayers => Some((Good::Food, 1)),
            _ => None,
        }
    }

    /// True if `self` is an accumulation space (either good accumulation or
    /// animal accumulation) under the given player count and card-set mode.
    /// In card-enabled Revised Edition, `MeetingPlace` does not accumulate food.
    pub fn is_accumulation_space(self, players: usize, cards_enabled: bool) -> bool {
        if matches!(
            self,
            Self::SheepMarket | Self::PigMarket | Self::CattleMarket
        ) {
            return true;
        }
        if self == Self::MeetingPlace && cards_enabled {
            return false;
        }
        self.accumulation_for(players).is_some()
    }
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
    pub additional_action_space_enabled: bool,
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
    /// Per-player deferred worker placements owed later in the current round
    /// (e.g., D053 Tea House / D134 Oyster Eater). Consumed after normal quota
    /// turns finish; cleared at `start_round`. Deliberately excluded from
    /// `PublicStateHashMaterialV5` so v5 hashes stay 100% identical when unused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deferred_placements: Vec<u8>,
    /// Count of non-quota extra worker placements made in the current round
    /// (via `PendingKind::PlaceAdditionalWorker { consume_quota: false, .. }`).
    /// Cleared at `start_round` and excluded from `PublicStateHashMaterialV5`.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub extra_placements: u8,
    /// Returning-home phase & round-end tracking ledger (Issues #633 & #685).
    /// Excluded from `PublicStateHashMaterialV5` so `LOG_VERSION=5` `state_hash`
    /// stays byte-identical while saves and `Observation` carry full fidelity.
    #[serde(
        default,
        skip_serializing_if = "crate::returning_home::ReturningHomeRoundLedger::is_empty"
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
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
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
            }
        }
        available.extend(self.revealed.iter().copied().map(Space::from));
        if additional_action_space_enabled {
            available.extend(Space::extra_for(players));
        }
        available
    }

    /// Number of deferred worker placements currently owed by `player` in this round.
    pub fn deferred_for(&self, player: usize) -> u8 {
        self.deferred_placements.get(player).copied().unwrap_or(0)
    }

    /// Sum of all deferred worker placements owed across all players this round.
    pub fn total_deferred_placements(&self) -> usize {
        self.deferred_placements
            .iter()
            .map(|&n| usize::from(n))
            .sum()
    }

    /// Total remaining worker placements for `player` in the current round:
    /// remaining normal quota plus any deferred placements.
    pub fn remaining_placements(&self, player: usize) -> u8 {
        let normal_remaining = self
            .work_quota
            .get(player)
            .copied()
            .unwrap_or(0)
            .saturating_sub(self.workers_placed.get(player).copied().unwrap_or(0));
        normal_remaining.saturating_add(self.deferred_for(player))
    }

    /// Whether every player has exhausted both normal quota and deferred placements.
    pub fn all_placements_done(&self) -> bool {
        (0..self.players.len()).all(|p| self.remaining_placements(p) == 0)
    }

    /// Defer one normal worker placement for `player` to the post-normal-turn
    /// deferred phase of the current round (foundation for D053/D134).
    ///
    /// Consumes 1 normal turn slot (`workers_placed[player] += 1`), adds 1
    /// deferred placement (`deferred_placements[player] += 1`), and advances
    /// `active_player` if `player` was active.
    pub fn defer_worker_placement(&mut self, player: usize) -> Result<(), String> {
        let n = self.players.len();
        if player >= n {
            return Err("invalid player index for deferred placement".into());
        }
        if self.workers_placed.len() != n || self.work_quota.len() != n {
            return Err("worker array mismatch".into());
        }
        if self.workers_placed[player] >= self.work_quota[player] {
            return Err("no remaining normal worker quota to defer".into());
        }
        if self.deferred_placements.len() < n {
            self.deferred_placements.resize(n, 0);
        }
        let next_deferred = self.deferred_placements[player]
            .checked_add(1)
            .ok_or("deferred placement overflow")?;
        self.workers_placed[player] += 1;
        self.deferred_placements[player] = next_deferred;
        if self.active_player == player {
            let next = crate::engine::expected_active_player_with_deferred(
                player,
                &self.workers_placed,
                &self.work_quota,
                &self.deferred_placements,
            );
            if next < n {
                self.active_player = next;
            }
        }
        Ok(())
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
    pub card_set: Arc<CardSet>,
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
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

/// Only carried by a child decision inside a chosen order. Its normal
/// PostWork continuation still points past the whole simultaneous group.
#[derive(Serialize, Deserialize)]
struct OrderedEffects {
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
    pub card_set: Arc<CardSet>,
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
enum RoomEventSource<'a> {
    Live,
    Preview,
    GrainSequenceBeforeHarvest,
    MushroomBeforeHarvest(Space),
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
        Self::from_card_state(config, Arc::new(card_set), cards, None, None)
    }
    /// Start a game from explicit, already-drafted hands instead of the random
    /// [`CardState::deal`]. This is the M11 draft-to-game bridge (#104): only
    /// the private card state is seeded here, and the caller must have obtained
    /// the hands from a completed draft. The draft's observation history stays
    /// with the draft session, not with the game.
    pub fn with_cards_and_hands(
        config: Config,
        card_set: CardSet,
        hands: Vec<Vec<String>>,
    ) -> Result<Self, String> {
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
        Self::from_card_state(config, Arc::new(card_set), cards, Some(hands), None)
    }
    /// Reuse a start player selected and announced *before* drafting. The
    /// round deck keeps its own game seed and independent shuffle stream.
    pub fn with_cards_and_hands_with_start_player(
        config: Config,
        card_set: CardSet,
        hands: Vec<Vec<String>>,
        start_player: usize,
    ) -> Result<Self, String> {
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
        Self::from_card_state(
            config,
            Arc::new(card_set),
            cards,
            Some(hands),
            Some(start_player),
        )
    }

    fn from_card_state(
        config: Config,
        card_set: Arc<CardSet>,
        cards: CardState,
        initial_hands: Option<Vec<Vec<String>>>,
        initial_start_player_override: Option<usize>,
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
            additional_action_space_enabled: config.additional_action_space_enabled,
            finished: false,
            well_food_schedule: BTreeMap::new(),
            card_uses: BTreeMap::new(),
            card_uses_game: BTreeMap::new(),
            card_accumulations: BTreeMap::new(),
            deferred_placements: Vec::new(),
            extra_placements: 0,
            returning_home: Default::default(),
            card_storage: BTreeMap::new(),
            round_placement_history: crate::worker_relocation::RoundPlacementHistory::default(),
            card_stacks: CardStackRegistry::new(),
            space_extra_goods: BTreeMap::new(),
            space_occupancy_ledger: crate::worker_placement_ops::SpaceOccupancyLedger::new(),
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
    pub fn observation(&self, player_id: usize) -> Result<Observation, String> {
        if player_id >= self.public.players.len() {
            return Err("invalid player".into());
        }
        Ok(Observation {
            player_id,
            public: self.public.clone(),
            hand: self.cards.hands[player_id].clone(),
            hand_counts: self.cards.hands.iter().map(Vec::len).collect(),
            own_discarded: self.cards.discarded_for(player_id).to_vec(),
            discard_counts: self.cards.discard_counts(),
            card_definitions: self.card_set.definitions.clone(),
        })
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
        let data = serde_json::to_vec(&(
            &self.config,
            &self.public.hash_material_v5(),
            &self.hidden_round_deck,
            &self.rng,
            &self.delayed_well,
            &*self.card_set,
            &self.cards,
        ))
        .expect("state serialization");
        format!("{:x}", Sha256::digest(&data))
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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
                self.state_hash(),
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

    /// Create a lightweight clone for search (MCTS/PUCT).
    /// This avoids cloning the event log and shares the card definitions via Arc.
    /// The returned game has `record_events = false` and an empty event log.
    pub fn search_clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            public: self.public.clone(),
            hidden_round_deck: self.hidden_round_deck.clone(),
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
        card_set: Arc<CardSet>,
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
    pub fn load_json(text: &str) -> Result<Self, String> {
        // Two-step deserialization to handle old format (top-level well_food_schedule/card_uses)
        // and new format (inside public).
        let mut value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;

        // Migrate old top-level fields to public if they exist
        if let Some(well_schedule) = value.get("well_food_schedule").cloned() {
            if value["public"]["well_food_schedule"]
                .as_object()
                .is_none_or(|o| o.is_empty())
            {
                value["public"]["well_food_schedule"] = well_schedule;
            }
            value.as_object_mut().unwrap().remove("well_food_schedule");
        }
        if let Some(card_uses) = value.get("card_uses").cloned() {
            if value["public"]["card_uses"]
                .as_object()
                .is_none_or(|o| o.is_empty())
            {
                value["public"]["card_uses"] = card_uses;
            }
            value.as_object_mut().unwrap().remove("card_uses");
        }

        let result: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        result.validate()?;
        if result.log.log_version != LOG_VERSION
            || result.log.rules_version != RULES_VERSION
            || result.log.engine_version != ENGINE_VERSION
            || result.log.config != result.config
            || *result.log.card_set != *result.card_set
        {
            return Err("saved game metadata/version mismatch".into());
        }
        let initial = match (
            result.log.initial_hands.clone(),
            result.log.initial_start_player_override,
        ) {
            (Some(hands), Some(starter)) => Game::with_cards_and_hands_with_start_player(
                result.config.clone(),
                (*result.card_set).clone(),
                hands,
                starter,
            )?,
            (Some(hands), None) => Game::with_cards_and_hands(
                result.config.clone(),
                (*result.card_set).clone(),
                hands,
            )?,
            (None, None) => Game::with_cards(result.config.clone(), (*result.card_set).clone())?,
            (None, Some(_)) => return Err("start player override requires draft hands".into()),
        };
        if result.log.start_player != initial.public.start_player
            || result.log.initial_state_hash != initial.state_hash()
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
        let replayed = Game::replay_with_setup_and_start_player_inner(
            result.config.clone(),
            (*result.card_set).clone(),
            result.log.initial_hands.clone(),
            result.log.initial_start_player_override,
            &result.log.events,
            result.pending.is_some(),
        )?;
        if replayed.state_hash() != result.state_hash() {
            return Err("saved game differs from logged action replay".into());
        }
        if replayed.public.c129_urgent_wish_first_worker
            != result.public.c129_urgent_wish_first_worker
        {
            return Err("saved game C129 placement order differs from logged action replay".into());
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
        // Worker positions are omitted from the v5 hash. In sets where
        // positions determine whether a card can be played, check them against
        // the canonical replay, including the history used when workers move
        // or return. All-empty positions may be omitted from the saved JSON.
        if result.card_set.requires_worker_positions() {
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
        use crate::cards::CardEffect;
        let effects = || {
            result
                .card_set
                .definitions
                .iter()
                .flat_map(|card| &card.effects)
        };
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
        let replay_bonus = field_bonus_enabled
            || final_bonus_enabled
            || fence_exchange_enabled
            || effects().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OnPlayFirstOccupationImprovementBonus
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
        if has_cubbyhole
            && (0..result.public.players.len()).any(|seat| {
                result
                    .public
                    .card_accumulations
                    .get(&seat)
                    .and_then(|cards| cards.get("E052"))
                    != replayed
                        .public
                        .card_accumulations
                        .get(&seat)
                        .and_then(|cards| cards.get("E052"))
            })
        {
            return Err("saved E052 counters differ from logged action replay".into());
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
        // Step 3 bookkeeping is outside state_hash (LOG_VERSION=5 keeps that
        // tuple fixed), so verify it against the hash stamped at save time.
        // Absent for pre-Step3 saves, which therefore keep loading unchanged.
        if let Some(expected) = result.log.integrity_hash.clone() {
            let actual = result.integrity_hash();
            if actual != expected {
                return Err("saved game bookkeeping integrity mismatch".into());
            }
        } else if result.pending.is_some() {
            // A legacy save can never carry a pending decision; if one shows up
            // the file was tampered with.
            return Err("legacy save must not carry a pending decision".into());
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

        self.public.round += 1;
        let card = self.hidden_round_deck.pop().expect("14 rounds only");
        self.public.revealed.push(card);
        self.public.used.clear();
        self.public.used_by_player.clear();
        self.public.returning_home.reset_for_new_round();
        // Reset per-round Bassinet (A025) flag for all players.
        for p in &mut self.public.players {
            p.bassinet_first_occupied_used = false;
            p.work_phase_used_spaces.clear();
        }
        // Reset per-round space occupancy tracker for A025/A026 (counts and
        // first-occupant identities).
        self.public.space_occupants.clear();
        self.public.space_occupant_owner.clear();
        self.public.c129_urgent_wish_first_worker = None;
        self.public.round_placement_history.clear();
        self.public.space_occupancy_ledger.clear();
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
        self.public.deferred_placements.clear();
        self.public.extra_placements = 0;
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
        for space in [Space::SheepMarket, Space::PigMarket, Space::CattleMarket] {
            if self.public.revealed.contains(&round_for_space(space)) {
                *self.public.animal_accumulations.entry(space).or_default() += 1
            }
        }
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
            // A019/B020 deliver tiles automatically; explicit choices settle
            // separately on resume. Snapshot only players with a due field.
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
            // dispatch_start_round already walks every player, so one call covers them all.
            let _ = crate::card_events::dispatch_start_round_with_accumulations(
                &self.card_set,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.cards,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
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
            // Keep pre-round stock checks (e.g. C111) ahead of field income.
            for before in &due_fields {
                crate::field_sow_occ_ops::settle_field_gains(
                    &self.card_set,
                    &mut self.public.players,
                    before,
                    self.public.round,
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
        if matches!(
            crate::round_boundary::start_acquirer_offers(self)?,
            Transition::Paused(_)
        ) {
            return Ok(());
        }
        self.finish_round_opening().map(|_| ())
    }

    fn finish_round_opening(&mut self) -> Result<Transition, String> {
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
            let _ = crate::card_events::dispatch_work_phase_start_with_accumulations(
                &self.card_set,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.cards,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.public.accumulations,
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
        self.queue_due_round_space()
    }

    /// A granted minor is a hand play, not a worker placement. If the owner
    /// has a paid plow, finish that decision before advancing the reservation
    /// queue. Resolving the plow cannot itself be another hand play.
    fn finish_reserved_action(
        &mut self,
        previous: &Self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<Transition, String> {
        if let (
            PendingKind::RoundSpace { .. },
            PendingResolution::RoundSpace {
                detail: Some(detail),
                ..
            },
        ) = (&pending.kind, resolution)
        {
            let player = pending.player;
            if let Some((_, mut dec)) = crate::field_sow_special_ops::after_minor_plow_offer(
                &self.card_set,
                &previous.public.players[player],
                &self.public.players[player],
                Space::MajorImprovement,
                detail,
                None,
            ) {
                if self.pending.is_some() {
                    return Err("another decision is pending".into());
                }
                dec.id = self.next_decision_id;
                self.next_decision_id = dec.id.checked_add(1).ok_or("decision ID overflow")?;
                dec.state_hash_before = self.state_hash();
                dec.continuation = crate::pending::Continuation::RoundSpace;
                self.pending = Some(dec.clone());
                return Ok(Transition::Paused(Box::new(dec)));
            }
        }
        self.queue_due_round_space()
    }

    /// Offer the first player's due reservations in starting-player order.
    /// That player chooses their own resolution order. Ordinary work does not
    /// resume until every due reservation has been consumed.
    fn queue_due_round_space(&mut self) -> Result<Transition, String> {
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
                .filter(|entry| entry.action.is_some())
                .cloned()
                .collect();
            if entries.is_empty() {
                continue;
            }
            let id = self.next_decision_id;
            self.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
            let pending = PendingDecision {
                id,
                player,
                kind: PendingKind::RoundSpace { round, entries },
                state_hash_before: self.state_hash(),
                context: serde_json::Value::Null,
                continuation: crate::pending::Continuation::RoundSpace,
            };
            self.pending = Some(pending.clone());
            return Ok(Transition::Paused(Box::new(pending)));
        }
        Ok(Transition::Completed)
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
            validate_player_state(&p.work_quota, &p.workers_placed, i, player)?;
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
        if !p.deferred_placements.is_empty() && p.deferred_placements.len() != p.players.len() {
            return Err("deferred placements array mismatch".into());
        }
        for i in 0..p.players.len() {
            if p.deferred_for(i) > p.workers_placed[i] {
                return Err("deferred placements exceed consumed worker turns".into());
            }
        }
        if p.finished && (p.round != 14 || !p.all_placements_done()) {
            return Err("game ended before all workers were placed".into());
        }
        // A025 Bassinet / A026 Sleeping Corner re-entry: two workers may
        // share one already-used space, so the placement total can exceed
        // `used.len()` by the shared entries recorded in `space_occupants`.
        // Deferred placements consume a normal turn slot without placing a
        // worker yet, while non-quota additional placements (`extra_placements`)
        // place a worker without consuming quota.
        let placed: usize = p.workers_placed.iter().map(|&n| usize::from(n)).sum();
        let deferred: usize = p.total_deferred_placements();
        if deferred > placed {
            return Err("deferred placements exceed total workers placed".into());
        }
        let physical_placed = placed - deferred + usize::from(p.extra_placements);
        let occupants: usize = p.space_occupants.values().map(|&n| usize::from(n)).sum();
        let placements_ok = if p.space_occupants.is_empty() {
            p.used.len() == physical_placed
        } else {
            occupants == physical_placed && p.used.len() <= physical_placed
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
                if !player.played_cards.contains(card_id) {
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

    /// Returns true if there is a pending decision awaiting resolution.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Get a reference to the pending decision.
    pub fn pending(&self) -> Option<&PendingDecision> {
        self.pending.as_ref()
    }

    /// Get a mutable reference to the pending decision.
    pub fn pending_mut(&mut self) -> Option<&mut PendingDecision> {
        self.pending.as_mut()
    }

    /// Resolve the pending decision.
    /// The state_hash_before must match the current game state hash,
    /// otherwise returns Err (prevents replay attacks on suspended games).
    pub fn resolve_pending(&mut self, decision: PendingResolution) -> Result<(), String> {
        // Validate BEFORE touching the stored decision. Taking it first (the
        // previous behaviour) meant any rejected selection destroyed the
        // decision, so an invalid click could silently drop a pause. Every
        // fallible check now runs against `&self.pending` and leaves both the
        // decision and the game state byte-for-byte unchanged on rejection.
        let Some(pending) = self.pending.as_ref() else {
            return Err("no pending decision".into());
        };
        // Verify state hash integrity
        if pending.state_hash_before != self.state_hash() {
            return Err(
                "state hash mismatch: game state changed since decision was created".into(),
            );
        }
        // Validate resolution matches pending kind
        pending.validate_resolution(&decision)?;
        // P1-1 FIX: the standalone API must not accept a paused WORK action.
        // Resolving a PostWork decision here would apply the choice but never
        // run the continuation (the paused work chain), so the state would stay
        // mid-action while the recorded `pending_resolution` event claims the
        // decision is complete — a replay would then run the continuation and
        // diverge (poststate hash mismatch). Only `resolve_pending_and_resume`
        // can complete a PostWork decision, and it records `from_resume: true`.
        if !matches!(pending.continuation, crate::pending::Continuation::None) {
            return Err(
                "pending continuation requires resolve_pending_and_resume, not resolve_pending"
                    .into(),
            );
        }
        // Field rewards can touch other seats. Keep standalone decisions as
        // atomic as the normal resume path, including any invalid payment.
        let previous = self.clone();
        let pending = self.pending.take().expect("checked above");
        let result = self
            .apply_pending_with_field_gains(&pending, &decision, &previous)
            .and_then(|()| self.record_pending_resolution(&pending, &decision, false, None));
        if result.is_err() {
            *self = previous;
        }
        result
    }

    /// Resolve the pending decision AND run its continuation (if any).
    /// This is the primary way to complete a paused action: the resolution
    /// is applied, then the stored continuation (e.g., finishing a work
    /// action's card-effect chain) is executed.
    pub fn resolve_pending_and_resume(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(resolution, RoomEventSource::Live)
    }

    /// The harvest projection doesn't advance workers or stamp a continuation.
    /// It still settles the exact granted rooms before giving a feeding quote.
    pub(crate) fn preview_pending_room_event(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(resolution, RoomEventSource::Preview)
    }

    pub(crate) fn preview_resume_grain_sequence(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(resolution, RoomEventSource::GrainSequenceBeforeHarvest)
    }

    /// Stop a disposable projection after A108's wood-space work, before the
    /// human submits feeding or breeding. The committed path uses live resume.
    pub(crate) fn preview_resume_mushroom_exchange(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !matches!(space, Space::Forest | Space::Copse | Space::Grove) {
            return Err("expected an A108 wood accumulation space".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::MushroomBeforeHarvest(space),
        )
    }

    /// Only replay may choose the historical rules for an unannotated A149
    /// event. Live pending input can never supply the replay override.
    pub(crate) fn replay_pending_room_event(
        &mut self,
        resolution: PendingResolution,
        recorded: Option<&crate::room_renovation_events::RoomConstructionEvent>,
        expected_after: &str,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::Replay {
                recorded,
                expected_after,
            },
        )
    }

    fn resume_pending_with_room_event(
        &mut self,
        resolution: PendingResolution,
        room_source: RoomEventSource<'_>,
    ) -> Result<Transition, String> {
        // Validate BEFORE touching the stored decision.
        let Some(pending) = self.pending.as_ref() else {
            return Err("no pending decision".into());
        };
        // Verify state hash integrity
        if pending.state_hash_before != self.state_hash() {
            return Err(
                "state hash mismatch: game state changed since decision was created".into(),
            );
        }
        // Validate resolution matches pending kind
        pending.validate_resolution(&resolution)?;
        // Site validation for ChooseTriggerOrder (Dispatcher 2-axis rebuild):
        // Ensure ChooseTriggerOrder.site, PhaseTriggerData.site, and execution
        // context site all match. A mismatch indicates a corrupted/incompatible save.
        if let crate::pending::PendingKind::ChooseTriggerOrder {
            site: pending_site, ..
        } = &pending.kind
        {
            // Get site from trigger_data in context
            let trigger_data_site = pending
                .context
                .get("trigger_data")
                .cloned()
                .and_then(|v| {
                    serde_json::from_value::<crate::card_events::PhaseTriggerData>(v).ok()
                })
                .map(|td| td.site)
                .unwrap_or(crate::registry::EventKind::WorkerPlaced);
            // Get execution context site from continuation (PostWork) or context
            let execution_site = if let crate::pending::Continuation::PostWork { resume, .. } =
                &pending.continuation
            {
                match resume.step {
                    crate::pending::ChainStep::AfterHarvestBake => crate::registry::EventKind::Bake,
                    crate::pending::ChainStep::AfterBakeBread => {
                        crate::registry::EventKind::AfterBakeBread
                    }
                    crate::pending::ChainStep::AfterClayConstruction => {
                        crate::registry::EventKind::ClayConstruction
                    }
                    crate::pending::ChainStep::AfterWorker
                    | crate::pending::ChainStep::FinishPlacement => {
                        crate::registry::EventKind::WorkerPlaced
                    }
                    crate::pending::ChainStep::AfterCardPlay
                    | crate::pending::ChainStep::AfterMinorFromHand => {
                        crate::registry::EventKind::CardPlayed
                    }
                }
            } else {
                // Non-post-work continuations: try to get from context phase
                pending
                    .context
                    .get("phase")
                    .and_then(|v| v.as_str())
                    .and_then(|s| match s {
                        "After" => Some(crate::registry::EventKind::WorkerPlaced), // Default for non-post-work
                        _ => None,
                    })
                    .unwrap_or(crate::registry::EventKind::WorkerPlaced)
            };
            if *pending_site != trigger_data_site || *pending_site != execution_site {
                return Err(format!(
                            "site mismatch on resume: ChooseTriggerOrder.site={:?}, trigger_data.site={:?}, execution_site={:?}",
                            pending_site, trigger_data_site, execution_site
                        ));
            }
        }
        // R2-P1-1 (+ Round 2 P1-1): a paused work action's space must still be
        // revealed/available at resume time. Check it BEFORE taking the
        // decision so a stale or tampered save is refused atomically — nothing
        // is applied and the decision stays resolvable — instead of smuggling
        // a non-revealed space into `used`. `available_spaces_for_resume` is
        // the same filter the original apply used, minus the `pending`
        // short-circuit. A second-segment resume (explicit `space_applied`
        // state, stamped only by the engine itself) re-joins its own already-
        // used space: the consistency it claims (`used` membership) is
        // enforced instead of re-running the availability filter, which by
        // definition excludes the action's own used space.
        if let crate::pending::Continuation::PostWork {
            player,
            completion,
            resume,
            ..
        } = &pending.continuation
        {
            let space = completion.action.space;
            let available = self.available_spaces_for_resume();
            if resume.space_applied {
                if !self.public.used.contains(&space) {
                    return Err(format!(
                        "resume claims space {space:?} already applied, but it is not marked used"
                    ));
                }
            } else if !available.contains(&space)
                && !self.passive_shared_space_allowed(*player, space)
            {
                // A025/A026 shared entry: the target space is already in
                // `used` (another player occupies it), so the availability
                // filter cannot see it; the same passive gate the original
                // apply used keeps the resume legal.
                return Err(format!(
                    "resume cannot use space {space:?}: not available at resume time"
                ));
            }
        } else if let crate::pending::Continuation::BeforeWork {
            player, completion, ..
        } = &pending.continuation
        {
            let space = completion.action.space;
            let available = self.available_spaces_for_resume();
            if !available.contains(&space) && !self.passive_shared_space_allowed(*player, space) {
                return Err(format!(
                    "resume cannot use space {space:?}: not available at resume time"
                ));
            }
        }
        // P1-2 FIX: Atomicity - snapshot the ENTIRE game (including the still-
        // stored pending decision) before any fallible operation, so any Err
        // in the resume chain restores pending, state, and log completely.
        let state_snapshot = self.clone();
        let pending = self.pending.take().expect("checked above");
        let continuation = pending.continuation.clone();

        // Apply the resolution WITHOUT logging it: the pending_resolution event
        // must chain from the paused state to the FINAL state (after the
        // continuation), so it is appended at the end of this method.
        let apply_result = self
            .apply_pending_with_field_gains(&pending, &resolution, &state_snapshot)
            .and_then(|()| {
                let room_event =
                    self.settle_a149_room_event(&state_snapshot, &pending, room_source)?;
                // Finish the saved suffix in the same rollback boundary as the
                // child's answer, before advancing the original work chain.
                if let Some(tail) = pending.context.get("ordered_effects") {
                    // A child must finish before its siblings can run. Never
                    // overwrite a separate decision queued by its handler.
                    if self.pending.is_some()
                        || !matches!(
                            pending.continuation,
                            crate::pending::Continuation::PostWork { .. }
                        )
                    {
                        return Err("cannot resume an ordered suffix over another decision".into());
                    }
                    let order: OrderedEffects =
                        serde_json::from_value(tail.clone()).map_err(|e| e.to_string())?;
                    self.run_ordered_effects(&pending, order)?;
                }
                Ok(room_event)
            });
        let room_event = match apply_result {
            Ok(event) => event,
            Err(error) => {
                *self = state_snapshot;
                return Err(error);
            }
        };
        let transition = match continuation {
            crate::pending::Continuation::None => Transition::Completed,
            crate::pending::Continuation::RoundBoundary(cont) => {
                let transition = crate::round_boundary::resume_round_boundary(self, *cont)
                    .and_then(|transition| {
                        if matches!(transition, Transition::Completed)
                            && crate::round_boundary::acquirer_offer(&pending).is_some()
                        {
                            self.finish_round_opening()
                        } else {
                            Ok(transition)
                        }
                    });
                match transition {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::HarvestWindow(cont) => {
                let result = if matches!(
                    resolution,
                    PendingResolution::HarvestBonusAndRefreshPlans { .. }
                ) {
                    self.begin_harvest_replan(pending.player, *cont)
                } else {
                    self.resume_harvest_window(*cont)
                };
                match result {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::HarvestReplan(state) => {
                match self.continue_harvest_replan(pending.player, *state, &resolution) {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::RoundSpace => {
                match self.finish_reserved_action(&state_snapshot, &pending, &resolution) {
                    Ok(t) => t,
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                }
            }
            crate::pending::Continuation::BeforeWork {
                player,
                stage,
                next_owner,
                next_card_index,
                completion,
            } => match self.resume_before_work(
                player,
                stage,
                next_owner,
                next_card_index,
                *completion,
            ) {
                Err(err) => {
                    *self = state_snapshot;
                    return Err(err);
                }
                Ok(t) => t,
            },
            crate::pending::Continuation::PostWork {
                player,
                resume,
                completion,
            } => {
                // The `work` event for the paused action was already recorded at
                // pause time (with `after` = the paused hash), so only the
                // resolution event is appended here; it spans the whole resume.
                // A second pause during the resume returns Ok(Transition::Paused)
                // (commit_second_pause), which must propagate unchanged.
                if let Some(child) = self
                    .pending
                    .as_ref()
                    .filter(|decision| decision.context.get("ordered_effects").is_some())
                {
                    // Only a decision from this chosen group suspends the
                    // original work step. Record that resolution below.
                    Transition::Paused(Box::new(child.clone()))
                } else {
                    let mut completion = *completion;
                    if matches!(&resolution,
                        PendingResolution::SiteManagerPurchase { baking, .. } if !baking.is_empty())
                    {
                        completion.site_manager_baked = true;
                    }
                    match self.resume_post_work(
                        player,
                        resume,
                        completion,
                        match room_source {
                            RoomEventSource::GrainSequenceBeforeHarvest => Some(Space::GrainSeeds),
                            RoomEventSource::MushroomBeforeHarvest(space) => Some(space),
                            _ => None,
                        },
                        pending.is_stock_protector_offer()
                            && matches!(&resolution, PendingResolution::Custom { payload } if payload["confirmed"] == true),
                    ) {
                        Err(err) => {
                            // Restore all state on error
                            *self = state_snapshot;
                            return Err(err);
                        }
                        Ok(t) => t,
                    }
                }
            }
            crate::pending::Continuation::ReturningHome(cont) => {
                match crate::returning_home::resume_returning_home_continuation(self, *cont) {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
        };
        // The resolution event spans the whole resume, so it is logged last:
        // before == the paused hash the event chain already reached, after ==
        // the final (resumed) state.
        if let RoomEventSource::Replay { expected_after, .. } = room_source {
            if self.state_hash() != expected_after {
                *self = state_snapshot;
                return Err("replay poststate hash mismatch".into());
            }
        }
        let record_result =
            self.record_pending_resolution(&pending, &resolution, true, room_event.as_ref());
        if let Err(err) = record_result {
            // Restore all state on error
            *self = state_snapshot;
            return Err(err);
        }
        Ok(transition)
    }

    /// Execute the post-work continuation after a decision resolves.
    fn resume_post_work(
        &mut self,
        player: usize,
        resume: crate::pending::PostWorkResume,
        completion: crate::pending::WorkCompletion,
        stop_before_harvest: Option<Space>,
        keep_fencing_actor: bool,
    ) -> Result<Transition, String> {
        // The paused space must still be legal at resume time: a stale save (or
        // a tampered one) must not smuggle a space that is no longer revealed /
        // available into `used`. `available_spaces()` re-applies the same
        // revealed/unused/mutual-exclusion filters the original apply used
        // (Issue #268 R2-P1-1). `self.pending` is already cleared by the caller.
        // Round 2 P1-1: a second-segment resume (explicit `space_applied`
        // state, stamped only by the engine itself) re-joins its own already-
        // used space; the consistency it claims is enforced instead of a
        // blanket "any used space is resumable" bypass, which would let a
        // stale save resume onto another player's used space.
        let space = completion.action.space;
        let available = self.available_spaces();
        if resume.space_applied {
            if !self.public.used.contains(&space) {
                return Err(format!(
                    "resume claims space {space:?} already applied, but it is not marked used"
                ));
            }
        } else if !available.contains(&space) && !self.passive_shared_space_allowed(player, space) {
            // A025/A026 shared entry: same passive-gate exception as the
            // pre-resume re-check in `resolve_pending_and_resume` — the
            // target space is in `used` by definition when it is shared.
            return Err(format!(
                "resume cannot use space {space:?}: not available at resume time"
            ));
        }
        // Re-apply the work action to advance used/workers_placed and run
        // the harvest/breeding/round-end logic that was deferred.
        // The completion struct holds everything we need.
        let mut next = self.clone();
        // The space/worker bookkeeping happens exactly once per logical
        // action: here in the first segment. A second segment
        // (`space_applied == true`) must find it already in place — enforced
        // by the guard above — and must not re-apply it (Round 2 P0-2).
        if !resume.space_applied {
            // Same shared bookkeeping as the one-shot apply path (A025
            // chronological-first record, occupant counts, used set) so a
            // paused-then-resumed placement cannot skip the Bassinet
            // consumption or the space occupancy tracking.
            next.consume_bassinet_share(player, completion.action.space);
            next.commit_worker_placement(player, completion.action.space);
            next.record_work_phase_commit(
                player,
                completion.action.space,
                &completion.previous_player,
            );
        }
        let will_harvest =
            next.public.all_placements_done() && HARVEST_ROUNDS.contains(&next.public.round);

        // P0-2: Re-run the remaining card-effect dispatchers from the pause point.
        // The dispatchers run in order: AfterHarvestBake -> AfterClayConstruction -> AfterWorker.
        // Each dispatcher runs After phase then Interrupt phase. The pause occurred in the
        // Interrupt phase of `resume.step`. We must:
        // 1. For the step where we paused: resume the Interrupt phase from `resume.after`.
        // 2. For subsequent steps: run them fully.
        //
        // We inline the dispatcher logic here with resume support to avoid duplicating
        // the full dispatcher signatures.

        let card_set = next.card_set.clone();
        let mut cards = next.cards.clone();
        let mut players = next.public.players.clone();
        let mut improvement_market = next.public.improvement_market.clone();
        let mut delayed_well = next.delayed_well.clone();
        let mut well_food_schedule = next.public.well_food_schedule.clone();
        let round = next.public.round;
        let used_spaces = next.public.used.clone();
        let mut event_budget = next.event_budget;
        let mut card_uses = next.public.card_uses.clone();
        let mut card_uses_game = next.public.card_uses_game.clone();
        let card_use_limits = next.card_use_limits.clone();
        let mut pending = next.pending.clone(); // Should be None after resolution

        // Determine which steps remain to run based on where we paused.
        let steps = [
            crate::pending::ChainStep::AfterCardPlay,
            crate::pending::ChainStep::AfterMinorFromHand,
            crate::pending::ChainStep::AfterHarvestBake,
            crate::pending::ChainStep::AfterBakeBread,
            crate::pending::ChainStep::AfterClayConstruction,
            crate::pending::ChainStep::AfterWorker,
            crate::pending::ChainStep::FinishPlacement,
        ];
        let start_index = steps.iter().position(|s| *s == resume.step).unwrap_or(0);

        for (i, &step) in steps.iter().enumerate().skip(start_index) {
            let is_paused_step = i == start_index;
            let after = if is_paused_step {
                Some(resume.after)
            } else {
                None
            };

            // Get the played_cards for this player before creating mutable context.
            let played_cards = players[player].played_cards.clone();
            // Clone players for all_players parameter to avoid borrow checker issues
            let all_players = players.clone();

            match step {
                crate::pending::ChainStep::FinishPlacement => {}
                crate::pending::ChainStep::AfterCardPlay => {
                    let prev_len = completion.previous_player.played_cards.len();
                    if prev_len < played_cards.len() {
                        let played_minor_improvement =
                            played_cards.iter().skip(prev_len).any(|card_id| {
                                card_set.definition(card_id).is_some_and(|card| {
                                    card.kind == crate::cards::CardKind::MinorImprovement
                                })
                            });
                        for (card_index, card_id) in played_cards.iter().enumerate() {
                            let Some(card) = card_set.definition(card_id) else {
                                continue;
                            };
                            for (effect_index, effect) in card.effects.iter().enumerate() {
                                let pos = crate::pending::ChainPosition {
                                    card_index,
                                    effect_index,
                                };
                                if after.is_some_and(|a| pos <= a) {
                                    continue;
                                }
                                if card_index < prev_len {
                                    if played_minor_improvement {
                                        if let crate::cards::CardEffect::AfterImprovementChooseGain {
                                            options,
                                        } = effect
                                        {
                                            let mut dec = crate::pending::PendingDecision::new(
                                                next.next_decision_id,
                                                player,
                                                crate::pending::PendingKind::ChooseGain {
                                                    source_card: card_id.clone(),
                                                    options: options
                                                        .iter()
                                                        .map(|&(good, amount)| {
                                                            crate::pending::GainOption {
                                                                good,
                                                                amount,
                                                            }
                                                        })
                                                        .collect(),
                                                },
                                                String::new(),
                                                serde_json::json!({
                                                    "card_index": card_index,
                                                    "effect_index": effect_index,
                                                    "phase": "Interrupt",
                                                }),
                                            );
                                            next.next_decision_id += 1;
                                            next.cards = cards;
                                            next.public.players = players;
                                            next.public.improvement_market = improvement_market;
                                            next.delayed_well = delayed_well;
                                            next.public.well_food_schedule = well_food_schedule;
                                            next.event_budget = event_budget;
                                            next.public.card_uses = card_uses;
                                            next.public.card_uses_game = card_uses_game;
                                            dec.state_hash_before = next.state_hash();
                                            dec.continuation = crate::pending::Continuation::PostWork {
                                                player,
                                                resume: crate::pending::PostWorkResume {
                                                    step: crate::pending::ChainStep::AfterCardPlay,
                                                    phase:
                                                        crate::card_events::TriggerPhase::Interrupt,
                                                    after: pos,
                                                    space_applied: resume.space_applied,
                                                },
                                                completion: Box::new(completion),
                                            };
                                            next.pending = Some(dec.clone());
                                            *self = next;
                                            return Ok(Transition::Paused(Box::new(dec)));
                                        }
                                    }
                                } else if let crate::cards::CardEffect::OnPlayRenovate {
                                    cost,
                                    optional: true,
                                    target_house,
                                } = effect
                                {
                                    if let Some(kind) = crate::engine::renovation_offer(
                                        &players[player],
                                        &next.card_set,
                                        card_id,
                                        *cost,
                                        *target_house,
                                    ) {
                                        let mut dec = crate::pending::PendingDecision::new(
                                            next.next_decision_id,
                                            player,
                                            kind,
                                            String::new(),
                                            serde_json::json!({
                                                "card_index": card_index,
                                                "effect_index": effect_index,
                                                "phase": "After",
                                            }),
                                        );
                                        next.next_decision_id += 1;
                                        next.cards = cards;
                                        next.public.players = players;
                                        next.public.improvement_market = improvement_market;
                                        next.delayed_well = delayed_well;
                                        next.public.well_food_schedule = well_food_schedule;
                                        next.event_budget = event_budget;
                                        next.public.card_uses = card_uses;
                                        next.public.card_uses_game = card_uses_game;
                                        dec.state_hash_before = next.state_hash();
                                        dec.continuation = crate::pending::Continuation::PostWork {
                                            player,
                                            resume: crate::pending::PostWorkResume {
                                                step: crate::pending::ChainStep::AfterCardPlay,
                                                phase: crate::card_events::TriggerPhase::After,
                                                after: pos,
                                                space_applied: true,
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                }
                                if let crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost {
                                    max_round,
                                } = effect
                                {
                                    // E138: mandatory species choice when the
                                    // newly played card fires (round bound and
                                    // at least one kept animal); otherwise the
                                    // card simply stays played with no gain.
                                    if let Some(mut dec) =
                                        crate::card_events::build_choose_animal_double_decision(
                                            &players[player],
                                            player,
                                            card_id,
                                            round,
                                            *max_round,
                                        )
                                    {
                                        dec.id = next.next_decision_id;
                                        dec.context = serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        });
                                        next.next_decision_id += 1;
                                        next.cards = cards;
                                        next.public.players = players;
                                        next.public.improvement_market = improvement_market;
                                        next.delayed_well = delayed_well;
                                        next.public.well_food_schedule = well_food_schedule;
                                        next.event_budget = event_budget;
                                        next.public.card_uses = card_uses;
                                        next.public.card_uses_game = card_uses_game;
                                        dec.state_hash_before = next.state_hash();
                                        dec.continuation = crate::pending::Continuation::PostWork {
                                            player,
                                            resume: crate::pending::PostWorkResume {
                                                step: crate::pending::ChainStep::AfterCardPlay,
                                                phase: crate::card_events::TriggerPhase::After,
                                                after: pos,
                                                space_applied: true,
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                }
                            }
                        }
                    }
                }
                crate::pending::ChainStep::AfterMinorFromHand => {
                    // No worker dispatcher has run yet. A prior card play
                    // decision (e.g. renovate then pass left) is now settled.
                    if let Some((_, mut dec)) = crate::field_sow_special_ops::after_minor_plow_offer(
                        &card_set,
                        &completion.previous_player,
                        &players[player],
                        completion.action.space,
                        &completion.action.detail,
                        after,
                    ) {
                        dec.id = next.next_decision_id;
                        next.next_decision_id =
                            dec.id.checked_add(1).ok_or("decision ID overflow")?;
                        return self.commit_second_pause(next, &dec, player, step, &completion);
                    }
                }
                crate::pending::ChainStep::AfterHarvestBake
                | crate::pending::ChainStep::AfterBakeBread => {
                    // Only run if this action actually baked bread.
                    if completion.site_manager_baked
                        || is_bake_bread_detail(&completion.action.detail)
                    {
                        let mut ctx = crate::card_events::DispatchContext {
                            card_set: &card_set,
                            player: &mut players[player],
                            card_accumulations: &mut next.public.card_accumulations,
                            cards: &mut cards,
                            improvement_market: &mut improvement_market,
                            delayed_well: &mut delayed_well,
                            round,
                            // The real round start player: a first-person-of-round
                            // condition (e.g. A018) must keep its meaning through
                            // the resume scan too.
                            start_player: next.public.start_player,
                            used_spaces: &used_spaces,
                            well_food_schedule: Some(&mut well_food_schedule),
                            accumulations: None,
                            animal_accumulations: None,
                            event_budget: &mut event_budget,
                            card_uses: &mut card_uses,
                            card_uses_game: &mut card_uses_game,
                            card_use_limits: &card_use_limits,
                            pending: &mut pending,
                            actor: player,
                            card_owner: player,
                            beneficiary: player,
                            pause_permitted: true,
                            previous_accumulations: None,
                            previous_animal_accumulations: None,
                            worker_ordinal: 0,
                        };
                        let trigger = crate::card_events::PhaseTriggerData {
                            space: None,
                            improvement: None,
                            baked: true,
                            previous_player: None,
                            used_spaces: used_spaces.clone(),
                            site: if step == crate::pending::ChainStep::AfterBakeBread {
                                crate::registry::EventKind::AfterBakeBread
                            } else {
                                crate::registry::EventKind::Bake
                            },
                            event_kind: if step == crate::pending::ChainStep::AfterBakeBread {
                                crate::registry::EventKind::AfterBakeBread
                            } else {
                                crate::registry::EventKind::Bake
                            },
                            revealed_round_cards: Vec::new(),
                            c066_take_food_instead: false,
                            sow_detail: None,
                            worker_gain: None,
                            all_accumulated_animals_accommodated: false,
                        };
                        // After phase. If THIS is the paused step and the pause
                        // was in the After phase (a resolved ChooseTriggerOrder,
                        // Issue #270), the effects before the resume position
                        // were already applied by the resolution — continue
                        // strictly after `resume.after`. Otherwise run fully.
                        let after_transition = if is_paused_step
                            && resume.phase == crate::card_events::TriggerPhase::After
                        {
                            crate::card_events::resolve_phase_from(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::After,
                                &trigger,
                                &played_cards,
                                after,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        } else if is_paused_step {
                            // Interrupt-phase pause (classic #268): the After
                            // phase already completed before the pause.
                            crate::pending::Transition::Completed
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::After,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        };
                        if let Transition::Paused(p) = after_transition {
                            // A second pause during resume: commit the partially-resumed
                            // state and return Transition::Paused instead of erroring out.
                            next.public.players = players;
                            next.cards = cards;
                            next.public.improvement_market = improvement_market;
                            next.delayed_well = delayed_well;
                            next.public.well_food_schedule = well_food_schedule;
                            next.event_budget = event_budget;
                            next.public.card_uses = card_uses;
                            next.public.card_uses_game = card_uses_game;
                            return self.commit_second_pause(
                                next,
                                p.as_ref(),
                                player,
                                step,
                                &completion,
                            );
                        }
                        // Interrupt phase (resume only for an Interrupt-phase pause).
                        let transition = if let Some(after) = after {
                            if resume.phase == crate::card_events::TriggerPhase::Interrupt {
                                crate::card_events::resolve_phase_from(
                                    &mut ctx,
                                    player,
                                    crate::card_events::TriggerPhase::Interrupt,
                                    &trigger,
                                    &played_cards,
                                    Some(after),
                                    &all_players,
                                    true, // post-work chain: allow ChooseTriggerOrder pause
                                )?
                            } else {
                                crate::card_events::resolve_phase(
                                    &mut ctx,
                                    player,
                                    crate::card_events::TriggerPhase::Interrupt,
                                    &trigger,
                                    &all_players,
                                    true, // post-work chain: allow ChooseTriggerOrder pause
                                )?
                            }
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        };
                        if let Transition::Paused(p) = transition {
                            // A second pause during resume: commit the partially-resumed
                            // state and return Transition::Paused instead of erroring out.
                            next.public.players = players;
                            next.cards = cards;
                            next.public.improvement_market = improvement_market;
                            next.delayed_well = delayed_well;
                            next.public.well_food_schedule = well_food_schedule;
                            next.event_budget = event_budget;
                            next.public.card_uses = card_uses;
                            next.public.card_uses_game = card_uses_game;
                            return self.commit_second_pause(
                                next,
                                p.as_ref(),
                                player,
                                step,
                                &completion,
                            );
                        }
                    }
                }
                crate::pending::ChainStep::AfterClayConstruction => {
                    if !is_paused_step {
                        crate::card_events::dispatch_other_player_renovation(
                            &card_set,
                            player,
                            &completion.previous_player,
                            &mut players,
                            &mut event_budget,
                            &mut card_uses,
                            &card_use_limits,
                        )?;
                    }
                    let bought = if completion.previous_player.improvements.len()
                        < players[player].improvements.len()
                    {
                        players[player].improvements.last().copied()
                    } else {
                        None
                    };
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        delayed_well: &mut delayed_well,
                        well_food_schedule: Some(&mut well_food_schedule),
                        round,
                        start_player: next.public.start_player,
                        accumulations: None,
                        animal_accumulations: None,
                        used_spaces: &used_spaces,
                        event_budget: &mut event_budget,
                        card_uses: &mut card_uses,
                        card_uses_game: &mut card_uses_game,
                        card_use_limits: &card_use_limits,
                        pending: &mut pending,
                        actor: player,
                        card_owner: player,
                        beneficiary: player,
                        pause_permitted: true,
                        previous_accumulations: None,
                        previous_animal_accumulations: None,
                        worker_ordinal: 0,
                    };
                    let trigger = crate::card_events::PhaseTriggerData {
                        space: None,
                        improvement: bought,
                        baked: false,
                        previous_player: Some(completion.previous_player.clone()),
                        used_spaces: used_spaces.clone(),
                        site: crate::registry::EventKind::ClayConstruction,
                        event_kind: crate::registry::EventKind::ClayConstruction,
                        revealed_round_cards: Vec::new(),
                        c066_take_food_instead: false,
                        sow_detail: None,
                        worker_gain: None,
                        all_accumulated_animals_accommodated: false,
                    };
                    // After phase. If THIS is the paused step and the pause was
                    // in the After phase (resolved ChooseTriggerOrder, Issue
                    // #270), continue strictly after `resume.after`; classic
                    // #268 Interrupt pauses skip the After phase entirely.
                    let after_transition = if is_paused_step
                        && resume.phase == crate::card_events::TriggerPhase::After
                    {
                        crate::card_events::resolve_phase_from(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &played_cards,
                            after,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    } else if is_paused_step {
                        crate::pending::Transition::Completed
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = after_transition {
                        // A second pause during resume: commit the partially-resumed
                        // state and return Transition::Paused instead of erroring out.
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.delayed_well = delayed_well;
                        next.public.well_food_schedule = well_food_schedule;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        return self.commit_second_pause(
                            next,
                            p.as_ref(),
                            player,
                            step,
                            &completion,
                        );
                    }
                    // Interrupt phase (resume only for an Interrupt-phase pause).
                    let transition = if let Some(after) = after {
                        if resume.phase == crate::card_events::TriggerPhase::Interrupt {
                            crate::card_events::resolve_phase_from(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &played_cards,
                                Some(after),
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        }
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::Interrupt,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = transition {
                        return Err(format!("unexpected pause during resume: {p:?}"));
                    }
                }
                crate::pending::ChainStep::AfterWorker => {
                    let placement = completion.placement.as_ref();
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        delayed_well: &mut delayed_well,
                        // A140 ショベル運搬人 reads the OTHER clay accumulation
                        // at resolution time; the paused state already reflects
                        well_food_schedule: Some(&mut well_food_schedule),
                        // the core action's take, so the current public map is
                        // exactly what the original dispatch saw.
                        accumulations: Some(&mut next.public.accumulations),
                        animal_accumulations: Some(&next.public.animal_accumulations),
                        round,
                        start_player: next.public.start_player,
                        used_spaces: &used_spaces,
                        event_budget: &mut event_budget,
                        card_uses: &mut card_uses,
                        card_uses_game: &mut card_uses_game,
                        card_use_limits: &card_use_limits,
                        pending: &mut pending,
                        actor: player,
                        card_owner: player,
                        beneficiary: player,
                        pause_permitted: true,
                        previous_accumulations: placement.map(|p| &p.accumulations),
                        previous_animal_accumulations: placement.map(|p| &p.animal_accumulations),
                        worker_ordinal: placement.map_or(0, |p| p.ordinal),
                    };
                    let sow_detail = if matches!(
                        completion.action.space,
                        Space::GrainSeeds
                            | Space::VegetableSeeds
                            | Space::GrainUtilization
                            | Space::Cultivation
                            | Space::Farmland
                    ) {
                        Some(completion.action.detail.clone())
                    } else {
                        None
                    };
                    let trigger = crate::card_events::PhaseTriggerData {
                        space: Some(completion.action.space),
                        improvement: None,
                        baked: false,
                        // A068 counts fences built by THIS action, so the
                        // resumed post-worker trigger needs the same
                        // pre-action snapshot the original dispatch used.
                        previous_player: Some(completion.previous_player.clone()),
                        used_spaces: used_spaces.clone(),
                        site: crate::registry::EventKind::WorkerPlaced,
                        event_kind: crate::registry::EventKind::WorkerPlaced,
                        revealed_round_cards: next.public.revealed.clone(),
                        c066_take_food_instead: false,
                        sow_detail,
                        worker_gain: completion.action.day_laborer_gain(),
                        all_accumulated_animals_accommodated:
                            crate::engine::action_accommodated_all_accumulated_animals(
                                &completion.action,
                            ),
                    };
                    // After phase. If THIS is the paused step and the pause was
                    // in the After phase (resolved ChooseTriggerOrder, Issue
                    // #270), continue strictly after `resume.after`; classic
                    // #268 Interrupt pauses skip the After phase entirely.
                    let after_transition = if is_paused_step
                        && resume.phase == crate::card_events::TriggerPhase::After
                    {
                        crate::card_events::resolve_phase_from(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &played_cards,
                            after,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    } else if is_paused_step {
                        crate::pending::Transition::Completed
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = after_transition {
                        // A second pause during resume: commit the partially-resumed
                        // state and return Transition::Paused instead of erroring out.
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.delayed_well = delayed_well;
                        next.public.well_food_schedule = well_food_schedule;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        return self.commit_second_pause(
                            next,
                            p.as_ref(),
                            player,
                            step,
                            &completion,
                        );
                    }
                    // Interrupt phase (resume only for an Interrupt-phase pause).
                    let transition = if let Some(after) = after {
                        if resume.phase == crate::card_events::TriggerPhase::Interrupt {
                            crate::card_events::resolve_phase_from(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &played_cards,
                                Some(after),
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        }
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::Interrupt,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = transition {
                        return Err(format!("unexpected pause during resume: {p:?}"));
                    }
                }
            }
        }

        // Write back the mutated state from the dispatcher run.
        next.public.players = players;
        next.cards = cards;
        next.public.improvement_market = improvement_market;
        next.delayed_well = delayed_well;
        next.public.well_food_schedule = well_food_schedule;
        next.event_budget = event_budget;
        next.public.card_uses = card_uses;
        next.public.card_uses_game = card_uses_game;
        next.pending = pending; // Should remain None
        crate::card_events::settle_family_growth(
            &mut next,
            player,
            self.public.players[player].family,
        )?;

        if let Some(expected_space) = stop_before_harvest {
            if !will_harvest || space != expected_space {
                return Err("expected the specified final worker before harvest".into());
            }
            *self = next;
            return Ok(Transition::Completed);
        }

        if resume.step != crate::pending::ChainStep::FinishPlacement
            && !will_harvest
            && next.pending.is_none()
        {
            if let Some(mut offer) = next.stock_protector_offer(player, space, true) {
                offer.id = next.next_decision_id;
                next.next_decision_id = offer.id.checked_add(1).ok_or("decision ID overflow")?;
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                );
            }
        }
        if keep_fencing_actor {
            if will_harvest || next.pending.is_some() {
                return Err("cannot continue this fencing turn".into());
            }
            next.public.active_player = player;
            next.free_actions_this_turn = 0;
            next.card_uses_turn.clear();
            if next.legal_spaces().is_empty() {
                return Err("there is no legal placement for your remaining person".into());
            }
            crate::validation::check_stock_protector_followup(&next, self, resume.space_applied)?;
            *self = next;
            return Ok(Transition::Completed);
        }
        // Feeding/breeding plans from the original action (or generated now)
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.dispatch_owner_work_phase_end()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.dispatch_owner_work_phase_end()?;
            preview.apply_before_harvest_plans(feeding)?;
            preview.harvest_fields_with_plan(feeding)?;
            preview.feed_after_fields(feeding)?;
            let plans = if let Some(value) = completion.breeding_plans {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (player, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut player.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        // Round 2 P0-2: the integrity gate runs on EVERY resume segment — no
        // skips. The delta expectations depend on the segment: the first
        // segment applies the space/worker bookkeeping (one worker, one used
        // space); a second segment resumes an already-applied action (no
        // worker/space delta). Every other mid-round law is unchanged for both
        // segments (validation.rs).
        if resume.space_applied {
            crate::validation::check_incremental_resume_completion_or_full(&next, self)?;
        } else {
            crate::validation::check_incremental_or_full(&next, self)?;
        }
        // The `work` event for this paused action is recorded by
        // `resolve_pending_and_resume` (with the paused hash as `after`), not
        // here: only that frame still holds the paused hash and it must be
        // logged before the `pending_resolution` event to keep the chain valid.
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        *self = next;
        Ok(transition)
    }

    /// Commit a second pause during `resume_post_work` (Round 2 P0-1/P2):
    /// freeze the partially-resumed state, build the continuation carrying
    /// the explicit `space_applied: true` resume state (the action's
    /// space/worker bookkeeping was applied by the first segment of this
    /// same logical move), stamp the decision, store it on `self`, and return
    /// `Transition::Paused`. The chain position comes from the pause context;
    /// a missing position is a hard error rather than a silent restart from
    /// the chain head (which would re-apply effects).
    fn commit_second_pause(
        &mut self,
        mut next: Game,
        p: &crate::pending::PendingDecision,
        player: usize,
        step: crate::pending::ChainStep,
        completion: &crate::pending::WorkCompletion,
    ) -> Result<Transition, String> {
        let after_pos = p
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .zip(p.context.get("effect_index").and_then(|v| v.as_u64()))
            .map(|(ci, ei)| crate::pending::ChainPosition {
                card_index: ci as usize,
                effect_index: ei as usize,
            })
            .ok_or_else(|| "second pause without chain position in context".to_string())?;
        let phase = p
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        crate::card_events::settle_family_growth(
            &mut next,
            player,
            self.public.players[player].family,
        )?;
        let logged_before = next.state_hash();
        let new_resume = crate::pending::PostWorkResume {
            step,
            phase,
            after: after_pos,
            space_applied: true,
        };
        let continuation = crate::pending::Continuation::PostWork {
            player,
            resume: new_resume,
            completion: Box::new(completion.clone()),
        };
        let new_pending = crate::pending::PendingDecision {
            id: p.id,
            player,
            kind: p.kind.clone(),
            state_hash_before: logged_before,
            context: p.context.clone(),
            continuation,
        };
        next.pending = Some(new_pending.clone());
        *self = next;
        Ok(Transition::Paused(Box::new(new_pending)))
    }

    /// Internal: apply a validated pending resolution to the game state.
    ///
    /// Recording is deliberately NOT done here: `pending_resolution` events are
    /// appended by [`Self::record_pending_resolution`], which the two public
    /// resolvers call at the point where the event's `before`/`after` hashes
    /// form a valid replay chain. For a resumed work action that means AFTER the
    /// continuation, so the logged order is
    /// `work.before -> work.after == paused -> pending_resolution.after`.
    fn apply_bake_bread_optional_exchange(
        player: &mut Player,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
        confirmed: bool,
    ) -> Result<(), String> {
        if !confirmed {
            return Ok(());
        }
        // Payment, resource gain and bonus points commit atomically. A failed
        // payment or overflow leaves the decision and the player unchanged.
        let mut next = player.clone();
        next.supply.pay(give, give_amount)?;
        let received = next
            .supply
            .get(receive)
            .checked_add(receive_amount)
            .ok_or("resource overflow")?;
        next.supply.set(receive, received);
        next.bonus_points = next
            .bonus_points
            .checked_add(bonus_points)
            .ok_or("bonus points overflow")?;
        *player = next;
        Ok(())
    }

    fn run_ordered_effects(
        &mut self,
        pending: &PendingDecision,
        mut order: OrderedEffects,
    ) -> Result<(), String> {
        if order.effects.is_empty() {
            return Ok(());
        }
        let card_owner = order.card_owner;
        let player_count = self.public.players.len();
        let placement = match &pending.continuation {
            crate::pending::Continuation::PostWork { completion, .. }
            | crate::pending::Continuation::BeforeWork { completion, .. } => {
                completion.placement.as_ref()
            }
            crate::pending::Continuation::None
            | crate::pending::Continuation::RoundSpace
            | crate::pending::Continuation::RoundBoundary(_)
            | crate::pending::Continuation::HarvestWindow(_)
            | crate::pending::Continuation::HarvestReplan(_)
            | crate::pending::Continuation::ReturningHome(_) => None,
        };
        // Build dispatch context for the card owner
        let mut ctx = crate::card_events::DispatchContext {
            card_set: &self.card_set,
            player: self
                .public
                .players
                .get_mut(card_owner)
                .ok_or("invalid trigger owner")?,
            card_accumulations: &mut self.public.card_accumulations,
            cards: &mut self.cards,
            improvement_market: &mut self.public.improvement_market,
            delayed_well: &mut self.delayed_well,
            round: self.public.round,
            start_player: self.public.start_player,
            used_spaces: &self.public.used,
            // A140 ショベル運搬人 reads the OTHER clay accumulation
            well_food_schedule: Some(&mut self.public.well_food_schedule),
            // at resolution time; the paused state was committed after
            // the core action's take, so the current public map holds
            // exactly the amounts the original scan saw.
            accumulations: Some(&mut self.public.accumulations),
            animal_accumulations: Some(&self.public.animal_accumulations),
            event_budget: &mut self.event_budget,
            card_uses: &mut self.public.card_uses,
            card_uses_game: &mut self.public.card_uses_game,
            card_use_limits: &self.card_use_limits,
            pending: &mut self.pending,
            actor: pending.player,
            card_owner,
            beneficiary: card_owner,
            pause_permitted: false,
            previous_accumulations: placement.map(|p| &p.accumulations),
            previous_animal_accumulations: placement.map(|p| &p.animal_accumulations),
            worker_ordinal: placement.map_or(0, |p| p.ordinal),
        };

        let previous_family = ctx.player.family;
        let result = crate::card_events::execute_ordered_effects(
            &mut ctx,
            card_owner,
            order.phase,
            &order.trigger_data,
            player_count,
            order.effects.iter(),
        )?;
        crate::card_events::settle_family_growth(self, card_owner, previous_family)?;
        let Some((consumed, mut child)) = result else {
            return Ok(());
        };
        if !matches!(
            pending.continuation,
            crate::pending::Continuation::PostWork { .. }
        ) || !matches!(child.continuation, crate::pending::Continuation::None)
            || child.player != pending.player
        {
            return Err("unexpected ordered effect continuation".into());
        }
        // Keep the handler's payload and the parent's resume point. The
        // child concerns one effect; its card position is NOT the position
        // from which regular post-work scanning should restart.
        order.effects.drain(..consumed);
        child.context["ordered_effects"] =
            serde_json::to_value(order).map_err(|e| e.to_string())?;
        child.id = self.next_decision_id;
        self.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
        child.continuation = pending.continuation.clone();
        child.state_hash_before = self.state_hash();
        self.pending = Some(child);
        Ok(())
    }

    fn apply_pending_with_field_gains(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
        previous: &Game,
    ) -> Result<(), String> {
        use crate::field_sow_occ_ops::{settle_field_gains, FieldGainSource};
        self.apply_pending_resolution(pending, resolution)?;
        self.dispatch_room_build_rewards(pending.player, &previous.public.players[pending.player])?;
        let mut chosen = Vec::new();
        let source = match (&pending.kind, resolution) {
            (
                PendingKind::PlowFields { valid_sites, .. },
                PendingResolution::PlowFields { site_indices },
            ) => {
                chosen.extend(site_indices.iter().map(|&i| valid_sites[i]));
                FieldGainSource::CardPlow
            }
            (
                PendingKind::RoundSpace { .. },
                PendingResolution::RoundSpace {
                    detail: Some(crate::engine::Detail::Plow { .. }),
                    ..
                },
            ) => FieldGainSource::RoundSpacePlow,
            (
                PendingKind::RoundSpace { .. },
                PendingResolution::RoundSpace {
                    detail: Some(detail),
                    ..
                },
            ) => {
                if let Some(cells) = detail.chosen_field_order() {
                    chosen.extend_from_slice(cells);
                }
                FieldGainSource::CardPlow
            }
            (PendingKind::RoundSpace { .. } | PendingKind::Custom { .. }, _) => {
                FieldGainSource::CardPlow
            }
            _ => return Ok(()),
        };
        settle_field_gains(
            &self.card_set,
            &mut self.public.players,
            &previous.public.players[pending.player],
            self.public.round,
            source,
            &chosen,
        )
    }

    fn apply_pending_resolution(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        match (&pending.kind, resolution) {
            (
                PendingKind::BeforeWorkerExchange {
                    pay_good,
                    pay_amount,
                    gain_good,
                    gain_amount,
                    ..
                },
                PendingResolution::BeforeWorkerExchange { take },
            ) => {
                if !*take {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                player.supply.pay(*pay_good, *pay_amount)?;
                let next_val = player
                    .supply
                    .get(*gain_good)
                    .checked_add(*gain_amount)
                    .ok_or("resource overflow")?;
                player.supply.set(*gain_good, next_val);
                Ok(())
            }
            (
                PendingKind::RoundSpace { round, entries },
                PendingResolution::RoundSpace { entry, detail },
            ) => {
                if *round != self.public.round || pending.player >= self.public.players.len() {
                    return Err("stale round-space decision".into());
                }
                let offered = entries.get(*entry).ok_or("invalid reservation index")?;
                let player = &mut self.public.players[pending.player];
                let scheduled = player
                    .round_space_deliveries
                    .get_mut(round)
                    .ok_or("reservation missing")?;
                let actual: Vec<_> = scheduled
                    .iter()
                    .filter(|item| item.action.is_some())
                    .cloned()
                    .collect();
                if actual != *entries {
                    return Err("reservation list changed since decision".into());
                }
                let index = scheduled
                    .iter()
                    .position(|item| item == offered)
                    .ok_or("reservation missing")?;
                let delivery = scheduled.remove(index);
                if scheduled.is_empty() {
                    player.round_space_deliveries.remove(round);
                }
                self.execute_round_space_delivery(pending.player, delivery, detail.as_ref())
            }
            (
                PendingKind::BeforeBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                    ..
                },
                PendingResolution::BeforeBakeBreadOptionalExchange { confirmed },
            )
            | (
                PendingKind::AfterBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                    ..
                },
                PendingResolution::AfterBakeBreadOptionalExchange { confirmed },
            ) => Self::apply_bake_bread_optional_exchange(
                &mut self.public.players[pending.player],
                *give,
                *give_amount,
                *receive,
                *receive_amount,
                *bonus_points,
                *confirmed,
            ),
            (PendingKind::ChooseGain { .. }, PendingResolution::ChooseGain { chosen }) => {
                let player = &mut self.public.players[pending.player];
                let next = player
                    .supply
                    .get(chosen.good)
                    .checked_add(chosen.amount)
                    .ok_or("resource overflow")?;
                player.supply.set(chosen.good, next);
                Ok(())
            }
            (PendingKind::ChoosePayment { .. }, PendingResolution::ChoosePayment { chosen }) => {
                let player = &mut self.public.players[pending.player];
                // Atomic payment: a multi-good cost is paid against a copy and
                // only committed once every good succeeded, so a shortage on
                // the second good cannot leave the first one deducted.
                let mut paid = player.supply.clone();
                for (good, amount) in &chosen.cost {
                    paid.pay(*good, *amount)?;
                }
                player.supply = paid;
                Ok(())
            }
            (
                PendingKind::DelayedWellRelief { recipients, .. },
                PendingResolution::DelayedWellRelief { confirmed },
            ) => {
                if *confirmed {
                    for id in recipients {
                        self.public.players[*id].supply.food += 1;
                    }
                }
                Ok(())
            }
            (
                PendingKind::ChooseTriggerOrder {
                    phase,
                    site: _site,
                    triggers,
                },
                PendingResolution::ChooseTriggerOrder { chosen_order },
            ) => {
                let triggerable: Vec<crate::card_events::TriggerableEffect> =
                    serde_json::from_value(
                        pending
                            .context
                            .get("triggerable_effects")
                            .cloned()
                            .ok_or("missing triggerable_effects in context")?,
                    )
                    .map_err(|e| e.to_string())?;
                if triggerable.len() != triggers.len() {
                    return Err("triggerable effects count mismatch".into());
                }

                // Get the card owner from context
                let card_owner = pending
                    .context
                    .get("card_owner")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(pending.player as u64) as usize;

                // Rebuild the phase trigger data captured at pause time, so
                // condition re-checks at resolution see the exact same context
                // (space/bake/clay-construction/used spaces) as the original
                // scan. Without this the Fishing-only effects would re-check
                // against an empty trigger (space=None) and be skipped
                // silently, applying nothing (Issue #270 R4 verification).
                let trigger_data: crate::card_events::PhaseTriggerData = pending
                    .context
                    .get("trigger_data")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .ok_or("missing trigger_data in ChooseTriggerOrder context")?;

                // validate_resolution checked the full permutation above.
                let effects = chosen_order
                    .iter()
                    .map(|&i| triggerable[i].clone())
                    .collect();
                self.run_ordered_effects(
                    pending,
                    OrderedEffects {
                        card_owner,
                        phase: *phase,
                        trigger_data,
                        effects,
                    },
                )
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload }) => {
                if pending.is_stock_protector_offer() {
                    let crate::pending::Continuation::PostWork {
                        player,
                        completion,
                        resume,
                    } = &pending.continuation
                    else {
                        return Err("B094 requires a real fencing work action".into());
                    };
                    if *player != pending.player
                        || completion.action.space != Space::Fencing
                        || resume.step != crate::pending::ChainStep::FinishPlacement
                        || self
                            .stock_protector_offer(*player, Space::Fencing, resume.space_applied)
                            .is_none()
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid fencing follow-up".into());
                    }
                    return Ok(());
                }

                if let Some((cost, options)) = pending.b166_purchase() {
                    let choice = payload
                        .get("option")
                        .ok_or("choose a cattle destination or decline")?;
                    if choice.is_null() {
                        return Ok(());
                    }
                    let choice = choice
                        .as_u64()
                        .and_then(|i| usize::try_from(i).ok())
                        .and_then(|i| options.get(i))
                        .ok_or("invalid cattle destination")?;
                    let player = &mut self.public.players[pending.player];
                    let mut settled = player.clone();
                    settled.supply.pay(Good::Food, cost)?;
                    if choice.cook == 1 {
                        let gain = crate::future_delivery_ops::cook_value_for_player(
                            &settled,
                            Animal::Cattle,
                        )
                        .ok_or("cannot cook the purchased cattle")?;
                        settled
                            .supply
                            .food
                            .checked_add(gain)
                            .ok_or("food count overflow")?;
                    }
                    crate::engine::place_animals(
                        &mut settled,
                        choice,
                        1,
                        &self.card_set.definitions,
                    )?;
                    if choice.cook == 0 {
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut settled,
                        )?;
                    }
                    *player = settled;
                    return Ok(());
                }

                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some(crate::returning_home::RETURNING_HOME_DECISION_TYPE)
                {
                    return crate::returning_home::apply_returning_home_resolution(
                        self, pending, payload,
                    );
                }
                // C142 てき屋 (Market Crier): atomic owner yes/no on the
                // grain+vegetable bundle; other players' grain rides on the
                // same decision. Declined => nothing at all. The state-hash
                // check on resolve_pending/replay keeps this from ever
                // granting twice.
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_bundle_gain")
                {
                    let confirmed = match payload.get("confirmed").and_then(|v| v.as_bool()) {
                        Some(choice) => choice,
                        None if pending.context.get("ordered_effects").is_some() => {
                            return Err("expected a boolean bundle decision".into())
                        }
                        None => false, // preserve legacy stand-alone decisions
                    };
                    if confirmed {
                        let owner = pending
                            .context
                            .get("owner")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(pending.player as u64)
                            as usize;
                        let owner_goods: Vec<(Good, u32)> = serde_json::from_value(
                            pending
                                .context
                                .get("owner_goods")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid owner_goods in pending context: {e}"))?;
                        let others_good: Good = serde_json::from_value(
                            pending
                                .context
                                .get("others_good")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid others_good in pending context: {e}"))?;
                        let others_amount = pending
                            .context
                            .get("others_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let owner_player = &mut self.public.players[owner];
                        for (good, amount) in &owner_goods {
                            owner_player.supply.gain(*good, *amount);
                        }
                        for (idx, p) in self.public.players.iter_mut().enumerate() {
                            if idx == owner {
                                continue;
                            }
                            p.supply.gain(others_good, others_amount);
                        }
                    }
                    Ok(())
                } else
                // Check if this is an A118 harvest field optional exchange
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("harvest_field_optional_exchange")
                {
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let cost_str = pending.context.get("cost").and_then(|v| v.as_str());
                        let cost_amount = pending
                            .context
                            .get("cost_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let gain_str = pending.context.get("gain").and_then(|v| v.as_str());
                        let gain_amount = pending
                            .context
                            .get("gain_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;

                        // Parse Good from the Debug name the payload
                        // carries. An unknown name is a hard error, not a
                        // silent drop (PR #385 review P3): the payload is
                        // engine-written, so failure means tampering or an
                        // untaught variant.
                        let cost_good = cost_str.map(good_from_debug_name).transpose()?;
                        let gain_good = gain_str.map(good_from_debug_name).transpose()?;

                        if let (Some(cost_good), Some(gain_good)) = (cost_good, gain_good) {
                            let player = &mut self.public.players[pending.player];
                            // Pay cost
                            player.supply.pay(cost_good, cost_amount)?;
                            // Gain resource
                            let next = player
                                .supply
                                .get(gain_good)
                                .checked_add(gain_amount)
                                .ok_or("resource overflow")?;
                            player.supply.set(gain_good, next);
                        }
                    }
                    Ok(())
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_bake_bread_optional_exchange")
                {
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let cost_good: Good = serde_json::from_value(
                            pending
                                .context
                                .get("cost_good")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid cost_good in pending context: {e}"))?;
                        let cost_amount = pending
                            .context
                            .get("cost_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let gain_good: Good = serde_json::from_value(
                            pending
                                .context
                                .get("gain_good")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid gain_good in pending context: {e}"))?;
                        let gain_amount = pending
                            .context
                            .get("gain_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let bonus_points = pending
                            .context
                            .get("bonus_points")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let pts_i32 = i32::try_from(bonus_points)
                            .map_err(|_| "bonus points overflow".to_owned())?;
                        let player = &mut self.public.players[pending.player];
                        player.supply.pay(cost_good, cost_amount)?;
                        let next = player
                            .supply
                            .get(gain_good)
                            .checked_add(gain_amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(gain_good, next);
                        player.bonus_points = player
                            .bonus_points
                            .checked_add(pts_i32)
                            .ok_or("bonus points overflow")?;
                    }
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload, .. }
                        if payload.get("type").and_then(|v| v.as_str())
                            == Some("optional_family_growth_penalty")
                ) {
                    let crate::pending::PendingKind::Custom {
                        payload: pending_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    let delta = pending_payload
                        .get("bonus_point_delta")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(-2) as i32;
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let p = &mut self.public.players[pending.player];
                        if p.family < 5 && usize::from(p.family) < p.rooms() {
                            let before = p.family;
                            p.family += 1;
                            p.bonus_points += delta;
                            crate::card_events::settle_own_family_growth(
                                self,
                                pending.player,
                                before,
                            )?;
                        }
                    }
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload, .. }
                        if payload.get("type").and_then(|v| v.as_str())
                            == Some("after_worker_optional")
                ) {
                    // B017/B060/B063 optional after-worker effects: the
                    // resolution payload confirms or declines the owner's
                    // choice (data/bga-card-tests B017-declined,
                    // B060-decline, B063-decline). The shared resolver in
                    // card_events applies payment + effect on confirmation;
                    // a decline changes nothing.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let beneficiary = pending.player;
                    // B147 緑衣の狩人: the shared resolver pays and places the
                    // gained animal; the animal-acquisition bonus scan (A153
                    // 豚持ち / B154 羊持ち) needs the card set, so it runs
                    // here after a confirmed pay — the same award the
                    // `optional_buy_animal` path applies below.
                    let pay_gain_animal = matches!(
                        &pending.kind,
                        crate::pending::PendingKind::Custom { payload, .. }
                            if payload.get("action").and_then(|v| v.as_str())
                                == Some("optional_pay_good_gain_animal")
                    );
                    crate::card_events::apply_after_worker_optional_decision(
                        pending,
                        &mut self.public.players[beneficiary],
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        Some(&mut self.public.accumulations),
                        self.public.round,
                        confirmed,
                    )?;
                    if pay_gain_animal && confirmed {
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut self.public.players[beneficiary],
                        )?;
                    }
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload: p, .. }
                        if p.get("type").and_then(|v| v.as_str())
                            == Some("after_worker_optional_animal_exchange")
                ) {
                    // A164 柴刈り (Wood Worker): confirmed => pay the wood,
                    // return it to the used accumulation space (spec
                    // `return_to: accumulation_space`), and place the gained
                    // animal through the derived plan with the card set (the
                    // acquisition-bonus scan needs it, so this branch is
                    // resolved here instead of in the shared B017 resolver).
                    // Declined => nothing at all.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !confirmed {
                        return Ok(());
                    }
                    let crate::pending::PendingKind::Custom {
                        payload: kind_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    let cost_good: Good = serde_json::from_value(
                        kind_payload
                            .get("cost_good")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid cost_good in pending kind: {e}"))?;
                    let cost_amount = kind_payload
                        .get("cost_amount")
                        .and_then(|v| v.as_u64())
                        .ok_or("after-worker animal exchange missing cost_amount")?
                        as u32;
                    let space: Space = serde_json::from_value(
                        kind_payload
                            .get("space")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid space in pending kind: {e}"))?;
                    let space_return_amount = kind_payload
                        .get("space_return_amount")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(u64::from(cost_amount))
                        as u32;
                    let animal: Animal = serde_json::from_value(
                        kind_payload
                            .get("animal")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid animal in pending kind: {e}"))?;
                    let animal_amount = kind_payload
                        .get("animal_amount")
                        .and_then(|v| v.as_u64())
                        .ok_or(
                        "after-worker animal exchange missing animal_amount",
                    )? as u32;
                    {
                        let player = &mut self.public.players[pending.player];
                        player.supply.pay(cost_good, cost_amount)?;
                    }
                    if space_return_amount > 0 {
                        *self.public.accumulations.entry(space).or_insert(0) += space_return_amount;
                    }
                    let player = &mut self.public.players[pending.player];
                    let plan = crate::card_events::auto_animal_plan(player, animal, animal_amount);
                    crate::engine::place_animals(
                        player,
                        &plan,
                        animal_amount,
                        &self.card_set.definitions,
                    )
                    .map_err(|e| format!("animal placement failed: {e}"))?;
                    crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload: p, .. }
                        if matches!(
                            p.get("type").and_then(|v| v.as_str()),
                            Some("buy_building_resource")
                                | Some("optional_buy_animal" | "optional_family_growth_after_room")
                        )
                ) {
                    let crate::pending::PendingKind::Custom {
                        payload: pending_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    if pending_payload.get("type").and_then(|v| v.as_str())
                        == Some("buy_building_resource")
                    {
                        let Some(good_str) = payload.get("good").and_then(|v| v.as_str()) else {
                            return Ok(());
                        };
                        if good_str == "none" {
                            return Ok(());
                        }
                        let good = match good_str {
                            "wood" => Good::Wood,
                            "clay" => Good::Clay,
                            "reed" => Good::Reed,
                            "stone" => Good::Stone,
                            _ => {
                                return Err(format!(
                                    "unsupported building resource for buy_building_resource: {good_str}"
                                ));
                            }
                        };
                        let cost = if good == Good::Stone {
                            pending_payload
                                .get("stone_food_cost")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(2) as u32
                        } else {
                            pending_payload
                                .get("wood_clay_reed_food_cost")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(1) as u32
                        };
                        let player = &mut self.public.players[pending.player];
                        player.supply.pay(Good::Food, cost)?;
                        player.supply.set(good, player.supply.get(good) + 1);
                        Ok(())
                    } else if pending_payload.get("type").and_then(|v| v.as_str())
                        == Some("optional_buy_animal")
                    {
                        let Some(animal_str) = payload.get("animal").and_then(|v| v.as_str())
                        else {
                            return Ok(());
                        };
                        if animal_str == "none" {
                            return Ok(());
                        }
                        let animal = match animal_str {
                            "sheep" => Animal::Sheep,
                            "boar" => Animal::Boar,
                            "cattle" => Animal::Cattle,
                            _ => {
                                return Err(format!(
                                    "unsupported animal for optional_buy_animal: {animal_str}"
                                ));
                            }
                        };
                        let mode = pending_payload
                            .get("mode")
                            .and_then(|v| v.as_str())
                            .unwrap_or("table");
                        let food_cost = if mode == "same" {
                            let expected = pending_payload
                                .get("animal")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if expected != animal_str {
                                return Err(format!(
                                    "optional_buy_animal expected {expected}, got {animal_str}"
                                ));
                            }
                            pending_payload
                                .get("food_cost")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(1) as u32
                        } else {
                            let key = match animal {
                                Animal::Sheep => "sheep_food",
                                Animal::Boar => "boar_food",
                                Animal::Cattle => "cattle_food",
                            };
                            pending_payload
                                .get(key)
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u32
                        };
                        let plan: crate::engine::AnimalPlan =
                            if let Some(plan_val) = payload.get("plan") {
                                serde_json::from_value(plan_val.clone())
                                    .map_err(|e| format!("invalid animal plan: {e}"))?
                            } else {
                                crate::engine::AnimalPlan {
                                    animal,
                                    to_pastures: vec![],
                                    to_stables: vec![],
                                    pet: true,
                                    cook: 0,
                                    discard: 0,
                                    to_cards: vec![],
                                }
                            };
                        if plan.animal != animal {
                            return Err("animal plan species mismatch".into());
                        }
                        let player = &mut self.public.players[pending.player];
                        if food_cost > 0 {
                            player.supply.pay(Good::Food, food_cost)?;
                        }
                        crate::engine::place_animals(player, &plan, 1, &self.card_set.definitions)
                            .map_err(|e| format!("animal placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            player,
                        )?;
                        Ok(())
                    } else {
                        let confirmed = payload
                            .get("confirmed")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        if !confirmed {
                            return Ok(());
                        }
                        let wood_cost = pending_payload
                            .get("wood_cost")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1) as u32;
                        let grain_cost = pending_payload
                            .get("grain_cost")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1) as u32;
                        let player = &mut self.public.players[pending.player];
                        if player.family >= 5 || usize::from(player.family) >= player.rooms() {
                            return Err(
                                "room-requiring family growth requires an empty room and family < 5"
                                    .into(),
                            );
                        }
                        player.supply.pay(Good::Wood, wood_cost)?;
                        player.supply.pay(Good::Grain, grain_cost)?;
                        let before = player.family;
                        player.family += 1;
                        crate::card_events::settle_own_family_growth(self, pending.player, before)?;
                        Ok(())
                    }
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_take_other_accumulation")
                {
                    // A137 川辺の羊飼い (Riverside Shepherd): the owner confirmed
                    // the optional take from the paired accumulation space. One
                    // item moves from that space (goods ledger for the Reed
                    // Bank, animal-market ledger for the Sheep Market) to the
                    // owner; a decline changes nothing. The state-hash check on
                    // resolve_pending/replay keeps this from moving twice.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !confirmed {
                        return Ok(());
                    }
                    let other_space: Space = pending
                        .context
                        .get("other_space")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .ok_or("A137 decision missing other_space")?;
                    let animal_side = pending
                        .context
                        .get("animal_side")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if animal_side {
                        // Reed Bank use: 1 sheep standing on the Sheep Market.
                        let standing = self
                            .public
                            .animal_accumulations
                            .get(&other_space)
                            .copied()
                            .unwrap_or(0);
                        match standing {
                            0 => return Err("A137 cannot take sheep from an empty space".into()),
                            1 => {
                                let _ = self.public.animal_accumulations.remove(&other_space);
                            }
                            _ => {
                                self.public
                                    .animal_accumulations
                                    .insert(other_space, standing - 1);
                            }
                        }
                        let player = &mut self.public.players[pending.player];
                        let plan = crate::card_events::auto_animal_plan(player, Animal::Sheep, 1);
                        crate::engine::place_animals(player, &plan, 1, &self.card_set.definitions)
                            .map_err(|e| format!("A137 sheep placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            player,
                        )?;
                    } else {
                        // Sheep Market use: 1 reed standing on the Reed Bank.
                        let standing = self
                            .public
                            .accumulations
                            .get(&other_space)
                            .copied()
                            .unwrap_or(0);
                        match standing {
                            0 => return Err("A137 cannot take reed from an empty space".into()),
                            1 => {
                                let _ = self.public.accumulations.remove(&other_space);
                            }
                            _ => {
                                self.public.accumulations.insert(other_space, standing - 1);
                            }
                        }
                        let player = &mut self.public.players[pending.player];
                        let next = player
                            .supply
                            .get(Good::Reed)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        player.supply.set(Good::Reed, next);
                    }
                    Ok(())
                } else {
                    if pending.context.get("type").and_then(|v| v.as_str())
                        == Some(crate::round_boundary::ROUND_BOUNDARY_OFFER_CONTEXT_TYPE)
                    {
                        let offer: crate::round_boundary::RoundBoundaryOffer = pending
                            .context
                            .get("offer")
                            .cloned()
                            .and_then(|v| serde_json::from_value(v).ok())
                            .ok_or("missing offer in round_boundary_offer context")?;
                        let resolution: crate::round_boundary::RoundBoundaryResolution =
                            serde_json::from_value(payload.clone())
                                .map_err(|e| format!("invalid round_boundary resolution: {e}"))?;
                        if let Some(offer) = crate::round_boundary::acquirer_offer(pending) {
                            return crate::round_boundary::resolve_acquirer(
                                self, &offer, resolution,
                            );
                        }
                        let beneficiary = pending.player;
                        let _ = crate::round_boundary::apply_offer_resolution(
                            &mut self.public.players[beneficiary],
                            &offer,
                            &resolution,
                        )?;
                        return Ok(());
                    }
                    // Extensible: other custom effects handle their own payload
                    Ok(())
                }
            }
            (
                PendingKind::BuildStable {
                    valid_sites,
                    wood_cost,
                    ..
                },
                PendingResolution::BuildStable { site_index },
            ) => {
                // `None` declines the optional effect (spec A015 is
                // `optional: true`): nothing is built and nothing is paid.
                let Some(&position) = site_index.as_ref() else {
                    return Ok(());
                };
                // The resolution addresses the offered candidate list; the
                // engine maps the position back to the farm site it was
                // built from (same convention as the A023 candidate list).
                let site = valid_sites[position];
                let player = &mut self.public.players[pending.player];
                if !matches!(
                    player.farm[site].tile,
                    crate::model::Tile::Empty | crate::model::Tile::Pasture { .. }
                ) {
                    return Err("site not empty for stable".into());
                }
                crate::engine::build_free_stable(player, site, *wood_cost)
            }
            (
                PendingKind::PlowFields {
                    valid_sites, cost, ..
                },
                PendingResolution::PlowFields { site_indices },
            ) => {
                // An empty choice declines the optional effect (nothing paid,
                // nothing plowed); otherwise the positions address the offered
                // candidate list.
                if site_indices.is_empty() {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                for &idx in site_indices {
                    let site = valid_sites[idx];
                    if !matches!(player.farm[site].tile, crate::model::Tile::Empty) {
                        return Err("site not empty for plow".into());
                    }
                    if player.farm[site].stable {
                        return Err("cannot plow where stable exists".into());
                    }
                }
                if let Some((good, cost_amt)) = cost {
                    player.supply.pay(*good, *cost_amt)?;
                }
                for &idx in site_indices {
                    let site = valid_sites[idx];
                    player.farm[site].tile = crate::model::Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                }
                Ok(())
            }
            (
                PendingKind::ImprovementAction {
                    available_improvements,
                    must_spend_stone,
                    ..
                },
                PendingResolution::ImprovementAction { improvement_index },
            ) => self.buy_offered_major_improvement(
                pending.player,
                available_improvements,
                *improvement_index,
                *must_spend_stone,
            ),
            (
                PendingKind::MajorOrMinorImprovementAction { options, .. },
                PendingResolution::MajorOrMinorImprovementAction { option },
            ) => {
                // A095 釣り師: the granted "Major or Minor Improvement" action
                // plays exactly one improvement and nothing else. `None`
                // declines (only a declinable decision may offer that; the
                // pattern `validate_resolution` already refused it otherwise).
                let Some(position) = option else {
                    return Ok(());
                };
                let candidate = options
                    .get(*position)
                    .ok_or("invalid major-or-minor improvement index")?;
                match candidate {
                    crate::pending::MajorOrMinorOption::Major { improvement_id, .. } => {
                        // Re-resolve the offered market entry from its stable
                        // ID, never from the stored index: the market shrinks
                        // as improvements are bought, so a stale index could
                        // otherwise name a different improvement. The engine's
                        // canonical purchase applies the same cost/discount
                        // rules as the Major Improvement space (and its Well
                        // schedule side effect); instant baking stays 0 —
                        // the granted action does not bake.
                        let item = *Improvement::ALL
                            .iter()
                            .find(|improvement| improvement.id() == improvement_id.as_str())
                            .ok_or("unknown major improvement in decision")?;
                        let round = self.public.round;
                        let player = &mut self.public.players[pending.player];
                        crate::engine::buy_major_improvement(
                            player,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            round,
                            item,
                            &self.card_set.definitions,
                        )
                    }
                    crate::pending::MajorOrMinorOption::Minor { card_id, .. } => {
                        // A minor improvement is a hand card, played through
                        // the same chain as every other "Major or Minor
                        // Improvement" action: validate + pay, move hand ->
                        // played, then dispatch its own Replace/Before phases
                        // as an improvement action (so A109's after-improvement
                        // trigger and the printed pass-left destination both
                        // apply). The pending slot is empty here by
                        // construction, so the dispatcher cannot re-enter it.
                        // Issue #2121: we use dispatch_play_with_accumulations
                        // to thread the REAL public.card_accumulations through,
                        // not a throwaway local map.
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[pending.player],
                            &mut self.public.players[pending.player],
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            self.public.round,
                            0,
                        )?;
                        let mut ctx = crate::card_zones::CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        crate::card_zones::play_from_hand(&mut ctx, pending.player, card_id)
                            .map_err(|e| e.to_string())?;
                        self.load_played_card_stacks(pending.player, card_id);
                        // Thread the REAL `public.card_accumulations`: the base
                        // `dispatch_play` builds a throwaway map, so an on-play
                        // card counter (`OnPlayPlaceOnCard`) would be written to
                        // a map that is dropped here. Every other card-play path
                        // in the engine threads the public map (issue #2121).
                        crate::card_events::dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            pending.player,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            true, // a Major-or-Minor Improvement action
                            None, // no played_on_space: granted action from pause
                        )?;
                        let num_players = self.public.players.len();
                        let card_set = self.card_set.clone();
                        let mut ctx = crate::card_zones::CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        crate::card_zones::handle_post_play_destination(
                            &mut ctx,
                            &card_set,
                            pending.player,
                            card_id,
                            num_players,
                        )
                        .map_err(|e| e.to_string())
                    }
                }
            }
            (
                PendingKind::SowOneField { options, .. },
                PendingResolution::SowOneField { option },
            ) => {
                // A115 森林官: the granted sow plants exactly one field through
                // the canonical engine sow (empty-field check, B068
                // vegetable-only gate, B115 extra handling, sow yield), so the
                // granted action and the ordinary sow space can never
                // disagree. The after-sow trigger then fires exactly as it
                // does for the sow spaces; the payload records
                // `action_space: None` (no sow space was used) and
                // `is_unconditional: false` (a restricted one-field sow), so
                // unrestricted-only cards (A079/C073/D017/B054) do not fire
                // while E050's granted-sow variant does.
                let planting = options.get(*option).ok_or("invalid sow option index")?;
                {
                    let player = &mut self.public.players[pending.player];
                    crate::engine::sow(player, std::slice::from_ref(planting))?;
                }
                let player = &mut self.public.players[pending.player];
                let payload = crate::sow_hooks::SowPayload::from_plantings(
                    player,
                    None,
                    false,
                    std::slice::from_ref(planting),
                    &[],
                );
                self.dispatch_after_sow_with_payload(pending.player, payload)?;
                Ok(())
            }
            (
                PendingKind::SiteManagerPurchase { options },
                PendingResolution::SiteManagerPurchase {
                    option_index,
                    baking,
                },
            ) => self.resolve_site_manager_purchase(pending.player, options, *option_index, baking),
            (PendingKind::BakeBread { .. }, PendingResolution::BakeBread { confirmed }) => {
                if *confirmed {
                    // Execute the granted Bake Bread action with the engine's
                    // canonical baking (oven capacity/rate table), so the
                    // granted action and the space action can never disagree.
                    crate::engine::bake_bread_max(&mut self.public.players[pending.player])
                        .map(|_| ())
                } else {
                    Ok(())
                }
            }
            (
                PendingKind::BuildRooms {
                    valid_sites,
                    reed_discount_per_room,
                    ..
                },
                choice @ (PendingResolution::BuildRooms { sites }
                | PendingResolution::BuildRoomsWithWood { sites, .. }),
            ) => {
                let wood_sites = match choice {
                    PendingResolution::BuildRoomsWithWood { wood_sites, .. } => {
                        crate::engine::check_wood_sites(sites, wood_sites)?;
                        wood_sites.as_slice()
                    }
                    _ => &[][..],
                };
                let mut projected = self.public.players[pending.player].clone();
                if sites.len() >= 2 && projected.played_cards.iter().any(|id| id == "A014") {
                    if !sites.iter().all(|site| valid_sites.contains(site)) {
                        return Err("chosen room site was not offered by the A149 action".into());
                    }
                    crate::engine::build_room_bundle(
                        &mut projected,
                        sites,
                        wood_sites,
                        *reed_discount_per_room,
                        Some(&self.card_set),
                        Some(self.public.round),
                        false,
                    )
                    .map_err(|e| format!("A149 room build failed: {e}"))?;
                } else {
                    for (idx, &site) in sites.iter().enumerate() {
                        if !valid_sites.contains(&site) {
                            return Err(
                                "chosen room site was not offered by the A149 action".into()
                            );
                        }
                        if wood_sites.contains(&site) {
                            crate::engine::build_room_with_payment(
                                &mut projected,
                                site,
                                *reed_discount_per_room,
                                Some(&self.card_set),
                            )?;
                            continue;
                        }
                        if !crate::engine::can_build_room_with_reed_discount(
                            &projected,
                            *reed_discount_per_room,
                        ) {
                            return Err("room is not affordable during the A149 action".into());
                        }
                        crate::engine::build_room_with_reed_discount_for_batch(
                            &mut projected,
                            site,
                            *reed_discount_per_room,
                            sites.len() - idx,
                        )
                        .map_err(|e| format!("A149 room build failed: {e}"))?;
                    }
                }
                if !sites.is_empty() {
                    crate::card_events::award_pending_room_build_gains(
                        &self.card_set,
                        &self.public.players[pending.player],
                        &mut projected,
                    )?;
                }
                self.public.players[pending.player] = projected;
                Ok(())
            }
            (
                PendingKind::ChooseAnimalPlacement { .. },
                PendingResolution::ChooseAnimalPlacement { plan },
            ) => {
                let player = &mut self.public.players[pending.player];
                crate::engine::place_animals(
                    player,
                    plan,
                    plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                        + plan.to_stables.len() as u32
                        + u32::from(plan.pet)
                        + plan.cook
                        + plan.discard
                        + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>(),
                    &self.card_set.definitions,
                )
                .map_err(|e| format!("animal placement failed: {e}"))?;
                // A153/B154: pending-resolution placement completed — the spec
                // trigger `after_animal_acquisition` evaluates after every
                // acquisition route.
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                Ok(())
            }
            (
                PendingKind::AfterRenovationBuildStable { .. },
                PendingResolution::AfterRenovationBuildStable { cell },
            ) => {
                // B016 解体ハンマー: build the chosen stable at wood cost 0
                // (site legality is re-checked so a stale decision can never
                // place a stable illegally), or decline and change nothing.
                let player = &mut self.public.players[pending.player];
                match cell {
                    None => Ok(()),
                    Some(cell) => crate::engine::build_stable_with_wood(player, *cell, 0)
                        .map_err(|e| format!("renovation stable failed: {e}")),
                }
            }
            (
                PendingKind::Renovate {
                    source_card,
                    cost,
                    target_house,
                }
                | PendingKind::RenovationPayment {
                    source_card,
                    cost,
                    target_house,
                    ..
                },
                choice @ (PendingResolution::Renovate { .. } | PendingResolution::RenovateWithWood),
            ) => {
                if source_card == "D002"
                    && self
                        .card_set
                        .definition(source_card)
                        .is_some_and(crate::on_play_real_actions::is_dwelling_plan)
                {
                    return crate::on_play_real_actions::finish_dwelling_plan(
                        self,
                        pending.player,
                        choice,
                    );
                }
                crate::engine::settle_renovation_decision(
                    &mut self.public.players[pending.player],
                    &self.card_set,
                    *cost,
                    *target_house,
                    choice,
                )
                .map_err(|e| format!("card renovation failed: {e}"))
            }
            (PendingKind::FurrowsSow { .. }, PendingResolution::FurrowsSow { planting }) => {
                if !crate::on_play_real_actions::is_furrows_pending(self, pending, pending.player) {
                    return Err("Furrows requires a normal play by the active player".into());
                }
                crate::on_play_real_actions::finish_furrows(self, pending.player, planting.as_ref())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestBonusAndRefreshPlans { choice },
            )
            | (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, .. },
            ) if payload.offer.follow_up
                == Some(
                    crate::harvest_window_and_adjacency::HarvestFollowUpAction::BonusPointExchange,
                ) =>
            {
                self.apply_harvest_bonus_offer(pending, payload, *choice)
            }
            (
                PendingKind::FinalHarvestBonus { card_id, maximum },
                PendingResolution::FinalHarvestBonus { count },
            ) => {
                use crate::harvest_window_and_adjacency::HarvestSubStage;
                let player = &mut self.public.players[pending.player];
                if self.public.round != 14
                    || self.public.finished
                    || !matches!(&pending.continuation,
                        crate::pending::Continuation::HarvestWindow(window)
                        if window.round == 14 && window.paused_stage == HarvestSubStage::EndOfHarvest)
                    || !player.played_cards.contains(card_id)
                {
                    return Err("final bonus exchange requires its real final harvest offer".into());
                }
                let rule = crate::harvest::final_bonus_exchange_rule(&self.card_set, card_id)
                    .ok_or("final bonus exchange requires a valid played card")?;
                if *maximum
                    != crate::bonus_scoring_ops::max_affordable_harvest_exchanges(player, rule)
                {
                    return Err("final bonus exchange no longer matches its offer".into());
                }
                crate::bonus_scoring_ops::apply_harvest_bonus_exchange(player, rule, *count)?;
                Ok(())
            }
            (
                PendingKind::PlaceAdditionalWorker {
                    player,
                    offered_spaces,
                    allow_occupied,
                    execute_space_action,
                    consume_quota,
                    ..
                },
                PendingResolution::PlaceAdditionalWorker { action },
            ) => {
                let Some(act) = action else {
                    return Ok(());
                };
                if *player != pending.player || *player >= self.public.players.len() {
                    return Err("additional worker player mismatch".into());
                }
                if !offered_spaces.contains(&act.space) {
                    return Err(
                        "chosen space was not offered by the additional worker decision".into(),
                    );
                }
                let all_available = self.public.available_spaces(
                    self.config.players,
                    self.config.additional_action_space_enabled,
                    self.card_set.enabled(),
                );
                if !all_available.contains(&act.space) {
                    return Err(format!(
                        "additional worker space {:?} is not available",
                        act.space
                    ));
                }
                if act.space.additional_for(self.config.players)
                    && self
                        .public
                        .used
                        .iter()
                        .any(|s| *s != act.space && s.additional_for(self.config.players))
                {
                    return Err(
                        "another mutually-exclusive additional space is already used".into(),
                    );
                }
                if !*allow_occupied && self.public.used.contains(&act.space) {
                    return Err(format!(
                        "additional worker space {:?} is already occupied",
                        act.space
                    ));
                }
                if *consume_quota {
                    let needed = if matches!(
                        pending.continuation,
                        crate::pending::Continuation::PostWork { resume, .. }
                            if !resume.space_applied
                    ) {
                        2
                    } else {
                        1
                    };
                    if self.public.remaining_placements(*player) < needed {
                        return Err(
                            "player has no remaining worker quota for additional placement".into(),
                        );
                    }
                }
                if *execute_space_action {
                    self.execute_work(*player, act)?;
                }
                if *consume_quota {
                    self.commit_worker_placement(*player, act.space);
                } else {
                    self.commit_extra_worker_placement(*player, act.space);
                }
                Ok(())
            }
            (PendingKind::HarvestFeedingPlans, PendingResolution::HarvestFeedingPlans { .. })
            | (PendingKind::HarvestBreedingPlans, PendingResolution::HarvestBreedingPlans { .. })
                if matches!(
                    pending.continuation,
                    crate::pending::Continuation::HarvestReplan(_)
                ) =>
            {
                Ok(())
            }
            (
                PendingKind::ChooseAnimalDouble { options, .. },
                PendingResolution::ChooseAnimalDouble {
                    animal,
                    animal_plan,
                },
            ) => {
                // E138: gain a number of the chosen species equal to its
                // pre-effect count (captured in the offered options).
                let amount = options
                    .iter()
                    .find(|(a, _)| a == animal)
                    .map(|(_, count)| *count)
                    .ok_or("choose_animal_double animal not offered")?;
                let player = &mut self.public.players[pending.player];
                let plan = animal_plan.clone().unwrap_or_else(|| {
                    crate::card_events::auto_animal_plan(player, *animal, amount)
                });
                crate::engine::place_animals(player, &plan, amount, &self.card_set.definitions)
                    .map_err(|e| format!("choose_animal_double placement failed: {e}"))?;
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                Ok(())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, .. },
            ) if payload.offer.stage
                == crate::harvest_window_and_adjacency::HarvestSubStage::BreedingPhase
                && payload.offer.follow_up.as_ref()
                    == Some(
                        &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                            "breeding_buy".to_string(),
                        ),
                    ) =>
            {
                self.apply_harvest_breeding_buy_offer(pending, payload, *choice)
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up,
                    sites,
                },
            ) => {
                let player_count = self.public.players.len();
                let round = self.public.round;
                crate::harvest_window_and_adjacency::apply_harvest_window_resolution(
                    &mut self.public.players[pending.player],
                    &payload.offer,
                    &payload.follow_up_choices,
                    *choice,
                    chosen_follow_up.as_ref(),
                    sites,
                    round,
                    player_count,
                )
                .map(|_| ())
            }
            (
                PendingKind::ReturnStables {
                    valid_sites,
                    max,
                    gain_per_stable,
                    ..
                },
                PendingResolution::ReturnStables { site_indices },
            ) => {
                if site_indices.is_empty() {
                    return Ok(());
                }
                if site_indices.len() > *max as usize {
                    return Err("cannot return more stables than the card limit".into());
                }
                let mut cells = Vec::with_capacity(site_indices.len());
                for &idx in site_indices {
                    let Some(&cell) = valid_sites.get(idx) else {
                        return Err("invalid site index for return stables".into());
                    };
                    cells.push(cell);
                }
                let player = &mut self.public.players[pending.player];
                player.return_stables_to_supply(&cells, *gain_per_stable)?;
                Ok(())
            }
            _ => Err("resolution kind does not match pending decision kind".into()),
        }
    }

    fn apply_harvest_bonus_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        let round = self.public.round;
        let player = &mut self.public.players[pending.player];
        if payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::FieldPhaseAfterFields
            || !payload.offer.optional
            || !payload.follow_up_choices.is_empty()
            || !payload.offer.discard_down_to.is_empty()
            || !matches!(
                &pending.continuation,
                crate::pending::Continuation::HarvestWindow(window)
                    if window.round == round
                        && window.paused_stage == HarvestSubStage::FieldPhaseAfterFields
            )
            || !player.played_cards.contains(&payload.offer.card_id)
        {
            return Err("bonus-point exchange requires its active field offer".into());
        }
        let rule =
            crate::harvest::field_bonus_exchange_rule(&self.card_set, &payload.offer.card_id)
                .ok_or("bonus-point exchange requires a valid played card")?;
        if choice == HarvestDecisionChoice::Accept {
            let other_gain = rule.other_players_gain;
            crate::bonus_scoring_ops::apply_harvest_bonus_exchange(player, rule, 1)?;
            if let Some((good, amount)) = other_gain {
                let owner = pending.player;
                for (i, other) in self.public.players.iter_mut().enumerate() {
                    if i != owner {
                        let next = other
                            .supply
                            .get(good)
                            .checked_add(amount)
                            .ok_or("resource overflow")?;
                        other.supply.set(good, next);
                    }
                }
            }
        }
        Ok(())
    }

    fn apply_harvest_breeding_buy_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        let round = self.public.round;
        let harvest_idx = crate::harvest::harvest_index_for_round(round)
            .ok_or("breeding-phase buy requires a harvest round")?;
        let player = &mut self.public.players[pending.player];
        if payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::BreedingPhase
            || !player
                .played_cards
                .iter()
                .any(|id| id == &payload.offer.card_id)
        {
            return Err("breeding-phase buy requires a valid played card".into());
        }
        let (costs, gain_good, gain_amount) =
            crate::harvest::breeding_optional_buy_rule(&self.card_set, &payload.offer.card_id)
                .ok_or("breeding-phase buy requires a matching card effect")?;
        if choice == HarvestDecisionChoice::Accept {
            player.supply.pay(Good::Food, costs[harvest_idx])?;
            player
                .supply
                .set(gain_good, player.supply.get(gain_good) + gain_amount);
        }
        Ok(())
    }

    /// A149's grant builds real rooms without placing a worker on Farm Expansion.
    /// E052 observes only actual new rooms of its owner, after successful
    /// payment and before continuation, including a last-worker harvest.
    fn settle_a149_room_event(
        &mut self,
        before: &Game,
        pending: &PendingDecision,
        source: RoomEventSource<'_>,
    ) -> Result<Option<crate::room_renovation_events::RoomConstructionEvent>, String> {
        use crate::room_renovation_events::RoomConstructionEvent;
        if matches!(source, RoomEventSource::Replay { recorded: None, .. }) {
            return Ok(None);
        }
        let owner = pending.player;
        let is_a149 = pending.is_a149_room_grant()
            || (matches!(source, RoomEventSource::Preview) && pending.is_a149_room_offer());
        let rule = if is_a149
            && before.public.players[owner]
                .played_cards
                .iter()
                .any(|card| card == "E052")
        {
            before.card_set.definition("E052").and_then(|card| {
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::AfterRoomBuildPlaceOnCard { good, amount }
                        if *amount > 0 =>
                    {
                        Some((*good, *amount))
                    }
                    _ => None,
                })
            })
        } else {
            None
        };
        let event = rule.and_then(|_| {
            RoomConstructionEvent::from_players(
                &before.public.players[owner],
                &self.public.players[owner],
                before.public.round,
            )
        });
        if let RoomEventSource::Replay {
            recorded: Some(recorded),
            ..
        } = source
        {
            if event.as_ref() != Some(recorded) {
                return Err(
                    "recorded room construction does not match the actual A149 grant".into(),
                );
            }
        }
        if let (Some(event), Some((good, amount))) = (&event, rule) {
            let rooms = u32::try_from(event.rooms_built()).map_err(|_| "room count overflow")?;
            crate::card_events::apply_room_build_counter(
                &mut self.public.card_accumulations,
                owner,
                "E052",
                good,
                amount,
                rooms,
            )?;
        }
        Ok(event)
    }

    /// Append the `pending_resolution` event for a resolved decision, in the
    /// `RecordedAction::PendingResolution` shape that [`Self::apply_recorded`]
    /// deserialises. `before` is the paused pre-decision state; `after` is the
    /// state once the resolution (and any continuation) has been applied.
    fn record_pending_resolution(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
        from_resume: bool,
        room_event: Option<&crate::room_renovation_events::RoomConstructionEvent>,
    ) -> Result<(), String> {
        if !self.record_events {
            return Ok(());
        }
        let mut payload = serde_json::to_value(crate::engine::RecordedAction::PendingResolution {
            player: pending.player,
            decision_id: pending.id,
            resolution: resolution.clone(),
            from_resume,
        })
        .map_err(|e| e.to_string())?;
        if let (
            PendingKind::RoundSpace { round, entries },
            PendingResolution::RoundSpace { entry, .. },
        ) = (&pending.kind, resolution)
        {
            let delivery = entries
                .get(*entry)
                .ok_or("invalid reservation event index")?;
            payload
                .get_mut("PendingResolution")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or("invalid pending event payload")?
                .insert(
                    "round_space".into(),
                    serde_json::json!({ "round": round, "delivery": delivery }),
                );
        }
        if let Some(room_event) = room_event {
            payload
                .get_mut("PendingResolution")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or("invalid pending event payload")?
                .insert(
                    "room_construction".into(),
                    serde_json::to_value(room_event).map_err(|e| e.to_string())?,
                );
        }
        self.log.events.push(Event {
            player: Some(pending.player),
            kind: "pending_resolution".into(),
            payload,
            before: pending.state_hash_before.clone(),
            after: self.state_hash(),
        });
        Ok(())
    }
}

/// Lightweight public-state structure validation for `sample_game` and
/// other direct-construction paths. It checks only the public structural
/// invariants that can be verified without the private `card_set`, `cards`,
/// `hidden_round_deck`, or `rng`. This is a subset of `Game::validate`
/// designed to catch tampered `Observation` inputs fast.
///
/// Checks:
/// - `round` in 1..=14, `revealed.len() == round`
/// - `active_player < players`, `start_player < players`
/// - `players.len() == players`, `workers_placed.len() == players`, `work_quota.len() == players`
/// - Major improvements: market + all player tables multiset equals `Improvement::ALL`
/// - `used` spaces subset of `regular_for(players) ∪ revealed ∪ extra_for(players)` (+ Lessons/ExtraLessons if cards enabled)
/// - At most one mutually-exclusive additional space used
/// - `additional_action_space_enabled == additional`
/// - Revealed cards are in stage order (each stage count ≤ `RoundCard::ALL` for that stage)
pub fn validate_search_public(
    public: &PublicState,
    players: usize,
    additional: bool,
    cards_enabled: bool,
) -> Result<(), String> {
    if !(2..=4).contains(&players) || public.players.len() != players {
        return Err("player count mismatch".into());
    }
    if public.round < 1 || public.round > 14 {
        return Err("invalid round".into());
    }
    if public.revealed.len() != public.round as usize {
        return Err("round/revealed count mismatch".into());
    }
    if public.active_player >= players || public.start_player >= players {
        return Err("invalid active/start player".into());
    }
    if public.work_quota.len() != players || public.workers_placed.len() != players {
        return Err("worker array mismatch".into());
    }
    if public.additional_action_space_enabled != additional {
        return Err("additional_action_space_enabled mismatch".into());
    }

    // Major improvements: market + all player tables multiset equals Improvement::ALL
    let cards = public
        .improvement_market
        .iter()
        .copied()
        .chain(
            public
                .players
                .iter()
                .flat_map(|player| player.improvements.iter().copied()),
        )
        .collect::<Vec<_>>();
    if cards.len() != Improvement::ALL.len()
        || cards.iter().copied().collect::<BTreeSet<_>>() != Improvement::ALL.into_iter().collect()
    {
        return Err("major improvement duplicated or missing".into());
    }

    // Used spaces must be from the available set
    let mut available: BTreeSet<_> = Space::regular_for(players).into_iter().collect();
    if cards_enabled {
        available.insert(Space::Lessons);
        if players >= 3 {
            available.insert(Space::ExtraLessons);
        }
    }
    available.extend(public.revealed.iter().copied().map(Space::from));
    if additional {
        available.extend(Space::extra_for(players));
    }
    if !public.used.is_subset(&available) {
        return Err("a non-revealed action space was used".into());
    }
    // Mutually-exclusive additional spaces: at most one
    if public
        .used
        .iter()
        .filter(|s| s.additional_for(players))
        .count()
        > 1
    {
        return Err("multiple mutually-exclusive additional spaces used".into());
    }

    // Revealed cards stage order: each stage count ≤ RoundCard::ALL for that stage
    for stage in 1..=6 {
        let revealed_in_stage = public
            .revealed
            .iter()
            .filter(|c| c.stage() == stage)
            .count();
        let all_in_stage = RoundCard::ALL.iter().filter(|c| c.stage() == stage).count();
        if revealed_in_stage > all_in_stage {
            return Err(format!("too many revealed cards for stage {stage}"));
        }
    }

    // Player farm invariants (shared with full validate)
    for (i, player) in public.players.iter().enumerate() {
        validate_player_state(&public.work_quota, &public.workers_placed, i, player)?;
    }

    if !public.deferred_placements.is_empty()
        && public.deferred_placements.len() != public.players.len()
    {
        return Err("deferred placements array mismatch".into());
    }
    for i in 0..public.players.len() {
        if public.deferred_for(i) > public.workers_placed[i] {
            return Err("deferred placements exceed consumed worker turns".into());
        }
    }

    // Finished game checks
    if public.finished && (public.round != 14 || !public.all_placements_done()) {
        return Err("game ended before all workers were placed".into());
    }
    // Same shared-space, deferred-placement, and extra-placement rule as
    // `Game::validate`.
    let placed: usize = public.workers_placed.iter().map(|&n| usize::from(n)).sum();
    let deferred: usize = public.total_deferred_placements();
    if deferred > placed {
        return Err("deferred placements exceed total workers placed".into());
    }
    let physical_placed = placed - deferred + usize::from(public.extra_placements);
    let occupants: usize = public
        .space_occupants
        .values()
        .map(|&n| usize::from(n))
        .sum();
    let placements_ok = if public.space_occupants.is_empty() {
        public.used.len() == physical_placed
    } else {
        occupants == physical_placed && public.used.len() <= physical_placed
    };
    if !placements_ok {
        return Err("worker placements do not match used spaces".into());
    }
    // Same shared-entry occupancy bounds as `Game::validate`: 1..=2 people
    // per recorded space (original occupant + at most one sharer).
    for (&space, &n) in &public.space_occupants {
        if n == 0 || usize::from(n) > public.players.len() {
            return Err(format!(
                "space_occupants[{space:?}]={n} outside 1..={}",
                public.players.len()
            ));
        }
    }

    Ok(())
}

pub fn round_for_space(s: Space) -> RoundCard {
    match s {
        Space::SheepMarket => RoundCard::SheepMarket,
        Space::PigMarket => RoundCard::PigMarket,
        Space::CattleMarket => RoundCard::CattleMarket,
        _ => panic!("not an animal accumulation round space"),
    }
}

/// Per-player farm/animal/fence invariants shared by `Game::validate` and the
/// validation layers (`crate::validation`). Keeping one implementation
/// prevents the full and incremental validators from drifting apart.
pub fn validate_player_state(
    work_quota: &[u8],
    workers_placed: &[u8],
    index: usize,
    player: &Player,
) -> Result<(), String> {
    if player.id != index || player.farm.len() != FARM_CELLS {
        return Err("farm shape/player mismatch".into());
    }
    if player.family < 2 || player.family > 5 || player.newborns > player.family {
        return Err("family limit".into());
    }
    if player.stables_budget_used() > 4 || player.fence_budget_used() > 15 {
        return Err("stable/fence limit".into());
    }
    for (round, entries) in &player.round_space_deliveries {
        if !(1..=14).contains(round) || entries.is_empty() {
            return Err("invalid round-space schedule".into());
        }
        for entry in entries {
            if entry.card_id.is_empty()
                || matches!(
                    entry.payload,
                    RoundSpacePayload::Good { amount: 0, .. }
                        | RoundSpacePayload::Animal { amount: 0, .. }
                )
            {
                return Err("invalid round-space delivery".into());
            }
            if let Some(action) = &entry.action {
                Player::check_round_space_action(entry.payload, action)?;
            }
        }
    }
    // B068 (Beanfield): a vegetable-only field may be empty or grow vegetables.
    for &cell in &player.vegetable_only_fields {
        match player.farm.get(cell).map(|cell| &cell.tile) {
            Some(Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }) => return Err("grain on a vegetable-only field".into()),
            Some(Tile::Field { .. }) => {}
            _ => return Err("vegetable-only marker outside a field".into()),
        }
    }
    crate::card_field::validate_card_fields(player)?;
    if work_quota[index] > player.family || workers_placed[index] > work_quota[index] {
        return Err("invalid worker count".into());
    }
    let mut covered = BTreeSet::new();
    let mut known_ids = BTreeSet::new();
    let mut required_fences = BTreeSet::new();
    for pasture in &player.pastures {
        if (pasture.quantity == 0) != pasture.animal.is_none() {
            return Err("pasture species and quantity inconsistent".into());
        }
        if pasture.cells.is_empty() || pasture.cells.iter().any(|&i| i >= FARM_CELLS) {
            return Err("pasture cells outside farm".into());
        }
        if !known_ids.insert(pasture.id) {
            return Err("duplicate pasture ID".into());
        }
        let region: BTreeSet<_> = pasture.cells.iter().copied().collect();
        let mut reached = BTreeSet::new();
        let mut pending = vec![pasture.cells[0]];
        while let Some(i) = pending.pop() {
            if !reached.insert(i) {
                continue;
            }
            pending.extend(neighbors(i).into_iter().filter(|j| region.contains(j)));
        }
        if reached.len() != region.len() {
            return Err("pasture is not orthogonally connected".into());
        }
        required_fences.extend(pasture_border(&pasture.cells));
        if pasture.quantity > player.pasture_capacity(pasture) {
            return Err("over capacity".into());
        }
        if pasture.quantity > 0 && pasture.animal.is_none() {
            return Err("missing pasture species".into());
        }
        for &cell in &pasture.cells {
            if cell >= FARM_CELLS
                || !covered.insert(cell)
                || player.farm[cell].tile != (Tile::Pasture { id: pasture.id })
            {
                return Err("pasture cell invalid".into());
            }
        }
    }
    // All rooms and all fields must form one orthogonally connected
    // group; a disconnected serialized farm is not a legal state.
    for category in [0u8, 1u8] {
        let tiles = player
            .farm
            .iter()
            .enumerate()
            .filter_map(|(cell_index, cell)| match (category, cell.tile) {
                (0, Tile::Room) | (1, Tile::Field { .. }) => Some(cell_index),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        if !tiles.is_empty() {
            let mut explored = BTreeSet::new();
            let mut stack = vec![*tiles.iter().next().expect("nonempty tiles")];
            while let Some(index) = stack.pop() {
                if explored.insert(index) {
                    stack.extend(
                        neighbors(index)
                            .into_iter()
                            .filter(|neighbor| tiles.contains(neighbor)),
                    );
                }
            }
            if explored != tiles {
                return Err("rooms or fields are not connected".into());
            }
        }
    }
    if player.fences != required_fences {
        return Err("pasture boundaries and placed fences disagree".into());
    }
    // E033 ビーバーの巣: one pasture with a stable must stay empty of animals.
    if player.must_have_empty_stable_pasture {
        let with_stable = player
            .pastures
            .iter()
            .filter(|pasture| {
                pasture
                    .cells
                    .iter()
                    .any(|&i| i < FARM_CELLS && player.farm[i].stable)
            })
            .count();
        let occupied_with_stable = player
            .pastures
            .iter()
            .filter(|pasture| {
                pasture.quantity > 0
                    && pasture
                        .cells
                        .iter()
                        .any(|&i| i < FARM_CELLS && player.farm[i].stable)
            })
            .count();
        if with_stable > 0 && occupied_with_stable >= with_stable {
            return Err("beaver colony: a stable pasture must stay empty".into());
        }
    }
    // E036 ハーブ園: at least one pasture must stay empty of animals.
    if player.must_have_empty_pasture > 0 {
        let empty = player
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count() as u32;
        if !player.pastures.is_empty() && empty < player.must_have_empty_pasture {
            return Err("herbal garden: a pasture must stay empty".into());
        }
    }
    for (cell_index, cell) in player.farm.iter().enumerate() {
        if let Tile::Field { crop, remaining } = cell.tile {
            match crop {
                None if remaining != 0 => {
                    return Err("empty field carries crops".into());
                }
                Some(Crop::Grain) if remaining == 0 || remaining > 3 => {
                    return Err("invalid grain stack".into());
                }
                Some(Crop::Vegetable) if remaining == 0 || remaining > 2 => {
                    return Err("invalid vegetable stack".into());
                }
                _ => (),
            }
        }
        if matches!(cell.tile, Tile::Pasture { .. }) && !covered.contains(&cell_index) {
            return Err("pasture tile orphan".into());
        }
        if cell.stable && !matches!(cell.tile, Tile::Empty | Tile::Pasture { .. }) {
            return Err("stable placed on room/field".into());
        }
        if cell.stable_animal.is_some() && (!cell.stable || !matches!(cell.tile, Tile::Empty)) {
            return Err("invalid unfenced stable animal".into());
        }
        if cell.stable_extra > 0
            && (cell.stable_animal.is_none()
                || cell.stable_extra > player.unfenced_stable_capacity())
        {
            return Err("unfenced stable over capacity".into());
        }
    }
    Ok(())
}

/// orthogonal neighbors in 5 columns x 3 rows, 0-indexed.
pub fn neighbors(cell: usize) -> Vec<usize> {
    let x = cell % 5;
    let y = cell / 5;
    let mut out = Vec::new();
    if x > 0 {
        out.push(cell - 1);
    }
    if x < 4 {
        out.push(cell + 1);
    }
    if y > 0 {
        out.push(cell - 5);
    }
    if y < 2 {
        out.push(cell + 5);
    }
    out
}

/// Set of existing fence segments around a group of farm cells.
pub fn pasture_border(cells: &[usize]) -> BTreeSet<(u8, u8)> {
    let mut result = BTreeSet::new();
    for &cell in cells {
        if cell >= FARM_CELLS {
            continue;
        }
        let x = (cell % 5) as u8;
        let y = (cell / 5) as u8;
        let a = y * 6 + x;
        let b = a + 1;
        let c = a + 6;
        let d = c + 1;
        for (u, v) in [(a, b), (a, c), (b, d), (c, d)] {
            if !result.insert((u, v)) {
                result.remove(&(u, v));
            }
        }
    }
    result
}

/// The four fence edges (top, bottom, left, right) of one farm cell, in the
/// same vertex encoding used by [`pasture_border`].
pub fn cell_edges(cell: usize) -> [(u8, u8); 4] {
    let x = (cell % 5) as u8;
    let y = (cell / 5) as u8;
    let a = y * 6 + x;
    let b = a + 1;
    let c = a + 6;
    let d = c + 1;
    [(a, b), (a, c), (b, d), (c, d)]
}

/// Every fence edge on the outer perimeter of the 3x5 farm board (the edges
/// that touch the board border). B030/E016/C016 cost rules are defined against
/// this set.
pub fn perimeter_edges() -> BTreeSet<(u8, u8)> {
    let mut out = BTreeSet::new();
    for x in 0..5u8 {
        // top edge of cell (x, 0)
        out.insert((x, x + 1));
        // bottom edge of cell (x, 2)
        out.insert((18 + x, 19 + x));
    }
    for y in 0..3u8 {
        // left edge of cell (0, y)
        out.insert((6 * y, 6 * y + 6));
        // right edge of cell (4, y)
        out.insert((6 * y + 5, 6 * y + 11));
    }
    out
}

/// Whether a fence edge lies on the outer perimeter of the farm board.
pub fn is_perimeter_edge(edge: (u8, u8)) -> bool {
    perimeter_edges().contains(&edge)
}

/// Action board layout: orthogonal adjacency for C117 補助作業員 (Legworker).
/// The board is arranged in rows. Base spaces (2p):
/// Row 0: Forest, ClayPit, ReedBank
/// Row 1: Fishing, DayLaborer, GrainSeeds
/// Row 2: Farmland, FarmExpansion, MeetingPlace
/// 3p adds: Grove (row 0, col 3), Hollow (row 1, col 3), ResourceMarket (row 2, col 3)
/// 4p adds: Copse (row 0, col 4), Grove (row 0, col 3), Hollow (row 1, col 3), ResourceMarket (row 2, col 3), TravelingPlayers (row 3, col 0-1 span)
/// Additional spaces (when enabled): Copse, ResourceMarket, AnimalMarket, ModestFamilyGrowth
///
/// Returns orthogonal neighbors (up/down/left/right) for the given space at the given player count.
pub fn action_board_orthogonal_neighbors(
    space: Space,
    players: usize,
    additional_enabled: bool,
) -> Vec<Space> {
    use Space::*;
    let mut spaces = Space::regular_for(players);
    if additional_enabled {
        spaces.extend(Space::extra_for(players));
    }
    // Add Lessons/ExtraLessons which are always available with cards
    spaces.push(Lessons);
    if players >= 3 {
        spaces.push(ExtraLessons);
    }

    // Build a grid mapping. We'll use a fixed layout based on the standard Agricola board.
    // Layout coordinates (row, col):
    let layout: Vec<(Space, (usize, usize))> = vec![
        (Forest, (0, 0)),
        (ClayPit, (0, 1)),
        (ReedBank, (0, 2)),
        (Fishing, (1, 0)),
        (DayLaborer, (1, 1)),
        (GrainSeeds, (1, 2)),
        (Farmland, (2, 0)),
        (FarmExpansion, (2, 1)),
        (MeetingPlace, (2, 2)),
        (Grove, (0, 3)),
        (Hollow, (1, 3)),
        (ResourceMarket, (2, 3)),
        (Copse, (0, 4)),
        (TravelingPlayers, (3, 0)), // spans 2 cols but we'll treat as (3,0)
        (AnimalMarket, (3, 1)),
        (ModestFamilyGrowth, (3, 2)),
        (Lessons, (4, 0)),
        (ExtraLessons, (4, 1)),
    ];

    // Build coord -> space map
    let mut coord_to_space: std::collections::BTreeMap<(usize, usize), Space> =
        std::collections::BTreeMap::new();
    for (s, coord) in &layout {
        if spaces.contains(s) {
            coord_to_space.insert(*coord, *s);
        }
    }

    // Find the coordinate of the given space
    let Some(&(r, c)) = layout
        .iter()
        .find_map(|(s, coord)| if *s == space { Some(coord) } else { None })
    else {
        return Vec::new();
    };

    // Check orthogonal neighbors
    let mut neighbors = Vec::new();
    for (dr, dc) in [(-1isize, 0), (1, 0), (0, -1isize), (0, 1)] {
        let nr = r as isize + dr;
        let nc = c as isize + dc;
        if nr >= 0 && nc >= 0 {
            if let Some(&neighbor_space) = coord_to_space.get(&(nr as usize, nc as usize)) {
                neighbors.push(neighbor_space);
            }
        }
    }
    neighbors
}

fn fence_reserves_match(saved: &[Player], replayed: &[Player]) -> bool {
    saved.len() == replayed.len()
        && saved
            .iter()
            .zip(replayed)
            .all(|(left, right)| left.fences_paid == right.fences_paid)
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

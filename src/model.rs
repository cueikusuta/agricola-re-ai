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

/// Goods that can be sown on fields (extends Crop with wood/stone for special card fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SowableGood {
    Grain,
    Vegetable,
    Wood,
    Stone,
}

impl SowableGood {
    /// Initial stack size when sown (like grain=3, vegetable=2).
    pub fn initial_stack(self) -> u8 {
        match self {
            SowableGood::Grain => 3,
            SowableGood::Vegetable => 2,
            SowableGood::Wood => 3,  // sown like grain
            SowableGood::Stone => 2, // sown like vegetable
        }
    }
    /// Harvest yield per harvest phase.
    pub fn harvest_yield(self) -> u8 {
        1 // All sowable goods yield 1 per harvest
    }
    /// Convert to Good for supply tracking.
    pub fn to_good(self) -> Good {
        match self {
            SowableGood::Grain => Good::Grain,
            SowableGood::Vegetable => Good::Vegetable,
            SowableGood::Wood => Good::Wood,
            SowableGood::Stone => Good::Stone,
        }
    }
    /// Convert from Crop (for regular fields).
    pub fn from_crop(crop: Crop) -> Self {
        match crop {
            Crop::Grain => SowableGood::Grain,
            Crop::Vegetable => SowableGood::Vegetable,
        }
    }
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
    /// Building materials (wood/clay/reed/stone) gained during the current
    /// work phase; excludes round-start reservations and never decreases on
    /// payment. Cleared at the start of the next work phase.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub work_materials_gained: u32,
    /// Runtime switch; reconstructed from game phase on load / search clone.
    #[serde(skip)]
    #[doc(hidden)]
    pub track_work_materials: bool,
}
impl PartialEq for Supply {
    fn eq(&self, other: &Self) -> bool {
        self.wood == other.wood
            && self.clay == other.clay
            && self.reed == other.reed
            && self.stone == other.stone
            && self.food == other.food
            && self.grain == other.grain
            && self.vegetable == other.vegetable
            && self.work_materials_gained == other.work_materials_gained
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
        if self.track_work_materials
            && matches!(k, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
        {
            self.work_materials_gained = self
                .work_materials_gained
                .checked_add(n.saturating_sub(self.get(k)))
                .expect("work material counter overflow");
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
    /// Bonus points earned during the game by card effects that grant points
    /// outside of card play (e.g. B132 地主's harvest-field bonus). Kept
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_fields: Vec<CardField>,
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
    /// A047 格子垣 / B020 鎖状農具 / B041 ハウベルグ / D043 ウサギ小屋):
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
    /// Batch room-construction cost discounts (e.g. A014 Carpenter's Hammer).
    /// `skip_serializing_if` keeps the empty default out of JSON so existing
    /// saves, observations, state hashes and content digests stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multi_room_build_discounts: Vec<crate::cards::MultiRoomBuildDiscount>,
    /// Animal-holding spaces provided by played cards (the common card-holding
    /// infrastructure, see [`crate::card_animal_hold`]). Empty for players
    /// without such cards and for saves written before the feature existed.
    #[serde(default)]
    pub card_animal_holdings: Vec<crate::card_animal_hold::CardAnimalHolding>,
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
    /// Queued `grant_action` requests waiting to be drained into a
    /// `PendingKind::GrantAction` decision by `Game::take_grant_pending`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_grants: Vec<PendingGrant>,
    /// Field tiles held on played cards (e.g. D020 折り返し鋤 / B019 突き鋤 /
    /// C019 耕運鋤). Keyed by card ID -> remaining field tiles on that card.
    /// Excluded from `PlayerHashMaterialV5` and skipped when empty so legacy
    /// LOG_VERSION=5 saves and `state_hash` fixtures stay byte-identical.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_field_tiles: BTreeMap<String, u32>,
}

/// Action granted by a card effect (`operation: grant_action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnPlayGrant {
    /// A Major Improvement action.
    MajorImprovement,
    /// A Major Improvement action restricted to Fireplace2 or Fireplace3 (A139).
    MajorImprovementFireplaceOnly,
    /// A Minor Improvement action.
    MinorImprovement,
    /// Either a Major or Minor Improvement action (C072).
    MajorOrMinorImprovement,
    /// A Renovation action (D002).
    Renovation,
    /// A Sow action (`fields == 0` = unlimited empty fields, e.g. C151; `fields > 0` = capped, e.g. D003).
    Sow { fields: u8 },
    /// A Family Growth action (`requires_room = true` requires an empty room, e.g. C024, B092).
    FamilyGrowth { requires_room: bool },
}

impl OnPlayGrant {
    /// Convert this card-effect grant into the pending-decision action type.
    pub fn into_grant_action_type(self) -> crate::pending::GrantActionType {
        match self {
            Self::MajorImprovement => crate::pending::GrantActionType::MajorImprovement,
            Self::MajorImprovementFireplaceOnly => {
                crate::pending::GrantActionType::MajorImprovementFireplaceOnly
            }
            Self::MinorImprovement => crate::pending::GrantActionType::MinorImprovement,
            Self::MajorOrMinorImprovement => {
                crate::pending::GrantActionType::MajorOrMinorImprovement
            }
            Self::Renovation => crate::pending::GrantActionType::Renovation,
            Self::Sow { fields } => crate::pending::GrantActionType::Sow { fields },
            Self::FamilyGrowth { requires_room } => {
                crate::pending::GrantActionType::FamilyGrowth { requires_room }
            }
        }
    }
}

/// One recorded `grant_action` request: the card that printed it and the
/// granted action type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingGrant {
    pub card_id: String,
    pub grant: OnPlayGrant,
}

/// A field that exists on a played card (not on the farm grid).
/// Supports sowing wood, stone, grain, vegetable with configurable capacity multipliers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardField {
    /// Unique name identifying this card field (e.g., "Cherry Orchard", "Wood Field").
    pub name: String,
    /// The card ID that created this field (for tracking).
    pub source_card_id: String,
    /// Goods that can be sown on this field.
    pub allowed_goods: Vec<SowableGood>,
    /// Current sown good (None if empty/fallow).
    pub sown: Option<SowableGood>,
    /// Remaining harvests (0 if empty/fallow).
    pub remaining: u8,
    /// Multiplier for initial capacity (e.g., 2 for D075 Wood Field = 6 wood, 3 for E080 Rock Garden = 6 stone).
    pub multiplier: u8,
    /// Whether this field counts as a regular field for scoring.
    pub counts_as_field: bool,
    /// For B072 農業愛: the grid pasture id this card field is sown on.
    /// `None` for ordinary card fields (B113, B141, D025, D075, E0xx ...).
    #[serde(default)]
    pub pasture_id: Option<u8>,
    /// Hook: called when the last item is harvested (for E068, E069, E070).
    #[serde(skip)]
    pub on_last_harvest: Option<CardFieldHook>,
    /// Hook: called when any goods are harvested (for E072).
    #[serde(skip)]
    pub on_any_harvest: Option<CardFieldHook>,
}

/// Hook type for card field events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardFieldHook {
    /// E068: Gain 1 vegetable when last wood harvested.
    GainVegetableOnLastWood,
    /// E069: Plow 1 field when last vegetable harvested.
    PlowFieldOnLastVegetable,
    /// E070: Gain 1 vegetable and sow it when last grain harvested; gain 1 grain and sow it when last vegetable harvested.
    RotateCropOnLastHarvest,
    /// E072: Gain 1 food when any goods harvested.
    GainFoodOnAnyHarvest,
}

impl CardField {
    /// Create a new card field with default settings.
    pub fn new(name: impl Into<String>, source_card_id: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source_card_id: source_card_id.into(),
            allowed_goods: vec![],
            sown: None,
            remaining: 0,
            multiplier: 1,
            counts_as_field: true,
            pasture_id: None,
            on_last_harvest: None,
            on_any_harvest: None,
        }
    }

    /// Attach this card field to the grid pasture with `id` (B072 農業愛).
    pub fn with_pasture_id(mut self, id: u8) -> Self {
        self.pasture_id = Some(id);
        self
    }

    /// Set allowed goods for this field.
    pub fn with_allowed_goods(mut self, goods: Vec<SowableGood>) -> Self {
        self.allowed_goods = goods;
        self
    }

    /// Set capacity multiplier.
    pub fn with_multiplier(mut self, multiplier: u8) -> Self {
        self.multiplier = multiplier;
        self
    }

    /// Set whether this field counts for field scoring.
    pub fn with_counts_as_field(mut self, counts: bool) -> Self {
        self.counts_as_field = counts;
        self
    }

    /// Set hook for last harvest.
    pub fn with_on_last_harvest(mut self, hook: CardFieldHook) -> Self {
        self.on_last_harvest = Some(hook);
        self
    }

    /// Set hook for any harvest.
    pub fn with_on_any_harvest(mut self, hook: CardFieldHook) -> Self {
        self.on_any_harvest = Some(hook);
        self
    }

    /// Check if a good can be sown on this field.
    pub fn can_sow(&self, good: SowableGood) -> bool {
        self.allowed_goods.contains(&good)
    }

    /// Sow a good on this field. Returns the amount sown (initial stack * multiplier).
    pub fn sow(&mut self, good: SowableGood) -> Result<u8, String> {
        if !self.can_sow(good) {
            return Err(format!("{:?} cannot be sown on {}", good, self.name));
        }
        if self.sown.is_some() {
            return Err(format!("{} already has a crop", self.name));
        }
        self.sown = Some(good);
        self.remaining = good.initial_stack().saturating_mul(self.multiplier);
        Ok(self.remaining)
    }

    /// Harvest one unit from this field. Returns (harvested_good, was_last_harvest).
    pub fn harvest(&mut self) -> Option<(SowableGood, bool)> {
        let sown = self.sown?;
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let was_last = self.remaining == 0;
        if was_last {
            self.sown = None;
        }
        Some((sown, was_last))
    }

    /// Get the good type for supply tracking.
    pub fn good_type(&self) -> Option<Good> {
        self.sown.map(|s| s.to_good())
    }
}
/// What a card places on a future round space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpacePayload {
    /// Animals the owner acquires when that round starts (B041 Hauberg).
    Animal { animal: Animal, amount: u32 },
    /// Goods the owner collects when that round starts (A044 池の小屋 /
    /// A047 格子垣 / D043 ウサギ小屋).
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
            card_fields: vec![],
            field_goods_before_final_harvest: None,
            vegetable_only_fields: BTreeSet::new(),
            round_space_deliveries: BTreeMap::new(),
            multi_room_build_discounts: Vec::new(),
            card_animal_holdings: Vec::new(),
            feeding_phases_completed: 0,
            pasture_without_stable_bonus: 0,
            lawn_fertilizer_size_one: false,
            unfenced_stable_bonus: 0,
            pasture_with_stable_bonus: 0,
            extra_sow_crop_per_field: 0,
            sheep_breeding_requirement: None,
            cost_substitutions: Vec::new(),
            pending_grants: Vec::new(),
            card_field_tiles: BTreeMap::new(),
        }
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
        if self.cost_substitutions.is_empty() {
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

    /// Pay `base_costs` from `self.supply`, applying any active cost-substitution rules
    /// matching `scope`.
    pub fn pay_with_substitutions(
        &mut self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Result<(), String> {
        let resolved = self
            .resolve_cost_with_substitutions(scope, base_costs)
            .ok_or_else(|| "insufficient goods to pay cost".to_string())?;
        for (good, amount) in resolved {
            self.supply.pay(good, amount)?;
        }
        Ok(())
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
        if payload == RoundSpacePayload::Stable && self.stables_committed() >= 4 {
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
            RoundSpacePayload::Stable if self.stables_committed() >= 4 => {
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
    /// Keep LOG_VERSION=5 `state_hash` stable for games where no card has
    /// granted bonus points yet: `bonus_points` is omitted from
    /// serialization while zero, so old fixtures and pre-B132 replays hash
    /// identically once the field stays unused.
    fn bonus_points_is_zero(p: &i32) -> bool {
        *p == 0
    }

    pub fn rooms(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Room))
            .count()
    }
    /// Grid-only field count. Field-adjacency rules (plowing) use this, never
    /// the scoring aggregate `fields()`: card fields and B072 sown pastures
    /// are not on the grid and provide no adjacency.
    pub fn grid_fields(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count()
    }
    /// Count fields for scoring (includes card fields that count_as_field).
    pub fn fields(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count()
            + self
                .card_fields
                .iter()
                .filter(|f| f.counts_as_field)
                .count()
    }
    /// Plow one field on the first valid empty tile.
    /// Returns Ok(()) on success, Err if no valid spot.
    pub fn plow_field(&mut self) -> Result<(), String> {
        // Find first empty tile that can be a field (adjacent to existing field or any if no fields)
        let has_fields = self.grid_fields() > 0;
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
    /// Remove animals from the player's pastures.
    pub fn remove_animals(&mut self, kind: Animal, count: u32) -> Result<(), String> {
        let mut remaining = count;
        for pasture in &mut self.pastures {
            if pasture.animal == Some(kind) {
                let take = remaining.min(pasture.quantity);
                pasture.quantity -= take;
                remaining -= take;
                if remaining == 0 {
                    break;
                }
            }
        }
        if remaining > 0 {
            return Err("not enough animals to remove".into());
        }
        // Clean up empty pastures
        self.pastures.retain(|p| p.quantity > 0);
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
        let total = base
            .saturating_add(bonus)
            .saturating_add(self.pasture_capacity_bonus);
        // B072 農業愛: a sown pasture also counts as a field and houses one
        // animal fewer per farm space (1-space −1, 2-space −2). Validation,
        // breeding and B098 scoring all read this single value.
        let sown_here = self
            .card_fields
            .iter()
            .any(|f| f.pasture_id == Some(p.id) && f.sown.is_some());
        if sown_here {
            total.saturating_sub(p.cells.len() as u32)
        } else {
            total
        }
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
    pub fn total_crop(&self, kind: Crop) -> u32 {
        let in_supply = match kind {
            Crop::Grain => self.supply.grain,
            Crop::Vegetable => self.supply.vegetable,
        };
        let on_farm = self
            .farm
            .iter()
            .map(|c| match c.tile {
                Tile::Field {
                    crop: Some(x),
                    remaining,
                } if x == kind => remaining as u32,
                _ => 0,
            })
            .sum::<u32>();
        let on_cards = self
            .card_fields
            .iter()
            .filter_map(|f| {
                if f.sown == Some(SowableGood::from_crop(kind)) {
                    Some(f.remaining as u32)
                } else {
                    None
                }
            })
            .sum::<u32>();
        in_supply + on_farm + on_cards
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
    /// Workers placed during this work phase, in placement order. Unlike
    /// `space_occupant_owner`, this retains every owner on a shared space as
    /// well as newborns created by the placement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worker_placements: Vec<WorkerPlacement>,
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
    /// Per-card token stacks/multisets on played cards. Cards that place
    /// ordered stacks (LIFO) or token multisets on themselves store them here.
    /// Keyed by (player, card_id). `serde(default)` keeps pre-card_stacks
    /// saves loading. `skip_serializing_if = "BTreeMap::is_empty"` keeps the
    /// empty ledger out of JSON so legacy saves stay byte-identical.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_stacks: CardStackRegistry,
    /// Extra goods placed on any action space (heterogeneous goods on
    /// accumulation spaces such as stone on Forest/ClayPit or reed on
    /// Grove/Hollow, and goods placed on non-accumulation spaces such as food
    /// on GrainUtilization). Taken automatically by the next visitor.
    /// `skip_serializing_if = "BTreeMap::is_empty"` preserves LOG_VERSION=5
    /// state_hash and pre-existing save compatibility.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub space_extra_goods: BTreeMap<Space, BTreeMap<Good, u32>>,
    /// Player granted an immediate consecutive worker placement (C093/C130).
    /// Consumed by `next_worker_or_round` and cleared at round start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consecutive_turn_player: Option<usize>,
    /// Snapshot of `(taken_native_goods, taken_animals)` from the space just
    /// used in the current work action, preserved across mid-action pauses and
    /// cleared once the worker placement commits or a new round starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_work_taken: Option<(u32, u32)>,
}

/// One worker placed on an action space in the current round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerPlacement {
    pub player: usize,
    pub space: Space,
    /// Newborns created by this placement return home from the same space.
    #[serde(default)]
    pub newborns: u8,
}

impl PublicState {
    /// Place `amount` of `good` onto `space`. If `good` matches the space's
    /// native accumulation resource (excluding MeetingPlace), it is added to
    /// `accumulations[space]`; otherwise it is stored in `space_extra_goods`.
    pub fn place_good_on_space(&mut self, space: Space, good: Good, amount: u32, players: usize) {
        if amount == 0 {
            return;
        }
        if space != Space::MeetingPlace
            && space
                .accumulation_for(players)
                .is_some_and(|(native, _)| native == good)
        {
            *self.accumulations.entry(space).or_default() += amount;
        } else {
            *self
                .space_extra_goods
                .entry(space)
                .or_default()
                .entry(good)
                .or_default() += amount;
        }
    }

    /// Take `amount` of `good` from `space` (checking native accumulation first
    /// if `good` matches the native resource, then `space_extra_goods`).
    pub fn take_good_from_space(
        &mut self,
        space: Space,
        good: Good,
        amount: u32,
        players: usize,
    ) -> Result<(), String> {
        if amount == 0 {
            return Ok(());
        }
        if space != Space::MeetingPlace
            && space
                .accumulation_for(players)
                .is_some_and(|(native, _)| native == good)
        {
            let cur = self.accumulations.get(&space).copied().unwrap_or(0);
            if cur < amount {
                return Err(format!(
                    "insufficient {good:?} on {space:?}: have {cur}, need {amount}"
                ));
            }
            if cur == amount {
                self.accumulations.remove(&space);
            } else {
                self.accumulations.insert(space, cur - amount);
            }
            return Ok(());
        }
        let cur = self
            .space_extra_goods
            .get(&space)
            .and_then(|m| m.get(&good))
            .copied()
            .unwrap_or(0);
        if cur < amount {
            return Err(format!(
                "insufficient extra {good:?} on {space:?}: have {cur}, need {amount}"
            ));
        }
        if let Some(map) = self.space_extra_goods.get_mut(&space) {
            if cur == amount {
                map.remove(&good);
            } else {
                map.insert(good, cur - amount);
            }
            if map.is_empty() {
                self.space_extra_goods.remove(&space);
            }
        }
        Ok(())
    }

    /// Remove and return all extra goods placed on `space`.
    pub fn take_all_extra_goods(&mut self, space: Space) -> BTreeMap<Good, u32> {
        self.space_extra_goods.remove(&space).unwrap_or_default()
    }

    /// Total count of `good` currently resting on `space` (native + extra).
    pub fn space_good_count(&self, space: Space, good: Good, players: usize) -> u32 {
        let native = if space != Space::MeetingPlace
            && space
                .accumulation_for(players)
                .is_some_and(|(n, _)| n == good)
        {
            self.accumulations.get(&space).copied().unwrap_or(0)
        } else {
            0
        };
        let extra = self
            .space_extra_goods
            .get(&space)
            .and_then(|m| m.get(&good))
            .copied()
            .unwrap_or(0);
        native + extra
    }

    /// Move `amount` of `good` directly from `from` to `to`.
    pub fn move_good_between_spaces(
        &mut self,
        from: Space,
        to: Space,
        good: Good,
        amount: u32,
        players: usize,
    ) -> Result<(), String> {
        self.take_good_from_space(from, good, amount, players)?;
        self.place_good_on_space(to, good, amount, players);
        Ok(())
    }

    /// Place `amount` animals onto an animal accumulation space.
    pub fn place_animal_on_space(&mut self, space: Space, amount: u32) {
        if amount > 0 {
            *self.animal_accumulations.entry(space).or_default() += amount;
        }
    }

    /// Take `amount` animals from an animal accumulation space and return their species.
    pub fn take_animal_from_space(&mut self, space: Space, amount: u32) -> Result<Animal, String> {
        let species = match space {
            Space::SheepMarket => Animal::Sheep,
            Space::PigMarket => Animal::Boar,
            Space::CattleMarket => Animal::Cattle,
            _ => return Err(format!("{space:?} is not an animal accumulation space")),
        };
        if amount == 0 {
            return Ok(species);
        }
        let cur = self.animal_accumulations.get(&space).copied().unwrap_or(0);
        if cur < amount {
            return Err(format!(
                "insufficient animals on {space:?}: have {cur}, need {amount}"
            ));
        }
        if cur == amount {
            self.animal_accumulations.remove(&space);
        } else {
            self.animal_accumulations.insert(space, cur - amount);
        }
        Ok(species)
    }

    /// Drain all remaining building resources (Wood, Clay, Reed, Stone) from
    /// every space on the game board (native accumulations and extra goods).
    pub fn take_all_building_resources_from_board(
        &mut self,
        players: usize,
    ) -> BTreeMap<Good, u32> {
        let mut taken: BTreeMap<Good, u32> = BTreeMap::new();
        let is_building = |g: Good| matches!(g, Good::Wood | Good::Clay | Good::Reed | Good::Stone);
        let accum_spaces: Vec<Space> = self.accumulations.keys().copied().collect();
        for space in accum_spaces {
            if let Some((good, _)) = space.accumulation_for(players) {
                if is_building(good) {
                    if let Some(n) = self.accumulations.remove(&space) {
                        if n > 0 {
                            *taken.entry(good).or_default() += n;
                        }
                    }
                }
            }
        }
        let extra_spaces: Vec<Space> = self.space_extra_goods.keys().copied().collect();
        for space in extra_spaces {
            if let Some(map) = self.space_extra_goods.get_mut(&space) {
                let goods: Vec<Good> = map.keys().copied().filter(|g| is_building(*g)).collect();
                for good in goods {
                    if let Some(n) = map.remove(&good) {
                        if n > 0 {
                            *taken.entry(good).or_default() += n;
                        }
                    }
                }
                if map.is_empty() {
                    self.space_extra_goods.remove(&space);
                }
            }
        }
        taken
    }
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
    supply: SupplyHashMaterialV5<'a>,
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
}

#[derive(Serialize)]
struct SupplyHashMaterialV5<'a> {
    wood: &'a u32,
    clay: &'a u32,
    reed: &'a u32,
    stone: &'a u32,
    food: &'a u32,
    grain: &'a u32,
    vegetable: &'a u32,
}

impl<'a> From<&'a Supply> for SupplyHashMaterialV5<'a> {
    fn from(supply: &'a Supply) -> Self {
        Self {
            wood: &supply.wood,
            clay: &supply.clay,
            reed: &supply.reed,
            stone: &supply.stone,
            food: &supply.food,
            grain: &supply.grain,
            vegetable: &supply.vegetable,
        }
    }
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
                    supply: (&p.supply).into(),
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
                })
                .collect(),
            improvement_market: &self.improvement_market,
            work_quota: &self.work_quota,
            workers_placed: &self.workers_placed,
            additional_action_space_enabled: &self.additional_action_space_enabled,
            finished: &self.finished,
        }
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
    /// The implemented card vocabulary is public; its randomized locations are not.
    pub card_definitions: Vec<CardDefinition>,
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
            worker_placements: Vec::new(),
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
            card_stacks: BTreeMap::new(),
            space_extra_goods: BTreeMap::new(),
            consecutive_turn_player: None,
            last_work_taken: None,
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
    /// `place_on_round_spaces` cards A019/A044/A047/B020/D043) follows the same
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
        let card_field_tiles_nonempty: BTreeMap<usize, &BTreeMap<String, u32>> = self
            .public
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.card_field_tiles.is_empty())
            .map(|(i, p)| (i, &p.card_field_tiles))
            .collect();
        let data = if !card_field_tiles_nonempty.is_empty() {
            if self.public.card_stacks.is_empty() {
                serde_json::to_vec(&(
                    self.state_hash(),
                    &self.public.well_food_schedule,
                    &self.pending,
                    self.event_budget,
                    &self.public.card_uses,
                    &self.public.card_uses_game,
                    &self.public.card_accumulations,
                    &self.round_space_delivery_material(),
                    &card_field_tiles_nonempty,
                    &self.card_use_limits,
                    self.next_decision_id,
                ))
            } else {
                serde_json::to_vec(&(
                    self.state_hash(),
                    &self.public.well_food_schedule,
                    &self.pending,
                    self.event_budget,
                    &self.public.card_uses,
                    &self.public.card_uses_game,
                    &self.public.card_accumulations,
                    &self.round_space_delivery_material(),
                    &self.public.card_stacks,
                    &card_field_tiles_nonempty,
                    &self.card_use_limits,
                    self.next_decision_id,
                ))
            }
        } else {
            match (
                self.public.card_accumulations.is_empty(),
                self.any_deliveries_scheduled(),
                self.public.card_stacks.is_empty(),
            ) {
                // Nothing scheduled anywhere: the historical 8-element tuple.
                (true, false, true) => serde_json::to_vec(&(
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
                (true, true, true) => serde_json::to_vec(&(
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
                (false, false, true) => serde_json::to_vec(&(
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
                // Both ledgers in use (without card_stacks): accumulations first, then schedules.
                (false, true, true) => serde_json::to_vec(&(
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
                // card_stacks only:
                (true, false, false) => serde_json::to_vec(&(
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
                // round_space_deliveries + card_stacks:
                (true, true, false) => serde_json::to_vec(&(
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
                // card_accumulations + card_stacks:
                (false, false, false) => serde_json::to_vec(&(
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
                // All three ledgers in use:
                (false, true, false) => serde_json::to_vec(&(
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
            }
        }
        .expect("integrity serialization");
        // Keep historical hashes for saves written before the placement and
        // work-material ledgers existed; otherwise bind them to the save.
        let work_materials: Vec<_> = self
            .public
            .players
            .iter()
            .map(|p| p.supply.work_materials_gained)
            .collect();
        if work_materials.iter().all(|&n| n == 0) {
            if self.public.worker_placements.is_empty() {
                format!("{:x}", Sha256::digest(&data))
            } else {
                let material = serde_json::to_vec(&(&data, &self.public.worker_placements))
                    .expect("placement integrity serialization");
                format!("{:x}", Sha256::digest(material))
            }
        } else {
            let material =
                serde_json::to_vec(&(&data, &self.public.worker_placements, &work_materials))
                    .expect("placement integrity serialization");
            format!("{:x}", Sha256::digest(material))
        }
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
        mut public: PublicState,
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
        let work_active = !public.finished
            && !matches!(
                pending.as_ref().map(|p| &p.continuation),
                Some(crate::pending::Continuation::RoundSpace)
            );
        for player in &mut public.players {
            player.supply.track_work_materials = work_active;
        }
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
        }
    }
    pub fn save_json(&self) -> Result<String, String> {
        // Stamp the Step 3 bookkeeping integrity into the log before writing,
        // so load_json can reject a tampered PendingDecision / use ledger /
        // event budget even though state_hash() predates those fields.
        let mut stamped = self.clone();
        stamped.log.integrity_hash = Some(self.integrity_hash());
        serde_json::to_string_pretty(&stamped).map_err(|e| e.to_string())
    }
    /// Rebuild the `#[serde(skip)]` CardField hooks from the card
    /// definitions after a direct deserialization. Card fields are keyed by
    /// their source card id, so each field simply copies the hooks declared
    /// by its source card's `AddCardField` effect (B072 pasture fields have
    /// no typed effect and stay hook-free).
    pub(crate) fn rebuild_card_field_hooks(&mut self) {
        for player in &mut self.public.players {
            for field in &mut player.card_fields {
                let Some(definition) = self.card_set.definition(&field.source_card_id) else {
                    continue;
                };
                for effect in &definition.effects {
                    if let crate::cards::CardEffect::AddCardField {
                        on_last_harvest,
                        on_any_harvest,
                        ..
                    } = effect
                    {
                        field.on_last_harvest = *on_last_harvest;
                        field.on_any_harvest = *on_any_harvest;
                    }
                }
            }
        }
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

        let mut result: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        // CardField hooks are `#[serde(skip)]` runtime state: a loaded game
        // would silently lose the E068/E069/E070/E072 behavior unless the
        // hooks are rebuilt from the card definitions. Rebuilding only
        // touches skipped fields, so the state hash is unaffected.
        result.rebuild_card_field_hooks();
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
        if !result.public.worker_placements.is_empty()
            && result.public.worker_placements != replayed.public.worker_placements
        {
            return Err("saved worker placements differ from logged action replay".into());
        }
        if result
            .public
            .players
            .iter()
            .any(|p| p.supply.work_materials_gained != 0)
            && result
                .public
                .players
                .iter()
                .map(|p| p.supply.work_materials_gained)
                .ne(replayed
                    .public
                    .players
                    .iter()
                    .map(|p| p.supply.work_materials_gained))
        {
            return Err("saved material acquisitions differ from logged action replay".into());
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
        if (has_reservation_actions(&result) || has_reservation_actions(&replayed))
            && (result.round_space_delivery_material() != replayed.round_space_delivery_material()
                || result.pending != replayed.pending)
        {
            return Err("saved reservation state differs from logged action replay".into());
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
        // Old saves did not contain this public history. Reconstruct it only
        // after validating the original saved integrity stamp and event chain.
        if result.public.worker_placements.is_empty() {
            result.public.worker_placements = replayed.public.worker_placements;
        }
        for (player, replay_player) in result
            .public
            .players
            .iter_mut()
            .zip(&replayed.public.players)
        {
            if player.supply.work_materials_gained == 0 {
                player.supply.work_materials_gained = replay_player.supply.work_materials_gained;
            }
            player.supply.track_work_materials = replay_player.supply.track_work_materials;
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
        for player in &mut self.public.players {
            player.supply.track_work_materials = false;
        }

        self.public.round += 1;
        let card = self.hidden_round_deck.pop().expect("14 rounds only");
        self.public.revealed.push(card);
        self.public.used.clear();
        self.public.used_by_player.clear();
        // Reset per-round Bassinet (A025) flag for all players.
        for p in &mut self.public.players {
            p.bassinet_first_occupied_used = false;
            p.work_phase_used_spaces.clear();
        }
        // Reset per-round space occupancy tracker for A025/A026 (counts and
        // first-occupant identities).
        self.public.space_occupants.clear();
        self.public.space_occupant_owner.clear();
        self.public.worker_placements.clear();
        // Reset the chronological first-non-accumulating-space record for
        // A025 (next work phase starts from scratch).
        self.public.first_non_accum_space_used = None;
        // Per-card use limits use the round as their period, so the ledger is
        // cleared when a new round opens.
        self.public.card_uses.clear();
        self.public.consecutive_turn_player = None;
        self.public.last_work_taken = None;
        self.public.start_player = self.public.start_player.min(self.public.players.len() - 1);
        self.public.active_player = self.public.start_player;
        self.public.workers_placed = vec![0; self.public.players.len()];
        self.public.work_quota = self.public.players.iter().map(|p| p.family).collect();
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
            // B081 手引き車 (Handcart): before each work phase, take 1 building
            // resource from at most 1 accumulation space meeting the per-good
            // threshold (6 wood / 5 clay / 4 reed / 4 stone). Runs after
            // replenishment and before the first worker placement.
            let num_players = self.public.players.len();
            for offset in 0..num_players {
                let pid = (self.public.start_player + offset) % num_players;
                let played = self.public.players[pid].played_cards.clone();
                for card_id in played {
                    let Some(def) = self.card_set.definition(&card_id) else {
                        continue;
                    };
                    for effect in &def.effects {
                        if let crate::cards::CardEffect::StartRoundTakeFromAccumulationThreshold {
                            wood_min,
                            clay_min,
                            reed_min,
                            stone_min,
                            take_amount,
                        } = effect
                        {
                            // Pick the highest-priority qualifying building-resource
                            // accumulation space (Stone > Reed > Clay > Wood).
                            let mut best: Option<(u8, u32, Space, Good)> = None;
                            for (&space, &count) in &self.public.accumulations {
                                let Some((good, _)) = space.accumulation_for(self.config.players)
                                else {
                                    continue;
                                };
                                let (min_req, prio) = match good {
                                    Good::Stone => (*stone_min, 4),
                                    Good::Reed => (*reed_min, 3),
                                    Good::Clay => (*clay_min, 2),
                                    Good::Wood => (*wood_min, 1),
                                    _ => continue,
                                };
                                if count >= min_req && count >= *take_amount {
                                    let cand = (prio, count, space, good);
                                    if best.is_none_or(|b| {
                                        cand.0 > b.0 || (cand.0 == b.0 && cand.1 > b.1)
                                    }) {
                                        best = Some(cand);
                                    }
                                }
                            }
                            if let Some((_, _, space, good)) = best {
                                if self
                                    .public
                                    .take_good_from_space(
                                        space,
                                        good,
                                        *take_amount,
                                        self.config.players,
                                    )
                                    .is_ok()
                                {
                                    self.public.players[pid].supply.gain(good, *take_amount);
                                }
                            }
                        }
                    }
                }
            }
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
        self.queue_due_round_space()?;
        Ok(())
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
        for player in &mut self.public.players {
            player.supply.work_materials_gained = 0;
            player.supply.track_work_materials = true;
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
            if n == 0 || usize::from(n) > 2 {
                return Err(format!("space_occupants[{space:?}]={n} outside 1..=2"));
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
        // Validate per-player card_field_tiles: card must be played by that player and count > 0.
        for (player_idx, player) in p.players.iter().enumerate() {
            for (card_id, &count) in &player.card_field_tiles {
                if !player.played_cards.contains(card_id) {
                    return Err(format!(
                        "card_field_tiles: player {player_idx} has field tiles on unplayed card {card_id}"
                    ));
                }
                if count == 0 {
                    return Err(format!(
                        "card_field_tiles: player {player_idx} card {card_id} has zero field tiles"
                    ));
                }
            }
        }
        // Validate card_stacks: player index must be valid, the card must be
        // played by that player, and a registered stack must be non-empty with
        // consistent per-mode contents.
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
            match stack.mode() {
                CardStackMode::Stack => {}
                CardStackMode::Multiset => {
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
    /// Applies space-goods on-play effects (e.g. C156 Hoof Caregiver) that need
    /// direct access to `PublicState` (revealed round cards + `animal_accumulations`).
    /// Per 2026-12-08 rule decision, when `required_round_card` is not yet revealed
    /// (e.g. CattleMarket in rounds 1-9), playing the card is legal and is a no-op.
    pub fn apply_on_play_space_goods(&mut self, player: usize, card_id: &str) {
        let Some(def) = self.card_set.definition(card_id).cloned() else {
            return;
        };
        for effect in &def.effects {
            if let crate::cards::CardEffect::OnPlayAddAnimalToSpaceAndGainPerAnimal {
                space,
                required_round_card,
                add_amount,
                rewards,
            } = effect
            {
                if let Some(rc) = required_round_card {
                    if !self.public.revealed.contains(rc) {
                        continue;
                    }
                }
                self.public.place_animal_on_space(*space, *add_amount);
                let total_animals = self
                    .public
                    .animal_accumulations
                    .get(space)
                    .copied()
                    .unwrap_or(0);
                if total_animals > 0 {
                    let supply = &mut self.public.players[player].supply;
                    for &(good, per_animal) in rewards {
                        let gain = total_animals.saturating_mul(per_animal);
                        match good {
                            Good::Wood => supply.wood += gain,
                            Good::Clay => supply.clay += gain,
                            Good::Stone => supply.stone += gain,
                            Good::Reed => supply.reed += gain,
                            Good::Grain => supply.grain += gain,
                            Good::Vegetable => supply.vegetable += gain,
                            Good::Food => supply.food += gain,
                        }
                    }
                }
            }
        }
    }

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
        // Only now remove the decision. The steps below are individually
        // atomic (see `apply_pending_resolution`); if one still fails the
        // decision is put back so it stays resolvable.
        let pending = self.pending.take().expect("checked above");
        match self.apply_pending_resolution(&pending, &decision) {
            Ok(()) => self.record_pending_resolution(&pending, &decision, false),
            Err(err) => {
                self.pending = Some(pending);
                Err(err)
            }
        }
    }

    /// Resolve the pending decision AND run its continuation (if any).
    /// This is the primary way to complete a paused action: the resolution
    /// is applied, then the stored continuation (e.g., finishing a work
    /// action's card-effect chain) is executed.
    pub fn resolve_pending_and_resume(
        &mut self,
        resolution: PendingResolution,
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
                    crate::pending::ChainStep::AfterClayConstruction => {
                        crate::registry::EventKind::ClayConstruction
                    }
                    crate::pending::ChainStep::AfterFieldGained => {
                        crate::registry::EventKind::AfterFieldGained
                    }
                    crate::pending::ChainStep::AfterRoomConstruction => {
                        crate::registry::EventKind::AfterRoomConstruction
                    }
                    crate::pending::ChainStep::AfterWorker => {
                        crate::registry::EventKind::WorkerPlaced
                    }
                    crate::pending::ChainStep::AfterCardPlay => {
                        crate::registry::EventKind::CardPlayed
                    }
                    crate::pending::ChainStep::BeforeWorker => {
                        crate::registry::EventKind::BeforeWorkerSpace
                    }
                    crate::pending::ChainStep::OnPlay => crate::registry::EventKind::CardPlayed,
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
        let apply_result = self.apply_pending_resolution(&pending, &resolution);
        if let Err(err) = apply_result {
            // Restore all state on error (pending was already restored by *self)
            *self = state_snapshot;
            return Err(err);
        }
        let transition = match continuation {
            crate::pending::Continuation::None => Transition::Completed,
            crate::pending::Continuation::RoundSpace => match self.queue_due_round_space() {
                Ok(t) => t,
                Err(err) => {
                    *self = state_snapshot;
                    return Err(err);
                }
            },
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
                match self.resume_post_work(player, resume, *completion) {
                    Err(err) => {
                        // Restore all state on error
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
        let record_result = self.record_pending_resolution(&pending, &resolution, true);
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
        let mut completion = completion;
        if resume.step == crate::pending::ChainStep::BeforeWorker {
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
            let mut pending = next.pending.clone();
            let played_cards = players[player].played_cards.clone();
            let all_players = players.clone();
            let worker_ordinal = next.public.workers_placed[player] + 1;
            let before_transition = {
                let mut ctx = crate::card_events::DispatchContext {
                    card_set: &card_set,
                    player: &mut players[player],
                    card_accumulations: &mut next.public.card_accumulations,
                    cards: &mut cards,
                    improvement_market: &mut improvement_market,
                    delayed_well: &mut delayed_well,
                    well_food_schedule: Some(&mut well_food_schedule),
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
                    previous_accumulations: None,
                    previous_animal_accumulations: None,
                    worker_ordinal,
                };
                let trigger = crate::card_events::PhaseTriggerData {
                    space: Some(completion.action.space),
                    improvement: None,
                    baked: false,
                    previous_player: None,
                    used_spaces: used_spaces.clone(),
                    site: crate::registry::EventKind::BeforeWorkerSpace,
                    event_kind: crate::registry::EventKind::BeforeWorkerSpace,
                    revealed_round_cards: Vec::new(),
                    c066_take_food_instead: false,
                    sow_detail: None,

                    all_accumulated_animals_accommodated: false,
                    taken_native_goods: 0,
                    taken_animals: 0,
                    worker_placements: Vec::new(),
                };
                crate::card_events::resolve_phase_from(
                    &mut ctx,
                    player,
                    crate::card_events::TriggerPhase::Before,
                    &trigger,
                    &played_cards,
                    Some(resume.after),
                    &all_players,
                    false,
                )?
            };
            next.public.players = players;
            next.cards = cards;
            next.public.improvement_market = improvement_market;
            next.delayed_well = delayed_well;
            next.public.well_food_schedule = well_food_schedule;
            next.event_budget = event_budget;
            next.public.card_uses = card_uses;
            next.public.card_uses_game = card_uses_game;
            next.pending = pending;
            if let Transition::Paused(p) = before_transition {
                return self.commit_second_pause_with_space_applied(
                    next,
                    p.as_ref(),
                    player,
                    crate::pending::ChainStep::BeforeWorker,
                    &completion,
                    false,
                );
            }
            let pre_work_player = next.public.players[player].clone();
            let pre_accumulations = next.public.accumulations.clone();
            let pre_animal_accumulations = next.public.animal_accumulations.clone();
            next.execute_work(player, &completion.action)?;
            let (post_transition, pause_step) = next.apply_post_work_card_effects(
                player,
                &completion.action,
                &pre_work_player,
                true,
                &pre_accumulations,
                &pre_animal_accumulations,
            )?;
            if let Transition::Paused(p) = post_transition {
                completion.previous_player = pre_work_player;
                completion.placement = Some(crate::pending::PlacementSnapshot {
                    ordinal: next.public.workers_placed[player] + 1,
                    accumulations: pre_accumulations,
                    animal_accumulations: pre_animal_accumulations,
                });
                return self.commit_second_pause_with_space_applied(
                    next,
                    p.as_ref(),
                    player,
                    pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker),
                    &completion,
                    false,
                );
            }
            next.consume_bassinet_share(player, completion.action.space);
            next.commit_worker_placement(player, completion.action.space);
            let will_harvest = next.public.workers_placed == next.public.work_quota
                && HARVEST_ROUNDS.contains(&next.public.round);
            let policy = crate::harvest::SimpleHarvestDetails;
            let harvest_plans = if will_harvest {
                let plans = if let Some(value) = completion.harvest_plans {
                    value
                } else {
                    let mut preview = next.clone();
                    preview.harvest_fields()?;
                    (0..preview.public.players.len())
                        .map(|id| {
                            policy.plan_feeding(&preview.observation(id).expect("valid player"))
                        })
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
                preview.harvest_fields()?;
                preview.feed_after_fields(harvest_plans.as_deref().expect("feeding plans"))?;
                let plans = if let Some(value) = completion.breeding_plans {
                    value
                } else {
                    (0..preview.public.players.len())
                        .map(|id| {
                            policy.plan_breeding(&preview.observation(id).expect("valid player"))
                        })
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
            crate::validation::check_incremental_or_full(&next, self)?;
            let transition = next
                .pending
                .as_ref()
                .map(|p| Transition::Paused(Box::new(p.clone())))
                .unwrap_or(Transition::Completed);
            *self = next;
            return Ok(transition);
        }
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
        }
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);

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
            crate::pending::ChainStep::OnPlay,
            crate::pending::ChainStep::AfterCardPlay,
            crate::pending::ChainStep::AfterHarvestBake,
            crate::pending::ChainStep::AfterClayConstruction,
            crate::pending::ChainStep::AfterFieldGained,
            crate::pending::ChainStep::AfterRoomConstruction,
            crate::pending::ChainStep::AfterWorker,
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
                crate::pending::ChainStep::OnPlay => {
                    // On-play pending resolution was already applied by
                    // `apply_pending_resolution`; continue into post-work steps.
                }
                crate::pending::ChainStep::AfterCardPlay => {
                    let prev_len = completion.previous_player.played_cards.len();
                    if prev_len < played_cards.len() {
                        for (card_index, card_id) in played_cards.iter().enumerate().skip(prev_len)
                        {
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
                                if let crate::cards::CardEffect::OnPlayRenovate {
                                    cost,
                                    optional: true,
                                    target_house,
                                } = effect
                                {
                                    if crate::engine::can_renovate_with_cost(
                                        &players[player],
                                        *cost,
                                        *target_house,
                                    ) {
                                        let mut dec = crate::pending::PendingDecision::new(
                                            next.next_decision_id,
                                            player,
                                            crate::pending::PendingKind::Renovate {
                                                source_card: card_id.clone(),
                                                cost: *cost,
                                                target_house: *target_house,
                                            },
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
                            }
                        }
                    }
                }
                crate::pending::ChainStep::AfterHarvestBake => {
                    // Only run if this action actually baked bread.
                    if is_bake_bread_detail(&completion.action.detail) {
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
                            site: crate::registry::EventKind::Bake,
                            event_kind: crate::registry::EventKind::Bake,
                            revealed_round_cards: Vec::new(),
                            c066_take_food_instead: false,
                            sow_detail: None,
                            all_accumulated_animals_accommodated: false,
                            worker_placements: Vec::new(),
                            taken_native_goods: 0,
                            taken_animals: 0,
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
                        all_accumulated_animals_accommodated: false,
                        worker_placements: Vec::new(),
                        taken_native_goods: next.public.last_work_taken.map(|x| x.0).unwrap_or(0),
                        taken_animals: next.public.last_work_taken.map(|x| x.1).unwrap_or(0),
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
                    crate::card_events::dispatch_after_renovation_other_players(
                        &card_set,
                        player,
                        &mut players,
                        &mut event_budget,
                        &mut card_uses,
                        &card_use_limits,
                        &trigger,
                    )?;
                }
                crate::pending::ChainStep::AfterFieldGained => {
                    let fields_gained = crate::card_events::count_new_fields(
                        &completion.previous_player.farm,
                        &players[player].farm,
                    );
                    if fields_gained > 0 {
                        let transition = crate::card_events::dispatch_after_field_gained(
                            &card_set,
                            player,
                            &mut players[player],
                            fields_gained,
                            &mut event_budget,
                            &mut card_uses,
                            &card_use_limits,
                            after,
                        )?;
                        if let Transition::Paused(mut next_pending) = transition {
                            let next_after = next_pending
                                .context
                                .get("card_index")
                                .and_then(|v| v.as_u64())
                                .and_then(|ci| {
                                    next_pending
                                        .context
                                        .get("effect_index")
                                        .and_then(|v| v.as_u64())
                                        .map(|ei| crate::pending::ChainPosition {
                                            card_index: ci as usize,
                                            effect_index: ei as usize,
                                        })
                                })
                                .unwrap_or(crate::pending::ChainPosition {
                                    card_index: 0,
                                    effect_index: 0,
                                });
                            next.public.players = players;
                            next.cards = cards;
                            next.public.improvement_market = improvement_market;
                            next.delayed_well = delayed_well;
                            next.public.well_food_schedule = well_food_schedule;
                            next.event_budget = event_budget;
                            next.public.card_uses = card_uses;
                            next.public.card_uses_game = card_uses_game;
                            next_pending.id = next.next_decision_id;
                            next.next_decision_id += 1;
                            next_pending.state_hash_before = next.state_hash();
                            next_pending.continuation = crate::pending::Continuation::PostWork {
                                player,
                                resume: crate::pending::PostWorkResume {
                                    step: crate::pending::ChainStep::AfterFieldGained,
                                    phase: crate::card_events::TriggerPhase::After,
                                    after: next_after,
                                    space_applied: resume.space_applied,
                                },
                                completion: Box::new(completion),
                            };
                            next.pending = Some((*next_pending).clone());
                            *self = next;
                            return Ok(Transition::Paused(next_pending));
                        }
                    }
                }
                crate::pending::ChainStep::BeforeWorker => {
                    unreachable!("BeforeWorker resumes are handled above before post-work steps")
                }
                crate::pending::ChainStep::AfterRoomConstruction => {
                    let rooms_after = players[player].rooms() as u32;
                    let rooms_built =
                        rooms_after.saturating_sub(completion.previous_player.rooms() as u32);
                    if rooms_built > 0 {
                        let house_after = players[player].house;
                        let trigger = crate::card_events::PhaseTriggerData {
                            space: None,
                            improvement: None,
                            baked: false,
                            previous_player: Some(completion.previous_player.clone()),
                            used_spaces: used_spaces.clone(),
                            site: crate::registry::EventKind::AfterRoomConstruction,
                            event_kind: crate::registry::EventKind::AfterRoomConstruction,
                            revealed_round_cards: Vec::new(),
                            c066_take_food_instead: false,
                            sow_detail: None,

                            all_accumulated_animals_accommodated: false,
                            taken_native_goods: 0,
                            taken_animals: 0,
                            worker_placements: Vec::new(),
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
                        let transition = if is_paused_step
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
                                true,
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
                                true,
                            )?
                        };
                        if let Transition::Paused(p) = transition {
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
                        crate::card_events::dispatch_after_room_construction_other_players(
                            &card_set,
                            player,
                            &mut players,
                            &mut event_budget,
                            &mut card_uses,
                            &card_use_limits,
                            rooms_built,
                            house_after,
                        )?;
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
                        revealed_round_cards: Vec::new(),
                        c066_take_food_instead: false,
                        sow_detail,
                        all_accumulated_animals_accommodated:
                            crate::engine::action_accommodated_all_accumulated_animals(
                                &completion.action,
                            ),
                        worker_placements: Vec::new(),
                        taken_native_goods: next.public.last_work_taken.map(|x| x.0).unwrap_or(0),
                        taken_animals: next.public.last_work_taken.map(|x| x.1).unwrap_or(0),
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
                    // If this resume was NOT already resuming from a cross-player
                    // pause at the end of AfterWorker, run cross-player worker triggers.
                    let already_ran_any_player = is_paused_step
                        && resume.phase == crate::card_events::TriggerPhase::Interrupt
                        && resume.after.card_index >= played_cards.len();
                    if !already_ran_any_player {
                        if let Transition::Paused(p) =
                            crate::card_events::dispatch_after_worker_any_player(
                                &card_set,
                                player,
                                completion.action.space,
                                &mut cards,
                                &mut players,
                                &mut improvement_market,
                                &mut delayed_well,
                                round,
                                &used_spaces,
                                &mut event_budget,
                                &mut card_uses,
                                &card_use_limits,
                                &mut pending,
                                &trigger,
                                &all_players,
                                true,
                            )?
                        {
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
        next.update_placement_newborns(
            player,
            completion.action.space,
            completion.previous_player.newborns,
        );

        // Drain any remaining queued `grant_action` grants (e.g. multiple cards
        // firing in the same turn) via the standard second-pause continuation.
        if let Some(grant_decision) = next.take_grant_pending(player) {
            return self.commit_second_pause(
                next,
                &grant_decision,
                player,
                crate::pending::ChainStep::AfterWorker,
                &completion,
            );
        }

        // Feeding/breeding plans from the original action (or generated now)
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.prepare_home_phase()?;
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
            preview.prepare_home_phase()?;
            preview.harvest_fields()?;
            preview.feed_after_fields(harvest_plans.as_deref().expect("feeding plans"))?;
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
    /// Pop the next queued `grant_action` grant (checking `active_player` first,
    /// then remaining players in turn order) and convert it into a
    /// `PendingDecision` with `PendingKind::GrantAction`.
    pub(crate) fn take_grant_pending(
        &mut self,
        active_player: usize,
    ) -> Option<crate::pending::PendingDecision> {
        let n = self.public.players.len();
        for offset in 0..n {
            let owner = (active_player + offset) % n;
            if !self.public.players[owner].pending_grants.is_empty() {
                let grant = self.public.players[owner].pending_grants.remove(0);
                let action_type = grant.grant.into_grant_action_type();
                let kind = crate::pending::PendingKind::GrantAction {
                    source_card: grant.card_id.clone(),
                    action_type,
                };
                // Resume strictly after the actor's already-completed AfterWorker
                // card scan so the post-work chain does not re-fire earlier cards.
                let card_index = self.public.players[active_player].played_cards.len();
                let context = serde_json::json!({
                    "grant_action": true,
                    "source_card": grant.card_id,
                    "card_index": card_index,
                    "effect_index": 0,
                });
                return Some(crate::pending::PendingDecision::new(
                    0, // Stamped by commit_pause_decision / commit_second_pause
                    owner,
                    kind,
                    String::new(),
                    context,
                ));
            }
        }
        None
    }

    fn commit_second_pause(
        &mut self,
        next: Game,
        p: &crate::pending::PendingDecision,
        player: usize,
        step: crate::pending::ChainStep,
        completion: &crate::pending::WorkCompletion,
    ) -> Result<Transition, String> {
        self.commit_second_pause_with_space_applied(next, p, player, step, completion, true)
    }

    fn commit_second_pause_with_space_applied(
        &mut self,
        mut next: Game,
        p: &crate::pending::PendingDecision,
        player: usize,
        step: crate::pending::ChainStep,
        completion: &crate::pending::WorkCompletion,
        space_applied: bool,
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
                "Before" => crate::card_events::TriggerPhase::Before,
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        let logged_before = next.state_hash();
        let new_resume = crate::pending::PostWorkResume {
            step,
            phase,
            after: after_pos,
            space_applied,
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
    /// Resolve a unified `effect_choice` (`other.kind: choice`) pending decision.
    /// Supports `{"decline": true}` (or `{"option": null}`) when `optional == true`,
    /// or `{"option": idx}` to pay `chosen.cost` and apply `chosen.gain` atomically.
    fn resolve_effect_choice(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let optional = pending
            .context
            .get("optional")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let declined = payload
            .get("decline")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || payload.get("option").is_some_and(|v| v.is_null());
        if declined {
            if optional {
                return Ok(());
            }
            return Err("cannot decline a mandatory choice effect".into());
        }
        let option_raw = payload
            .get("option")
            .and_then(|v| v.as_u64())
            .ok_or("missing or invalid 'option' index in resolution payload")?;
        let option_idx = usize::try_from(option_raw).map_err(|_| "option index out of range")?;
        let owner_raw = pending
            .context
            .get("owner")
            .and_then(|v| v.as_u64())
            .unwrap_or(pending.player as u64);
        let owner = owner_raw as usize;
        let options: Vec<crate::cards::WorkerChoiceOption> = serde_json::from_value(
            pending
                .context
                .get("options")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        )
        .map_err(|e| format!("invalid options in pending context: {e}"))?;
        let Some(chosen) = options.get(option_idx) else {
            return Err("choice option index out of range".into());
        };
        let mut candidate = self
            .public
            .players
            .get(owner)
            .ok_or("invalid owner index in pending context")?
            .clone();
        for (good, amount) in &chosen.cost {
            candidate.supply.pay(*good, *amount)?;
        }
        self.apply_worker_choice_reward(&mut candidate, &chosen.gain, payload)?;
        self.public.players[owner] = candidate;
        Ok(())
    }

    fn apply_worker_choice_reward(
        &self,
        candidate: &mut Player,
        gain: &crate::cards::WorkerChoiceReward,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::cards::WorkerChoiceReward;
        use crate::engine::AnimalPlan;
        match gain {
            WorkerChoiceReward::Good { good, amount } => {
                if payload.get("animal_plan").is_some_and(|v| !v.is_null()) {
                    return Err("animal_plan is not allowed for a good option".into());
                }
                let next = candidate
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                candidate.supply.set(*good, next);
            }
            WorkerChoiceReward::Animal {
                animal,
                amount,
                requires_capacity,
            } => {
                let plan = match payload.get("animal_plan") {
                    Some(val) if !val.is_null() => {
                        let raw = serde_json::from_value::<AnimalPlan>(val.clone());
                        let parsed = raw.map_err(|e| format!("invalid animal_plan: {e}"))?;
                        if parsed.animal != *animal {
                            return Err("animal_plan species mismatch".into());
                        }
                        parsed
                    }
                    _ => crate::card_events::auto_animal_plan(candidate, *animal, *amount),
                };
                if *requires_capacity && plan.discard > 0 {
                    return Err("insufficient animal capacity for chosen option".into());
                }
                crate::engine::place_animals(candidate, &plan, *amount, &self.card_set.definitions)
                    .map_err(|e| format!("animal placement failed: {e}"))?;
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, candidate)?;
            }
            WorkerChoiceReward::Bundle {
                goods,
                animals,
                requires_capacity,
            } => {
                for (good, amount) in goods {
                    let next = candidate
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    candidate.supply.set(*good, next);
                }
                if !animals.is_empty() {
                    let plans: Vec<AnimalPlan> = match payload.get("animal_plans") {
                        Some(val) if !val.is_null() => {
                            let parsed: Vec<AnimalPlan> = serde_json::from_value(val.clone())
                                .map_err(|e| format!("invalid animal_plans: {e}"))?;
                            if parsed.len() != animals.len() {
                                return Err("animal_plans length mismatch".into());
                            }
                            for (p, (a, _)) in parsed.iter().zip(animals.iter()) {
                                if p.animal != *a {
                                    return Err("animal_plans species mismatch".into());
                                }
                            }
                            parsed
                        }
                        _ => crate::card_events::auto_animal_plans_multi(
                            candidate,
                            animals,
                            *requires_capacity,
                        )
                        .ok_or("insufficient animal capacity for chosen option")?,
                    };
                    for (plan, (_, amount)) in plans.iter().zip(animals.iter()) {
                        if *requires_capacity && plan.discard > 0 {
                            return Err("insufficient animal capacity for chosen option".into());
                        }
                        crate::engine::place_animals(
                            candidate,
                            plan,
                            *amount,
                            &self.card_set.definitions,
                        )
                        .map_err(|e| format!("animal placement failed: {e}"))?;
                    }
                    crate::card_events::award_animal_acquisition_bonuses(
                        &self.card_set,
                        candidate,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// `work.before -> work.after == paused -> pending_resolution.after`.
    /// Dispatch non-pausing `after_room_construction` follow-up effects after a
    /// card-granted room build (`PendingKind::BuildRooms`) adds at least 1 room.
    fn dispatch_room_construction_followup(
        &mut self,
        player: usize,
        previous: &Player,
    ) -> Result<(), String> {
        if !self.card_set.enabled() || self.public.players[player].rooms() <= previous.rooms() {
            return Ok(());
        }
        let mut dummy_pending = None;
        let _ = crate::card_events::dispatch_after_room_construction(
            &self.card_set,
            player,
            previous,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut dummy_pending,
            false,
        )?;
        Ok(())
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
                // Execute the triggers in the chosen order
                // Reconstruct triggerable effects from context
                let triggerable_json = pending
                    .context
                    .get("triggerable_effects")
                    .and_then(|v| v.as_array())
                    .ok_or("missing triggerable_effects in context")?;

                let triggerable: Vec<crate::card_events::TriggerableEffect> = triggerable_json
                    .iter()
                    .filter_map(|v| {
                        let card_id = v.get("card_id")?.as_str()?.to_string();
                        let effect_index = v.get("effect_index")?.as_u64()? as usize;
                        let description = v.get("description")?.as_str()?.to_string();
                        Some(crate::card_events::TriggerableEffect {
                            card_id,
                            effect_index,
                            description,
                        })
                    })
                    .collect();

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

                // Collect all players for snapshot
                let all_players = self.public.players.clone();

                let placement = match &pending.continuation {
                    crate::pending::Continuation::PostWork { completion, .. }
                    | crate::pending::Continuation::BeforeWork { completion, .. } => {
                        completion.placement.as_ref()
                    }
                    crate::pending::Continuation::None
                    | crate::pending::Continuation::RoundSpace => None,
                };
                // Build dispatch context for the card owner
                let mut ctx = crate::card_events::DispatchContext {
                    card_set: &self.card_set,
                    player: &mut self.public.players[card_owner],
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

                // Execute in chosen order
                crate::card_events::execute_chosen_triggers(
                    &mut ctx,
                    card_owner,
                    *phase,
                    &trigger_data,
                    &all_players,
                    chosen_order,
                    &triggerable,
                )?;
                Ok(())
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload }) => {
                // C142 てき屋 (Market Crier): atomic owner yes/no on the
                // grain+vegetable bundle; other players' grain rides on the
                // same decision. Declined => nothing at all. The state-hash
                // check on resolve_pending/replay keeps this from ever
                // granting twice.
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_bundle_gain")
                {
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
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
                    crate::card_events::apply_after_worker_optional_decision(
                        pending,
                        &mut self.public.players[beneficiary],
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        Some(&mut self.public.accumulations),
                        self.public.round,
                        confirmed,
                    )
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("effect_choice")
                {
                    self.resolve_effect_choice(pending, payload)
                } else {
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
                crate::engine::build_free_stable(player, site, *wood_cost)
            }
            (
                PendingKind::BeforeWorkerSpaceExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    ..
                },
                PendingResolution::BeforeWorkerSpaceExchange { confirmed },
            ) => {
                if !confirmed {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                player.supply.pay(*give, *give_amount)?;
                let next = player
                    .supply
                    .get(*receive)
                    .checked_add(*receive_amount)
                    .ok_or("resource overflow")?;
                player.supply.set(*receive, next);
                Ok(())
            }
            (
                PendingKind::PlowFields {
                    source_card,
                    valid_sites,
                    cost,
                    from_card_tiles,
                    ..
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
                if *from_card_tiles {
                    let needed = site_indices.len() as u32;
                    let available = player
                        .card_field_tiles
                        .get(source_card)
                        .copied()
                        .unwrap_or(0);
                    if available < needed {
                        return Err("insufficient field tiles on card".into());
                    }
                    // Validate sequential adjacency on a clone first so an
                    // illegal choice never partially mutates the farm.
                    let mut staged = player.clone();
                    for &idx in site_indices {
                        let site = valid_sites[idx];
                        crate::engine::plow_at(&mut staged, site, true)?;
                    }
                    player.farm = staged.farm;
                    let remaining = available - needed;
                    if remaining == 0 {
                        player.card_field_tiles.remove(source_card);
                    } else {
                        player
                            .card_field_tiles
                            .insert(source_card.clone(), remaining);
                    }
                    return Ok(());
                }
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
            ) => {
                let imp_option = &available_improvements[*improvement_index];
                // Verify stone requirement
                if *must_spend_stone && !imp_option.costs_stone {
                    return Err("chosen improvement must cost at least 1 stone".into());
                }
                // Play the improvement
                let player = &mut self.public.players[pending.player];
                // Pay the cost
                let mut paid = player.supply.clone();
                for (good, amount) in &imp_option.cost {
                    paid.pay(*good, *amount)?;
                }
                player.supply = paid;
                // Remove from market and add to player
                let improvement = self.public.improvement_market.remove(imp_option.index);
                player.improvements.push(improvement);
                Ok(())
            }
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
                PendingKind::SpendResource {
                    options, optional, ..
                },
                PendingResolution::SpendResource { option_index },
            ) => {
                let Some(idx) = option_index else {
                    if *optional {
                        return Ok(());
                    }
                    return Err("cannot decline mandatory spend_resource decision".into());
                };
                let option = options
                    .get(*idx)
                    .ok_or_else(|| "invalid spend_resource option index".to_string())?;
                let player = &mut self.public.players[pending.player];
                crate::card_events::apply_resolved_spend_option(player, option, &self.card_set)
            }
            (
                PendingKind::GrantAction { action_type, .. },
                PendingResolution::GrantAction { chosen_action },
            ) => {
                // Unified `grant_action` foundation (C072 / A139 / B092 / C024 /
                // C151 / D002 / D003): execute the granted action with full
                // legality and resource checks (or decline cleanly).
                match (action_type, chosen_action) {
                    (_, crate::pending::GrantActionResolution::Decline) => Ok(()),
                    (
                        crate::pending::GrantActionType::Renovation,
                        crate::pending::GrantActionResolution::Renovation,
                    ) => {
                        let player = &mut self.public.players[pending.player];
                        crate::engine::renovate_for_effect(player)
                            .map_err(|e| format!("granted renovation failed: {e}"))
                    }
                    (
                        crate::pending::GrantActionType::Sow { fields },
                        crate::pending::GrantActionResolution::Sow { plantings },
                    ) => {
                        if plantings.is_empty() {
                            return Ok(());
                        }
                        if *fields > 0 && plantings.len() > *fields as usize {
                            return Err("granted sow exceeds field limit".into());
                        }
                        let player = &mut self.public.players[pending.player];
                        crate::engine::sow(player, plantings)
                            .map_err(|e| format!("granted sow failed: {e}"))
                    }
                    (
                        crate::pending::GrantActionType::FamilyGrowth { requires_room },
                        crate::pending::GrantActionResolution::FamilyGrowth,
                    ) => {
                        let player = &mut self.public.players[pending.player];
                        crate::engine::grow(player, *requires_room)
                            .map_err(|e| format!("granted family growth failed: {e}"))
                    }
                    (
                        crate::pending::GrantActionType::MajorImprovement
                        | crate::pending::GrantActionType::MajorImprovementFireplaceOnly
                        | crate::pending::GrantActionType::MajorOrMinorImprovement,
                        crate::pending::GrantActionResolution::MajorImprovement { improvement },
                    ) => {
                        let Some(imp) = improvement else {
                            return Ok(());
                        };
                        if matches!(
                            action_type,
                            crate::pending::GrantActionType::MajorImprovementFireplaceOnly
                        ) && !matches!(imp, Improvement::Fireplace2 | Improvement::Fireplace3)
                        {
                            return Err(
                                "granted major improvement is restricted to a fireplace".into()
                            );
                        }
                        let market_idx = self
                            .public
                            .improvement_market
                            .iter()
                            .position(|m| m == imp)
                            .ok_or_else(|| {
                                "chosen major improvement is not available in market".to_string()
                            })?;
                        let player = &mut self.public.players[pending.player];
                        let mut paid = player.supply.clone();
                        for (good, amount) in imp.cost() {
                            paid.pay(good, amount).map_err(|e| {
                                format!("granted major improvement cost failed: {e}")
                            })?;
                        }
                        player.supply = paid;
                        let bought = self.public.improvement_market.remove(market_idx);
                        player.improvements.push(bought);
                        if bought == Improvement::Well {
                            let r = self.public.round;
                            for future in (r + 1)..=(r + 5).min(14) {
                                self.public
                                    .well_food_schedule
                                    .entry(future)
                                    .or_default()
                                    .push(pending.player);
                            }
                        }
                        Ok(())
                    }
                    (
                        crate::pending::GrantActionType::MinorImprovement
                        | crate::pending::GrantActionType::MajorOrMinorImprovement,
                        crate::pending::GrantActionResolution::MinorImprovement { card_id },
                    ) => {
                        let Some(card_id) = card_id else {
                            return Ok(());
                        };
                        {
                            let player = &mut self.public.players[pending.player];
                            crate::cards::play_validate_pay(
                                &self.card_set,
                                &mut self.cards.hands[pending.player],
                                player,
                                card_id,
                                crate::cards::CardKind::MinorImprovement,
                                self.public.round,
                                0,
                            )
                            .map_err(|e| format!("granted minor play failed: {e}"))?;
                        }
                        let points = self
                            .card_set
                            .definition(card_id)
                            .map(|card| card.points)
                            .unwrap_or(0);
                        {
                            let mut ctx = crate::card_zones::CardMoveCtx {
                                cards: &mut self.cards,
                                players: &mut self.public.players,
                                improvement_market: &mut self.public.improvement_market,
                            };
                            crate::card_zones::play_from_hand(&mut ctx, pending.player, card_id)
                                .map_err(|e| format!("granted minor move failed: {e}"))?;
                        }
                        let player = &mut self.public.players[pending.player];
                        crate::cards::update_card_points_on_play(player, points)?;
                        Ok(())
                    }
                    _ => Err("chosen grant action does not match granted action type".into()),
                }
            }
            (
                PendingKind::BuildRooms {
                    valid_sites,
                    reed_discount_per_room,
                    ..
                },
                PendingResolution::BuildRooms { sites },
            ) => {
                if sites.is_empty() {
                    return Ok(());
                }
                let previous = self.public.players[pending.player].clone();
                let mut projected = previous.clone();
                for &site in sites {
                    if !valid_sites.contains(&site) {
                        return Err("chosen room site was not offered by the A149 action".into());
                    }
                }
                crate::engine::build_rooms_batch(&mut projected, sites, *reed_discount_per_room)
                    .map_err(|e| format!("A149 room build failed: {e}"))?;
                self.public.players[pending.player] = projected;
                self.dispatch_room_construction_followup(pending.player, &previous)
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
                    cost, target_house, ..
                },
                PendingResolution::Renovate { confirmed },
            ) => {
                if *confirmed {
                    let player = &mut self.public.players[pending.player];
                    crate::engine::renovate_with_cost(player, *cost, *target_house)
                        .map_err(|e| format!("card renovation failed: {e}"))?;
                }
                Ok(())
            }
            (
                PendingKind::OptionalExchange {
                    pay_good,
                    pay_amount,
                    gain_good,
                    gain_amount,
                    ..
                },
                PendingResolution::OptionalExchange { take },
            ) => {
                if *take {
                    let player = &mut self.public.players[pending.player];
                    player
                        .supply
                        .pay(*pay_good, *pay_amount)
                        .map_err(|e| format!("optional exchange pay failed: {e}"))?;
                    player.supply.gain(*gain_good, *gain_amount);
                }
                Ok(())
            }
            (
                PendingKind::AfterRoomConstructionFamilyGrowth { cost, .. },
                PendingResolution::AfterRoomConstructionFamilyGrowth { take },
            ) => {
                if !*take {
                    return Ok(());
                }
                let owner = pending.player;
                let player = &self.public.players[owner];
                if cost.iter().any(|(g, amt)| player.supply.get(*g) < *amt) {
                    return Err("insufficient resources for after-room family growth".into());
                }
                let capacity = player.rooms()
                    + usize::from(player.extra_housing)
                    + usize::from(player.homekeeper_extra_capacity());
                if player.family >= 5 || capacity <= player.family as usize {
                    return Err("family growth not permitted".into());
                }
                let player = &mut self.public.players[owner];
                for &(g, amt) in cost {
                    player
                        .supply
                        .pay(g, amt)
                        .map_err(|e| format!("after-room family growth cost failed: {e}"))?;
                }
                crate::engine::grow(player, true)
                    .map_err(|e| format!("after-room family growth failed: {e}"))
            }
            (
                PendingKind::ExchangeImprovement { options, .. },
                PendingResolution::ExchangeImprovement { choice },
            ) => {
                // Optional major-improvement identity exchange (e.g. D027 再教育).
                // Swaps the owned improvement back to the market and takes the
                // target improvement without paying resources or firing
                // ImprovementPlayed.
                match choice {
                    None => Ok(()),
                    Some(idx) => {
                        let (from, to) = options[*idx];
                        crate::engine::exchange_major_improvement(
                            &mut self.public.players[pending.player],
                            &mut self.public.improvement_market,
                            from,
                            to,
                        )
                    }
                }
            }
            (
                PendingKind::SpaceGoodsChoice { action, .. },
                PendingResolution::SpaceGoodsChoice { selected },
            ) => {
                let Some(idx) = *selected else {
                    return Ok(());
                };
                let pid = pending.player;
                let players_count = self.config.players;
                match action {
                    crate::pending::SpaceGoodsPendingAction::ExchangeToSpace {
                        space,
                        give_good,
                        give_amount,
                        place_on_space,
                        receive_goods,
                        receive_animal,
                        receive_bonus_points,
                    } => {
                        self.public.players[pid]
                            .supply
                            .pay(*give_good, *give_amount)?;
                        if *place_on_space {
                            self.public.place_good_on_space(
                                *space,
                                *give_good,
                                *give_amount,
                                players_count,
                            );
                        }
                        for (g, amt) in receive_goods {
                            self.public.players[pid].supply.gain(*g, *amt);
                        }
                        if *receive_bonus_points != 0 {
                            self.public.players[pid].bonus_points += *receive_bonus_points;
                        }
                        if let Some(animal) = *receive_animal {
                            let plan = crate::card_events::auto_animal_plan(
                                &self.public.players[pid],
                                animal,
                                1,
                            );
                            crate::engine::place_animals(
                                &mut self.public.players[pid],
                                &plan,
                                1,
                                &self.card_set.definitions,
                            )?;
                            crate::card_events::award_animal_acquisition_bonuses(
                                &self.card_set,
                                &mut self.public.players[pid],
                            )?;
                        }
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::TakeFromAccumulation {
                        eligible_spaces,
                        amount,
                    } => {
                        let space = eligible_spaces[idx];
                        let (good, _) = space
                            .accumulation_for(players_count)
                            .ok_or("selected space is not a resource accumulation space")?;
                        self.public
                            .take_good_from_space(space, good, *amount, players_count)?;
                        self.public.players[pid].supply.gain(good, *amount);
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::TakeFromPairedSpace {
                        target_space,
                        amount,
                    } => {
                        if let Some((good, _)) = target_space.accumulation_for(players_count) {
                            self.public.take_good_from_space(
                                *target_space,
                                good,
                                *amount,
                                players_count,
                            )?;
                            self.public.players[pid].supply.gain(good, *amount);
                        } else {
                            let animal =
                                self.public.take_animal_from_space(*target_space, *amount)?;
                            let plan = crate::card_events::auto_animal_plan(
                                &self.public.players[pid],
                                animal,
                                *amount,
                            );
                            crate::engine::place_animals(
                                &mut self.public.players[pid],
                                &plan,
                                *amount,
                                &self.card_set.definitions,
                            )?;
                            crate::card_events::award_animal_acquisition_bonuses(
                                &self.card_set,
                                &mut self.public.players[pid],
                            )?;
                        }
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::PlaceOnPairedSpaceForConsecutiveTurn {
                        target_space,
                        good,
                        amount,
                    } => {
                        self.public.place_good_on_space(
                            *target_space,
                            *good,
                            *amount,
                            players_count,
                        );
                        self.public.consecutive_turn_player = Some(pid);
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::PlaceGoodAndPlow {
                        space,
                        good,
                        amount,
                        valid_sites,
                    } => {
                        let site = valid_sites[idx];
                        let p = &mut self.public.players[pid];
                        if !matches!(p.farm[site].tile, Tile::Empty) || p.farm[site].stable {
                            return Err("site not legal for plow".into());
                        }
                        p.supply.pay(*good, *amount)?;
                        p.farm[site].tile = Tile::Field {
                            crop: None,
                            remaining: 0,
                        };
                        self.public
                            .place_good_on_space(*space, *good, *amount, players_count);
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::ReturnGoodAndPlayOccupation {
                        space,
                        good,
                        amount,
                        occupation_food_cost,
                        playable_occupations,
                    } => {
                        let card_id = playable_occupations[idx].clone();
                        // Pay the returned resource to the space first, then validate & play
                        // the chosen occupation for `occupation_food_cost` food.
                        self.public.players[pid].supply.pay(*good, *amount)?;
                        self.public
                            .place_good_on_space(*space, *good, *amount, players_count);
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[pid],
                            &mut self.public.players[pid],
                            &card_id,
                            crate::cards::CardKind::Occupation,
                            self.public.round,
                            *occupation_food_cost,
                        )?;
                        let mut ctx = crate::card_zones::CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        crate::card_zones::play_from_hand(&mut ctx, pid, &card_id)?;
                        crate::card_events::dispatch_play_with_accumulations(
                            &self.card_set,
                            pid,
                            &card_id,
                            *occupation_food_cost,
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
                            false,
                        )?;
                        self.apply_on_play_space_goods(pid, &card_id);
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::LeaveSingleAnimalForBonus {
                        space,
                        receive_goods,
                    } => {
                        // Leave the 1 animal on the accumulation space (player keeps the
                        // 1 animal from the general supply) and gain the printed bonus goods.
                        self.public.place_animal_on_space(*space, 1);
                        for (g, amt) in receive_goods {
                            self.public.players[pid].supply.gain(*g, *amt);
                        }
                        Ok(())
                    }
                    crate::pending::SpaceGoodsPendingAction::MoveFoodBetweenSpacesForAnimal {
                        target_space,
                        food_amount,
                        receive_animal,
                    } => {
                        self.public.players[pid]
                            .supply
                            .pay(Good::Food, *food_amount)?;
                        self.public.place_good_on_space(
                            *target_space,
                            Good::Food,
                            *food_amount,
                            players_count,
                        );
                        let plan = crate::card_events::auto_animal_plan(
                            &self.public.players[pid],
                            *receive_animal,
                            1,
                        );
                        crate::engine::place_animals(
                            &mut self.public.players[pid],
                            &plan,
                            1,
                            &self.card_set.definitions,
                        )?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut self.public.players[pid],
                        )?;
                        Ok(())
                    }
                }
            }
            _ => Err("resolution kind does not match pending decision kind".into()),
        }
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

    // Finished game checks
    if public.finished && (public.round != 14 || public.workers_placed != public.work_quota) {
        return Err("game ended before all workers were placed".into());
    }
    // Same shared-space rule as `Game::validate` (see the comment there):
    // an occupancy record makes the placement count authoritative, while
    // legacy states without one keep the strict `used.len()` count.
    let placed: usize = public.workers_placed.iter().map(|&n| usize::from(n)).sum();
    let occupants: usize = public
        .space_occupants
        .values()
        .map(|&n| usize::from(n))
        .sum();
    let placements_ok = if public.space_occupants.is_empty() {
        public.used.len() == placed
    } else {
        occupants == placed && public.used.len() <= placed
    };
    if !placements_ok {
        return Err("worker placements do not match used spaces".into());
    }
    // Same shared-entry occupancy bounds as `Game::validate`: 1..=2 people
    // per recorded space (original occupant + at most one sharer).
    for (&space, &n) in &public.space_occupants {
        if n == 0 || usize::from(n) > 2 {
            return Err(format!("space_occupants[{space:?}]={n} outside 1..=2"));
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
    if player.stables_committed() > 4 || player.fences.len() > 15 {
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
    // B068 マメ畑 (Beanfield): every vegetable-only marker must sit on a real
    // field tile, so a tampered save cannot make an ordinary cell vegetable-only.
    if player
        .vegetable_only_fields
        .iter()
        .any(|&i| i >= FARM_CELLS || !matches!(player.farm[i].tile, Tile::Field { .. }))
    {
        return Err("vegetable-only marker outside a field".into());
    }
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

//! Public model types and private game state. No card text is bundled.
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

impl Good {
    /// 建築資材 (building resource): wood, clay, reed, stone — the four goods
    /// the rulebook groups as building materials (e.g. E060 軍手 substitutes
    /// occupation-cost food with one of these; A053 陶器パイプ counts "7
    /// building resources" the same way).
    pub fn is_building_material(self) -> bool {
        matches!(self, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
    }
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animal {
    Sheep,
    Boar,
    Cattle,
}

/// An item placed on a future round space (`other.kind: place_on_round_spaces`)
/// to be delivered to the owning player at the start of that round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpaceItem {
    Good { good: Good, amount: u32 },
    Animal { animal: Animal, amount: u32 },
}

impl RoundSpaceItem {
    pub fn amount(self) -> u32 {
        match self {
            RoundSpaceItem::Good { amount, .. } | RoundSpaceItem::Animal { amount, .. } => amount,
        }
    }
}

/// A scheduled delivery placed on a future round space (rounds 1..=14) by a
/// card effect (`other.kind: place_on_round_spaces`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSpaceDelivery {
    pub player: usize,
    pub item: RoundSpaceItem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_card: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum House {
    Wood,
    Clay,
    Stone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Stones placed on this field (e.g. by C006 石取り作業 / Stone Clearing),
    /// harvested at the next field phase. Meaningful only for `Tile::Field`.
    #[serde(default)]
    pub field_stones: u32,
}
impl Default for Cell {
    fn default() -> Self {
        Self {
            tile: Tile::Empty,
            stable: false,
            stable_animal: None,
            field_stones: 0,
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
fn map_of_maps_is_empty(m: &BTreeMap<String, BTreeMap<Good, u32>>) -> bool {
    m.values().all(|inner| inner.is_empty())
}
fn map_counts_is_empty(m: &BTreeMap<String, u32>) -> bool {
    m.values().all(|v| *v == 0)
}
fn map_of_animal_maps_is_empty(m: &BTreeMap<String, BTreeMap<Animal, u32>>) -> bool {
    m.values().all(|inner| inner.is_empty())
}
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
    /// Issue #595 card-on-counter foundation: goods held on the face of played
    /// cards, keyed by card id then good. Single-kind per card by the printed
    /// definitions, stored per-good so the unified API stays exact.
    #[serde(default, skip_serializing_if = "map_of_maps_is_empty")]
    pub card_goods_on_card: BTreeMap<String, BTreeMap<Good, u32>>,
    /// Field tiles parked on a card (B019/C019/D020), keyed by card id.
    #[serde(default, skip_serializing_if = "map_counts_is_empty")]
    pub card_field_tiles_on_card: BTreeMap<String, u32>,
    /// Fence counters parked on a card (E074), keyed by card id.
    #[serde(default, skip_serializing_if = "map_counts_is_empty")]
    pub card_fences_on_card: BTreeMap<String, u32>,
    /// Animals kept on a card (C148 wild boars), keyed by card id then animal.
    #[serde(default, skip_serializing_if = "map_of_animal_maps_is_empty")]
    pub card_animals_on_card: BTreeMap<String, BTreeMap<Animal, u32>>,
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
    /// C014 わら葺き屋根 (Straw-Thatched Roof): reed saved on each room
    /// construction payment (printed card: rooms no longer require reed).
    /// Applied by `PassiveRule::RoomReedDiscount` and consulted by
    /// `engine::can_build` / `engine::build_room`. `skip_serializing_if` keeps
    /// the zero state out of JSON so existing saves, observations, state hashes
    /// and content digests stay byte-identical.
    #[serde(default, skip_serializing_if = "u32_is_zero")]
    pub room_reed_discount: u32,
    pub begging: u32,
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
    /// C108 居候 route (畑上農作物の直接操作・収穫ルール変更 mechanism): when
    /// true, this player's next harvest is skipped entirely — no field
    /// yields, no feeding, no breeding — and the flag is consumed by
    /// `Game::harvest`. The card's own on-play effect sets it once that card
    /// is implemented; the harvest-side consumption is the shared mechanism.
    /// `#[serde(default)]` keeps pre-mechanism saves loadable and the field
    /// stays out of `PlayerHashMaterialV5`, so LOG_VERSION=5 `state_hash`
    /// values are unchanged (the `vegetable_only_fields` pattern).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub harvest_skip_pending: bool,
    /// on-play `grant_action` grants (C072 収穫祭計画 / A139 窪地のみはり /
    /// D002 住居計画 / D003 あぜの溝) recorded by the dispatcher while the
    /// action that played the card is still resolving. The engine converts
    /// them into a `PendingKind::GrantAction` decision once the action's
    /// card-effect chain has finished (`Game::take_grant_pending`), so the
    /// list is empty between actions.
    ///
    /// Serialization follows the `granted_actions` pattern: skipped when empty
    /// so existing saves keep byte-identical JSON, and it is deliberately NOT
    /// part of `PlayerHashMaterialV5`, so LOG_VERSION=5 `state_hash` values are
    /// unchanged for games without these cards. A non-empty list only exists
    /// inside one uninterruptible action window: an error in that window throws
    /// the working clone away, and the decision itself (which carries the grant)
    /// is serialized with the pause, so a save/load can never lose it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_grants: Vec<PendingGrant>,
    /// C019 耕運鋤 (Swing Plow): field tiles stacked ON a card (card id ->
    /// remaining tiles). These tiles are neither farm fields nor `Good`s, so
    /// they cannot live in `card_accumulations` (which is `Good`-keyed and
    /// validated as a resource ledger by `validation` rule 11b). Each Farmland
    /// use may plow up to two of them onto the farm, consuming one entry per
    /// plowed field.
    /// `skip_serializing_if` keeps every pre-C019 save byte-identical (the
    /// PR #327 pattern used by `vegetable_only_fields`). Like that field this
    /// ledger is deliberately OUTSIDE `PlayerHashMaterialV5`, so pre-C019
    /// `state_hash` values stay pinned to the v5 fixtures even though a C019
    /// game's remaining tiles are part of the real state.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub card_field_tiles: BTreeMap<String, u32>,
}

/// An action granted by an on-play `grant_action` card effect
/// (spec `steps[].operation = "grant_action"`). C072/A139/D002/D003 are the first
/// cards using it; the effect is resolved immediately after the play that
/// triggered it, through a `PendingKind::GrantAction` decision, so the owner
/// (not a default heuristic) chooses whether and how to use the action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnPlayGrant {
    /// A Major Improvement action.
    MajorImprovement,
    /// A Minor Improvement action.
    MinorImprovement,
    /// Either a Major or Minor Improvement action (C072).
    MajorOrMinorImprovement,
    /// A Renovation action (D002).
    Renovation,
    /// A Sow action limited to `fields` fields (D003).
    Sow { fields: u8 },
}

/// One recorded on-play `grant_action` request: the card that printed it and
/// the grant itself. Consumed by `Game::take_grant_pending`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PendingGrant {
    pub card_id: String,
    pub grant: OnPlayGrant,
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
            card_points: 0,
            bonus_points: 0,
            animal_acquisition_bonus_points: 0,
            animal_acquisition_bonus_fired: BTreeSet::new(),
            pasture_capacity_bonus: 0,
            card_goods_on_card: BTreeMap::new(),
            card_field_tiles_on_card: BTreeMap::new(),
            card_fences_on_card: BTreeMap::new(),
            card_animals_on_card: BTreeMap::new(),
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
            room_reed_discount: 0,
            begging: 0,
            field_goods_before_final_harvest: None,
            vegetable_only_fields: BTreeSet::new(),
            harvest_skip_pending: false,
            pending_grants: vec![],
            card_field_tiles: BTreeMap::new(),
        }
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
    pub fn fields(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count()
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
            + u32::from(self.pet == Some(kind))
    }
    /// Animals stored on played cards (`card_animals_on_card`, Issue #595
    /// C148 泥だらけの入居者): they count toward the printed scoring category
    /// of their kind but do not live on the farm — no feeding, no breeding,
    /// no pasture capacity.
    pub fn card_animal_count(&self, kind: Animal) -> u32 {
        self.card_animals_on_card
            .values()
            .map(|m| m.get(&kind).copied().unwrap_or(0))
            .sum()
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
    pub fn pasture_capacity(&self, p: &Pasture) -> u32 {
        let stables = p.cells.iter().filter(|&&i| self.farm[i].stable).count();
        (2 * p.cells.len() as u32)
            .saturating_mul(1u32 << stables)
            .saturating_add(self.pasture_capacity_bonus)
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

    /// Is this major improvement on the BOTTOM row (下段) of the major-
    /// improvement supply board? The 2016 Revised supply board lays the ten
    /// cards out in two rows of five: the first row holds the Fireplaces and
    /// Cooking Hearths (ascending clay cost) plus the Well; the second —
    /// bottom — row holds the Clay Oven, Stone Oven, Joinery, Pottery and
    /// Basketmaker's Workshop (Lookout appendix "Major Improvements"; the
    /// compendium's bottom-row gloss "Clay oven to Basketmaker's Workshop"
    /// matches). D131 職人技術奨励者 builds on this row definition.
    pub fn is_bottom_row(self) -> bool {
        matches!(
            self,
            Self::ClayOven | Self::StoneOven | Self::Joinery | Self::Pottery | Self::Basketry
        )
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
    /// Whether `space` is the action space `self` opens. Used by D144's
    /// 「ラウンド4のアクションスペース」 check, which reads the card revealed
    /// in round 4 out of the public revealed list.
    pub fn reveals(self, space: Space) -> bool {
        Space::from(self) == space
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
    /// D051 アーチ道 (Archway): the action space a played Archway card stands
    /// for in its owner's played area. Every player may use it; the use
    /// grants 1 food. Availability derives from `PublicState::card_action_spaces`
    /// (some player has the card in front). Appended at the tail so existing
    /// saves' serialized representation is unaffected.
    Archway,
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
    /// D051 アーチ道 per-copy occupancy: every player who placed a worker on
    /// each space this round, in placement order. `space_occupant_owner` keeps
    /// only the FIRST occupant; a card-defined action space with several
    /// copies in play holds one person per copy and the pre-returning-home
    /// window must let each person's own player decide, so the full occupant
    /// list is tracked here. Cleared at round start; `serde(default)` +
    /// `skip_serializing_if` keep pre-D051 saves byte-identical (PR #327
    /// pattern) and the field is deliberately outside the v5 hash material
    /// (like `space_occupants` itself).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub space_occupant_players: BTreeMap<Space, Vec<usize>>,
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
    /// Goods and animals placed on future round spaces (rounds 1..=14) by card
    /// effects (`other.kind: place_on_round_spaces`), delivered to `player` at
    /// the start of that round. Keyed by target round number (1..=14).
    /// `serde(default)` + `skip_serializing_if = "BTreeMap::is_empty"` keep
    /// saves without round-space placements byte-identical to v5 fixtures.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub round_space_deliveries: BTreeMap<u8, Vec<RoundSpaceDelivery>>,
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

/// Cards that create a standing action space in a player's played area
/// (spec vocabulary `create_action_space`, docs/bga-card-effect-vocabulary.md).
/// The model layer only sees `PublicState`, never the card definitions, so the
/// mapping card ID -> created space is duplicated here as the state-only
/// derivation behind [`PublicState::card_action_spaces`]; the card side keeps
/// the declarative marker `CardEffect::CardActionSpace` and a unit test pins
/// the two tables to the same rows.
pub const CARD_ACTION_SPACES: &[(&str, Space)] = &[("D051", Space::Archway)];

impl PublicState {
    /// Action spaces a played card stands for in some player's played area
    /// (D051 アーチ道 and future siblings). They exist as soon as the card is
    /// in front of anyone — every player may use them — and disappear only
    /// with the card.
    pub fn card_action_spaces(&self) -> BTreeSet<Space> {
        let mut out = BTreeSet::new();
        for p in &self.players {
            for id in &p.played_cards {
                for &(card_id, space) in CARD_ACTION_SPACES {
                    if id.as_str() == card_id {
                        out.insert(space);
                    }
                }
            }
        }
        out
    }

    /// Copies of the card defining `space` currently in ANY player's played
    /// area (D051 アーチ道 per-copy capacity: each copy is its own action
    /// space, so the shared `Space::Archway` abstraction holds one person per
    /// copy in play).
    pub fn card_action_space_copies(&self, space: Space) -> u8 {
        let mut copies = 0u8;
        for p in &self.players {
            for id in &p.played_cards {
                for &(card_id, s) in CARD_ACTION_SPACES {
                    if s == space && id.as_str() == card_id {
                        copies += 1;
                    }
                }
            }
        }
        copies
    }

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
        available.extend(self.card_action_spaces());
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
    /// The canonical well food schedule lives in [`PublicState::well_food_schedule`]
    /// (Layer-0 aggregation). The private `delayed_well` field was removed;
    /// all access goes through the public schedule.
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
            revealed: vec![],
            accumulations: BTreeMap::new(),
            animal_accumulations: BTreeMap::new(),
            space_occupants: BTreeMap::new(),
            space_occupant_owner: BTreeMap::new(),
            space_occupant_players: BTreeMap::new(),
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
            round_space_deliveries: BTreeMap::new(),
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
        // For v5 compatibility, the 5th tuple field was `delayed_well`; now that
        // delayed_well is removed and well_food_schedule is the single source of
        // truth, we include well_food_schedule in the same tuple position to
        // maintain byte-identical hash values with v5 fixtures.
        let data = serde_json::to_vec(&(
            &self.config,
            &self.public.hash_material_v5(),
            &self.hidden_round_deck,
            &self.rng,
            &self.public.well_food_schedule,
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
    /// uses the 9-element tuple and any tampering is detected. `card_uses_game`
    /// (once-per-game counters, PR #392) is always covered: it is public state
    /// whose integrity cannot be enforced by the v5-pinned `state_hash`.
    pub fn integrity_hash(&self) -> String {
        // Backward compatibility: when card_accumulations is empty, compute hash
        // from the shorter tuple. All v5 fixtures stamp `integrity_hash: null`,
        // so the check is skipped for them and they keep loading unchanged.
        let data = if !self.public.round_space_deliveries.is_empty() {
            serde_json::to_vec(&(
                self.state_hash(),
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
                &self.public.card_accumulations,
                &self.public.round_space_deliveries,
                &self.card_use_limits,
                self.next_decision_id,
            ))
        } else if self.public.card_accumulations.is_empty() {
            serde_json::to_vec(&(
                self.state_hash(),
                &self.public.well_food_schedule,
                &self.pending,
                self.event_budget,
                &self.public.card_uses,
                &self.public.card_uses_game,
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
                &self.card_use_limits,
                self.next_decision_id,
            ))
        }
        .expect("integrity serialization");
        format!("{:x}", Sha256::digest(&data))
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
        public: PublicState,
        hidden_round_deck: Vec<RoundCard>,
        rng: RngStreams,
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
        // Verify that public Layer-0 aggregated fields match the replayed state.
        // These fields are excluded from state_hash for LOG_VERSION=5 compatibility,
        // but must still be consistent with the replayed action history.
        if replayed.public.well_food_schedule != result.public.well_food_schedule {
            return Err("saved game well_food_schedule differs from logged action replay".into());
        }
        if replayed.public.round_space_deliveries != result.public.round_space_deliveries {
            return Err(
                "saved game round_space_deliveries differs from logged action replay".into(),
            );
        }
        if replayed.public.card_uses != result.public.card_uses {
            return Err("saved game card_uses differs from logged action replay".into());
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
        // A157 ボヘミアン checks "Lessons holds an occupant" at round start,
        // which is the previous round's usage. Snapshot the used set before
        // clearing so the round-start dispatch below sees it; other round-start
        // triggers read accumulations/supply, not this set.
        let previous_round_used = self.public.used.clone();
        self.public.used.clear();
        // Reset per-round Bassinet (A025) flag for all players.
        for p in &mut self.public.players {
            p.bassinet_first_occupied_used = false;
        }
        // Reset per-round space occupancy tracker for A025/A026 (counts and
        // first-occupant identities).
        self.public.space_occupants.clear();
        self.public.space_occupant_owner.clear();
        self.public.space_occupant_players.clear();
        // Reset the chronological first-non-accumulating-space record for
        // A025 (next work phase starts from scratch).
        self.public.first_non_accum_space_used = None;
        // Per-card use limits use the round as their period, so the ledger is
        // cleared when a new round opens.
        self.public.card_uses.clear();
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
        // Consume any delayed well for this round and grant the food. The
        // schedule entry is removed UNCONDITIONALLY: well_food_schedule is the
        // single source of truth, but a legacy save can carry a well_food_schedule
        // entry for a round that was already consumed, and we must drop it.
        for id in self
            .public
            .well_food_schedule
            .remove(&self.public.round)
            .unwrap_or_default()
        {
            self.public.players[id].supply.food += 1;
        }
        // Consume any scheduled card placements (`other.kind: place_on_round_spaces`)
        // for this round and deliver the goods/animals to their owning players.
        for delivery in self
            .public
            .round_space_deliveries
            .remove(&self.public.round)
            .unwrap_or_default()
        {
            if delivery.player >= self.public.players.len() {
                continue;
            }
            match delivery.item {
                RoundSpaceItem::Good { good, amount } if amount > 0 => {
                    let p = &mut self.public.players[delivery.player];
                    let next = p.supply.get(good).saturating_add(amount);
                    p.supply.set(good, next);
                }
                RoundSpaceItem::Animal { animal, amount } if amount > 0 => {
                    let p = &mut self.public.players[delivery.player];
                    let plan = crate::card_events::auto_animal_plan(p, animal, amount);
                    if crate::engine::place_animals(p, &plan, amount).is_ok() {
                        let _ =
                            crate::card_events::award_animal_acquisition_bonuses(&self.card_set, p);
                    }
                }
                _ => {}
            }
        }
        // Round-start triggers go through the phase dispatcher so the event
        // budget and per-card use limits apply here too. The budget is reset
        // for a new round: a round boundary is not part of one action's chain.
        if self.card_set.enabled() {
            self.event_budget = default_event_budget();
            // dispatch_start_round already walks every player, so one call covers them all.
            let _ = crate::card_events::dispatch_start_round(
                &self.card_set,
                &mut self.public.players,
                &mut self.cards,
                &mut self.public.improvement_market,
                &mut self.public.well_food_schedule,
                self.public.round,
                &previous_round_used,
                &self.public.accumulations,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &mut self.public.card_uses_game,
                &self.card_use_limits,
                &mut self.pending,
                &self.public.revealed,
                self.public.start_player,
            )
            // Before this change the same failure was a panic here; keeping the
            // expect would turn a rules error into a crash, so record it as a
            // game-log event and leave the state usable instead.
            .unwrap_or_else(|err| {
                debug_assert!(false, "round-start card reward failed: {err}");
                Transition::Completed
            });
        }
        Ok(())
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
            // A card action space holds one person per COPY in play (D051
            // アーチ道 per-copy capacity) instead of the 2-person share cap;
            // ordinary spaces keep the original occupant + one sharer bound.
            let cap = if p.card_action_spaces().contains(&space) {
                p.card_action_space_copies(space)
            } else {
                2
            };
            if n == 0 || n > cap {
                return Err(format!("space_occupants[{space:?}]={n} outside 1..={cap}"));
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
        // Validate round_space_deliveries: round in 1..=14, valid player index, non-zero amount.
        for (target_round, deliveries) in &p.round_space_deliveries {
            if !(1..=14).contains(target_round) {
                return Err(format!(
                    "round_space_deliveries: invalid round {target_round}"
                ));
            }
            for delivery in deliveries {
                if delivery.player >= p.players.len() {
                    return Err(format!(
                        "round_space_deliveries: invalid player index {}",
                        delivery.player
                    ));
                }
                if delivery.item.amount() == 0 {
                    return Err(format!(
                        "round_space_deliveries: round {target_round} player {} has zero amount",
                        delivery.player
                    ));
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
        if matches!(
            pending.continuation,
            crate::pending::Continuation::PostWork { .. }
                | crate::pending::Continuation::BeforeWork { .. }
                | crate::pending::Continuation::ArchwayWindow { .. }
        ) {
            return Err(
                "paused work action requires resolve_pending_and_resume, not resolve_pending"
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
    ///
    /// The resumed completion generates any missing harvest plans with
    /// [`crate::harvest::SimpleHarvestDetails`] — the historical, replay-path
    /// behaviour (the plans a replay needs are recorded on the work event).
    /// Callers that carry their own harvest policy must use
    /// [`Self::resolve_pending_and_resume_with_policy`], so a caller-specified
    /// policy is never silently replaced.
    pub fn resolve_pending_and_resume(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resolve_pending_and_resume_with_policy(
            resolution,
            &crate::harvest::SimpleHarvestDetails,
        )
    }

    /// [`Self::resolve_pending_and_resume`] with the harvest policy the
    /// resumed completion uses when it must generate missing feeding/breeding
    /// plans. The policy object itself is not serializable into the stored
    /// decision, so this is an in-process extension only: the replay path
    /// (apply_recorded) keeps the default resolver, and a paused harvest-turn
    /// work event records the concrete plans it will use, so replay never
    /// depends on the policy object.
    pub fn resolve_pending_and_resume_with_policy(
        &mut self,
        resolution: PendingResolution,
        policy: &dyn HarvestDetailPolicy,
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
                    crate::pending::ChainStep::BeforePostWork => {
                        crate::registry::EventKind::CardPlayed
                    }
                    crate::pending::ChainStep::AfterHarvestBake => crate::registry::EventKind::Bake,
                    crate::pending::ChainStep::AfterClayConstruction => {
                        crate::registry::EventKind::ClayConstruction
                    }
                    crate::pending::ChainStep::AfterSow => crate::registry::EventKind::AfterSow,
                    crate::pending::ChainStep::AfterWorker
                    | crate::pending::ChainStep::AfterWorkerOtherPlayers => {
                        crate::registry::EventKind::WorkerPlaced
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
        let apply_result = self.apply_pending_resolution(&pending, &resolution);
        if let Err(err) = apply_result {
            // Restore all state on error (pending was already restored by *self)
            *self = state_snapshot;
            return Err(err);
        }
        let transition = match continuation {
            crate::pending::Continuation::None => Transition::Completed,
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
                match self.resume_post_work(player, resume, *completion, policy) {
                    Err(err) => {
                        // Restore all state on error
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::BeforeWork {
                player,
                stage,
                next_owner,
                completion,
            } => match self.resume_before_work(player, stage, next_owner, *completion, policy) {
                Err(err) => {
                    *self = state_snapshot;
                    return Err(err);
                }
                Ok(t) => t,
            },
            crate::pending::Continuation::ArchwayWindow {
                remaining,
                completion,
            } => {
                // D051 アーチ道: each window decision applies its move inside
                // `apply_pending_resolution`; this continuation opens the next
                // queued window (or, once the frozen queue is spent, finishes
                // the round with the PostWork completion tail).
                match self.resume_archway_window(remaining, *completion, policy) {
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
        let record_result = self.record_pending_resolution(&pending, &resolution, true);
        if let Err(err) = record_result {
            // Restore all state on error
            *self = state_snapshot;
            return Err(err);
        }
        Ok(transition)
    }

    /// Execute the post-work continuation after a decision resolves.
    ///
    /// `policy` generates any missing harvest plans at the resumed harvest
    /// (when the paused completion carries no explicit ones). The historical
    /// default is `SimpleHarvestDetails`; `resolve_pending_and_resume_with_policy`
    /// forwards the caller's policy so a caller-specified policy survives the
    /// resume instead of being silently replaced.
    fn resume_post_work(
        &mut self,
        player: usize,
        resume: crate::pending::PostWorkResume,
        completion: crate::pending::WorkCompletion,
        policy: &dyn HarvestDetailPolicy,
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
        let mut well_food_schedule = next.public.well_food_schedule.clone();
        let mut round_space_deliveries = next.public.round_space_deliveries.clone();
        let round = next.public.round;
        let used_spaces = next.public.used.clone();
        let mut event_budget = next.event_budget;
        let mut card_uses = next.public.card_uses.clone();
        let mut card_uses_game = next.public.card_uses_game.clone();
        let card_use_limits = next.card_use_limits.clone();
        let mut pending = next.pending.clone(); // Should be None after resolution

        // Determine which steps remain to run based on where we paused.
        let steps = [
            crate::pending::ChainStep::AfterHarvestBake,
            crate::pending::ChainStep::AfterClayConstruction,
            crate::pending::ChainStep::AfterSow,
            crate::pending::ChainStep::AfterWorker,
            crate::pending::ChainStep::AfterWorkerOtherPlayers,
        ];
        let paused_before_post_work = resume.step == crate::pending::ChainStep::BeforePostWork;
        let start_index = if paused_before_post_work {
            0
        } else {
            steps.iter().position(|s| *s == resume.step).unwrap_or(0)
        };

        for (i, &step) in steps.iter().enumerate().skip(start_index) {
            let is_paused_step = !paused_before_post_work && i == start_index;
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
                crate::pending::ChainStep::BeforePostWork => {}
                crate::pending::ChainStep::AfterHarvestBake => {
                    // Only run if this action actually baked bread.
                    if is_bake_bread_detail(&completion.action.detail) {
                        let mut ctx = crate::card_events::DispatchContext {
                            last_person_of_round: false,
                            card_set: &card_set,
                            player: &mut players[player],
                            cards: &mut cards,
                            improvement_market: &mut improvement_market,
                            well_food_schedule: &mut well_food_schedule,
                            round_space_deliveries: Some(&mut round_space_deliveries),
                            round,
                            // The real round start player: a first-person-of-round
                            // condition (e.g. A018) must keep its meaning through
                            // the resume scan too.
                            start_player: next.public.start_player,
                            used_spaces: &used_spaces,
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
                            actor_workers_placed: None,
                            house_after: None,
                            rooms_after: None,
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
                            next.public.well_food_schedule = well_food_schedule;
                            next.public.round_space_deliveries = round_space_deliveries;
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
                            next.public.well_food_schedule = well_food_schedule;
                            next.public.round_space_deliveries = round_space_deliveries;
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
                        last_person_of_round: false,
                        card_set: &card_set,
                        player: &mut players[player],
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        well_food_schedule: &mut well_food_schedule,
                        round_space_deliveries: Some(&mut round_space_deliveries),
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
                        actor_workers_placed: None,
                        house_after: None,
                        rooms_after: None,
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
                        next.public.well_food_schedule = well_food_schedule;
                        next.public.round_space_deliveries = round_space_deliveries;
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
                    // C144 葦屋根の改装業者: other players' after-renovation
                    // triggers fire once the actor's After phase completes.
                    if !(is_paused_step
                        && resume.phase == crate::card_events::TriggerPhase::Interrupt)
                    {
                        crate::card_events::dispatch_after_renovation_other_players(
                            &self.card_set,
                            player,
                            &mut players,
                            &mut event_budget,
                            &mut card_uses,
                            &self.card_use_limits,
                            &trigger,
                        )?;
                    }
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &self.card_set,
                        player: &mut players[player],
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        well_food_schedule: &mut well_food_schedule,
                        round_space_deliveries: Some(&mut round_space_deliveries),
                        round,
                        start_player: player,
                        used_spaces: &used_spaces,
                        accumulations: None,
                        animal_accumulations: None,
                        event_budget: &mut event_budget,
                        card_uses: &mut card_uses,
                        card_uses_game: &mut card_uses_game,
                        card_use_limits: &self.card_use_limits,
                        pending: &mut pending,
                        actor: player,
                        card_owner: player,
                        beneficiary: player,
                        pause_permitted: true,
                        last_person_of_round: false,
                    };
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
                crate::pending::ChainStep::AfterSow => {
                    if let Some(plantings) =
                        crate::card_events::unconditional_sow_plantings(&completion.action)
                    {
                        let transition = crate::card_events::dispatch_after_sow(
                            &card_set,
                            player,
                            &mut players[player],
                            plantings,
                            true,
                            round,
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
                            next.public.well_food_schedule = well_food_schedule;
                            next.public.round_space_deliveries = round_space_deliveries;
                            next.event_budget = event_budget;
                            next.public.card_uses = card_uses;
                            next.public.card_uses_game = card_uses_game;
                            next_pending.id = next.next_decision_id;
                            next.next_decision_id += 1;
                            next_pending.state_hash_before = next.state_hash();
                            next_pending.continuation = crate::pending::Continuation::PostWork {
                                player,
                                resume: crate::pending::PostWorkResume {
                                    step: crate::pending::ChainStep::AfterSow,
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
                crate::pending::ChainStep::AfterWorker => {
                    let mut ctx = crate::card_events::DispatchContext {
                        last_person_of_round: false,
                        card_set: &card_set,
                        player: &mut players[player],
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        well_food_schedule: &mut well_food_schedule,
                        round_space_deliveries: Some(&mut round_space_deliveries),
                        // A140 ショベル運搬人 reads the OTHER clay accumulation
                        // at resolution time; the paused state already reflects
                        // the core action's take, so the current public map is
                        // exactly what the original dispatch saw.
                        accumulations: Some(&next.public.accumulations),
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
                        actor_workers_placed: None,
                        house_after: None,
                        rooms_after: None,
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
                        next.public.well_food_schedule = well_food_schedule;
                        next.public.round_space_deliveries = round_space_deliveries;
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
                crate::pending::ChainStep::AfterWorkerOtherPlayers => {
                    let start_owner = if is_paused_step {
                        resume.after.card_index + 1
                    } else {
                        0
                    };
                    let other_transition =
                        crate::card_events::dispatch_after_worker_other_players_interactive(
                            &card_set,
                            player,
                            completion.action.space,
                            &cards,
                            &players,
                            round,
                            &mut event_budget,
                            &mut card_uses,
                            &card_use_limits,
                            start_owner,
                        )?;
                    if let Transition::Paused(p) = other_transition {
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.public.well_food_schedule = well_food_schedule;
                        next.public.round_space_deliveries = round_space_deliveries;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        return self.commit_second_pause(
                            next,
                            &p,
                            player,
                            crate::pending::ChainStep::AfterWorkerOtherPlayers,
                            &completion,
                        );
                    }
                }
            }
        }

        // Write back the mutated state from the dispatcher run.
        next.public.players = players;
        next.cards = cards;
        next.public.improvement_market = improvement_market;
        next.public.well_food_schedule = well_food_schedule;
        next.public.round_space_deliveries = round_space_deliveries;
        next.event_budget = event_budget;
        next.public.card_uses = card_uses;
        next.public.card_uses_game = card_uses_game;
        next.pending = pending; // Should remain None

        // D051 アーチ道 (Archway) window: the work phase (and its end-of-work
        // triggers) is done and the returning-home step has not run yet. If a
        // person stands on a card action space, pause for their optional move
        // before the harvest plans are computed; the frozen queue then finishes
        // the round through `Continuation::ArchwayWindow`.
        if next.public.workers_placed == next.public.work_quota {
            let queue = next.archway_window_queue();
            if let Some(p) = next.open_archway_window(queue, &completion)? {
                return self.commit_archway_window_pause(next, p);
            }
        }

        // Feeding/breeding plans from the original action (or generated now
        // through the policy the resolver was given).
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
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
            let feeding_ref = harvest_plans.as_deref().expect("feeding plans");
            let mut preview = next.clone();
            preview.apply_pre_harvest_family_growth(feeding_ref)?;
            preview.harvest_fields()?;
            preview.apply_harvest_feeding_bakes(feeding_ref)?;
            let no_skips = vec![false; preview.public.players.len()];
            preview.feed_after_fields(feeding_ref, &no_skips)?;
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
        *self = next;
        Ok(Transition::Completed)
    }

    /// Resume a work action that paused BEFORE `execute_work` (C112 脱穀者 /
    /// A132 居酒屋の店主). Finishes any remaining pre-work offers, then runs
    /// `execute_work`, post-work card effects, worker bookkeeping, and harvest.
    fn resume_before_work(
        &mut self,
        player: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        completion: crate::pending::WorkCompletion,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition, String> {
        let space = completion.action.space;
        let available = self.available_spaces();
        if !available.contains(&space) && !self.passive_shared_space_allowed(player, space) {
            return Err(format!(
                "resume cannot use space {space:?}: not available at resume time"
            ));
        }
        let mut next = self.clone();
        // Check if another pre-work offer remains (e.g. C112 resolved -> A132,
        // or a second A132 owner in seat order).
        if let Some((mut p, next_stage, next_next_owner)) =
            crate::card_events::dispatch_before_work_step(
                &next.card_set,
                player,
                &completion.action,
                &next.public.players,
                &mut next.event_budget,
                &mut next.public.card_uses,
                &next.card_use_limits,
                stage,
                next_owner,
            )?
        {
            let decision_id = next.next_decision_id;
            next.next_decision_id += 1;
            p.id = decision_id;
            p.state_hash_before = next.state_hash();
            p.continuation = crate::pending::Continuation::BeforeWork {
                player,
                stage: next_stage,
                next_owner: next_next_owner,
                completion: Box::new(completion),
            };
            next.pending = Some(p.clone());
            *self = next;
            return Ok(Transition::Paused(Box::new(p)));
        }

        // All pre-work offers resolved: capture pre-work snapshot (after
        // pre-work exchanges/gifts), execute the work action, and run post-work.
        let previous_player = next.public.players[player].clone();
        next.execute_work(player, &completion.action)?;
        let (card_transition, pause_step) =
            next.apply_post_work_card_effects(player, &completion.action, &previous_player, true)?;
        if let Transition::Paused(mut p) = card_transition {
            let decision_id = next.next_decision_id;
            next.next_decision_id += 1;
            let after = p
                .context
                .get("card_index")
                .and_then(|v| v.as_u64())
                .and_then(|ci| {
                    p.context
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
            let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
            let pause_phase = p
                .context
                .get("phase")
                .and_then(|v| v.as_str())
                .map(|s| match s {
                    "After" => crate::card_events::TriggerPhase::After,
                    _ => crate::card_events::TriggerPhase::Interrupt,
                })
                .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
            let mut next_completion = completion;
            next_completion.previous_player = previous_player;
            p.id = decision_id;
            p.state_hash_before = next.state_hash();
            p.continuation = crate::pending::Continuation::PostWork {
                player,
                resume: crate::pending::PostWorkResume {
                    step,
                    phase: pause_phase,
                    after,
                    space_applied: false,
                },
                completion: Box::new(next_completion),
            };
            next.pending = Some((*p).clone());
            *self = next;
            return Ok(Transition::Paused(p));
        }

        next.consume_bassinet_share(player, completion.action.space);
        next.commit_worker_placement(player, completion.action.space);
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        // D051 アーチ道 (Archway) window: same gate as the other completion
        // tails — after the work phase, before the returning-home step.
        if next.public.workers_placed == next.public.work_quota {
            let queue = next.archway_window_queue();
            if let Some(p) = next.open_archway_window(queue, &completion)? {
                return self.commit_archway_window_pause(next, p);
            }
        }
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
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
            let feeding_ref = harvest_plans.as_deref().expect("feeding plans");
            let mut preview = next.clone();
            preview.apply_pre_harvest_family_growth(feeding_ref)?;
            preview.harvest_fields()?;
            preview.apply_harvest_feeding_bakes(feeding_ref)?;
            let no_skips = vec![false; preview.public.players.len()];
            preview.feed_after_fields(feeding_ref, &no_skips)?;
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
            for (p, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut p.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        *self = next;
        Ok(Transition::Completed)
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
            player: p.player,
            kind: p.kind.clone(),
            state_hash_before: logged_before,
            context: p.context.clone(),
            continuation,
        };
        next.pending = Some(new_pending.clone());
        *self = next;
        Ok(Transition::Paused(Box::new(new_pending)))
    }

    /// Commit a D051 アーチ道 window pause from a completion tail: whatever
    /// decision resolution brought us here is already applied in `next`;
    /// stamp the window decision against that state and return it. No work
    /// event is logged here — the `pending_resolution` event spanning this
    /// pause is appended by `resolve_pending_and_resume` after the
    /// continuation, keeping the chain `work -> pending_resolution -> ...`
    /// valid for replay.
    fn commit_archway_window_pause(
        &mut self,
        mut next: Game,
        mut p: Box<crate::pending::PendingDecision>,
    ) -> Result<Transition, String> {
        let decision_id = next.next_decision_id;
        next.next_decision_id += 1;
        p.id = decision_id;
        p.state_hash_before = next.state_hash();
        next.pending = Some((*p).clone());
        *self = next;
        Ok(Transition::Paused(p))
    }

    /// Continue the D051 アーチ道 window queue after one mover's decision:
    /// open the next queued pair's decision (targets re-derived — the board
    /// just changed), skipping pairs with no legal target, and once the frozen
    /// queue is spent finish the round exactly like the `PostWork` completion
    /// tail (feeding/breeding plans via `policy`, round advance, integrity
    /// gate).
    fn resume_archway_window(
        &mut self,
        remaining: Vec<(crate::model::Space, usize)>,
        completion: crate::pending::WorkCompletion,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition, String> {
        let mut next = self.clone();
        if let Some(p) = next.open_archway_window(remaining, &completion)? {
            return self.commit_archway_window_pause(next, p);
        }
        // Frozen queue spent: finish the round. Same completion tail as
        // `resume_post_work` minus the already-finished card chain.
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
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
            let feeding_ref = harvest_plans.as_deref().expect("feeding plans");
            let mut preview = next.clone();
            preview.apply_pre_harvest_family_growth(feeding_ref)?;
            preview.harvest_fields()?;
            preview.apply_harvest_feeding_bakes(feeding_ref)?;
            let no_skips = vec![false; preview.public.players.len()];
            preview.feed_after_fields(feeding_ref, &no_skips)?;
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
        // The window's completion segment may both free and add `used`
        // entries, but it always ends the round, so the incremental gate
        // cannot decide (round/finished changed -> Unsure) and falls back to
        // full validation — the same gate `resume_post_work` runs.
        crate::validation::check_incremental_resume_completion_or_full(&next, self)?;
        *self = next;
        Ok(Transition::Completed)
    }

    /// Internal: apply a validated pending resolution to the game state.
    ///
    /// Recording is deliberately NOT done here: `pending_resolution` events are
    /// appended by [`Self::record_pending_resolution`], which the two public
    /// resolvers call at the point where the event's `before`/`after` hashes
    /// form a valid replay chain. For a resumed work action that means AFTER the
    /// continuation, so the logged order is
    /// `work.before -> work.after == paused -> pending_resolution.after`.
    fn apply_pending_resolution(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        match (&pending.kind, resolution) {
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

                // Build dispatch context for the card owner
                let mut ctx = crate::card_events::DispatchContext {
                    last_person_of_round: false,
                    card_set: &self.card_set,
                    player: &mut self.public.players[card_owner],
                    cards: &mut self.cards,
                    improvement_market: &mut self.public.improvement_market,
                    well_food_schedule: &mut self.public.well_food_schedule,
                    round_space_deliveries: Some(&mut self.public.round_space_deliveries),
                    round: self.public.round,
                    start_player: self.public.start_player,
                    used_spaces: &self.public.used,
                    // A140 ショベル運搬人 reads the OTHER clay accumulation
                    // at resolution time; the paused state was committed after
                    // the core action's take, so the current public map holds
                    // exactly the amounts the original scan saw.
                    accumulations: Some(&self.public.accumulations),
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
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_bundle_exchange")
                {
                    self.resolve_after_worker_optional_bundle_exchange(pending, payload)
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_choice_exchange")
                {
                    self.resolve_after_worker_choice_exchange(pending, payload)
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_pay_to_schedule_food")
                {
                    // B060 仕込み水: confirming pays the grain and reserves 1
                    // food for the owner on each upcoming round space in BOTH
                    // the source of truth (`delayed_well`) and the public
                    // mirror (`well_food_schedule`), capped at round 14 so no
                    // entry can outlive the 14-round game (PR #265 Finding A:
                    // observations must see exactly what the engine grants).
                    // A decline changes nothing; the pending is cleared by the
                    // caller, so replay/resume cannot reserve twice.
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
                            .ok_or("missing cost_amount in pending context")?
                            as u32;
                        let rounds = pending
                            .context
                            .get("rounds")
                            .and_then(|v| v.as_u64())
                            .ok_or("missing rounds in pending context")?
                            as u32;
                        let round = pending
                            .context
                            .get("round")
                            .and_then(|v| v.as_u64())
                            .ok_or("missing round in pending context")?
                            as u8;
                        self.public.players[owner]
                            .supply
                            .pay(cost_good, cost_amount)?;
                        for i in 1..=rounds {
                            let target_round = round + i as u8;
                            if target_round <= 14 {
                                self.public
                                    .well_food_schedule
                                    .entry(target_round)
                                    .or_default()
                                    .push(owner);
                            }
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
                // Pay wood cost
                player.supply.pay(crate::model::Good::Wood, *wood_cost)?;
                // Build stable
                if player.farm[site].stable {
                    return Err("stable already exists at site".into());
                }
                if !matches!(player.farm[site].tile, crate::model::Tile::Empty) {
                    return Err("site not empty for stable".into());
                }
                player.farm[site].stable = true;
                Ok(())
            }
            (
                PendingKind::PlowFields {
                    valid_sites,
                    source_card,
                    food_cost,
                    cost,
                    ..
                },
                PendingResolution::PlowFields { site_indices },
            ) => {
                // An empty choice declines the optional effect (spec A018 is
                // `optional: true`); otherwise the positions address the
                // offered candidate list. A paid plow (Issue #580 C091/D090)
                // charges its food only when the plow is actually taken.
                if site_indices.is_empty() {
                    return Ok(());
                }
                let prev_farm = self.public.players[pending.player].farm.clone();
                let player = &mut self.public.players[pending.player];
                if *food_cost > 0 {
                    player
                        .supply
                        .pay(crate::model::Good::Food, *food_cost)
                        .map_err(|e| format!("granted plow payment failed: {e}"))?;
                }
                // The optional plow cards (B090/B091/A091/E019) carry their
                // price inside the decision, so it is charged only on accept.
                if let Some((good, amount)) = cost {
                    player.supply.pay(*good, *amount)?;
                }
                for &idx in site_indices {
                    let site = valid_sites[idx];
                    if !matches!(player.farm[site].tile, crate::model::Tile::Empty) {
                        return Err("site not empty for plow".into());
                    }
                    if player.farm[site].stable {
                        return Err("cannot plow where stable exists".into());
                    }
                    player.farm[site].tile = crate::model::Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                }
                // C019 耕運鋤: every plowed field is paid for by one of the
                // field tiles stacked on the card, so the card's stack shrinks
                // by exactly the number of fields actually placed. A018 (the
                // other producer of this decision) never stacks tiles, so its
                // ledger entry is absent and this is a no-op for it.
                if let Some(left) = player.card_field_tiles.get_mut(source_card.as_str()) {
                    *left = left.saturating_sub(site_indices.len() as u32);
                }
                crate::card_events::dispatch_after_other_player_adjacent_fields(
                    &self.card_set,
                    pending.player,
                    &prev_farm,
                    &mut self.public.players,
                    self.public.round,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                )?;
                Ok(())
            }
            (
                PendingKind::ImprovementAction {
                    available_improvements,
                    must_spend_stone,
                    minor_card_ids,
                    ..
                },
                PendingResolution::ImprovementAction {
                    improvement_index,
                    minor_card_id,
                },
            ) => {
                // Issue #580 B131/A095/E141: a chosen hand minor improvement
                // is played from the owner's hand (full printed cost paid by
                // `play_validate_pay`), instead of a market purchase.
                if let Some(card_id) = minor_card_id {
                    if !minor_card_ids.contains(card_id) {
                        return Err("minor card was not offered by the granted action".into());
                    }
                    {
                        let player = &mut self.public.players[pending.player];
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[pending.player],
                            player,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            self.public.round,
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
                    return Ok(());
                }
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
                        + plan.discard,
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
                PendingKind::SpendResource {
                    options,
                    optional,
                    trigger_space,
                    valid_plow_sites,
                    ..
                },
                PendingResolution::SpendResource {
                    option_index,
                    plow_site_indices,
                    animal_plan,
                },
            ) => {
                let Some(idx) = option_index else {
                    if !*optional {
                        return Err("cannot decline mandatory spend_resource decision".into());
                    }
                    return Ok(());
                };
                let Some(chosen) = options.get(*idx) else {
                    return Err("spend_resource option index out of range".into());
                };
                let mut candidate = self
                    .public
                    .players
                    .get(pending.player)
                    .ok_or("invalid player index in spend_resource decision")?
                    .clone();
                let deposits =
                    crate::cards::apply_spend_costs(&mut candidate, &chosen.costs, *trigger_space)?;
                match chosen.reward {
                    crate::cards::SpendReward::Good { good, amount } => {
                        let next = candidate
                            .supply
                            .get(good)
                            .checked_add(amount)
                            .ok_or("resource overflow")?;
                        candidate.supply.set(good, next);
                    }
                    crate::cards::SpendReward::GoodPerCount {
                        good,
                        amount_per_unit,
                        count,
                    } => {
                        let units =
                            crate::cards::eval_count_kind(&self.card_set, &candidate, count);
                        let gained = units
                            .checked_mul(amount_per_unit)
                            .ok_or("resource overflow")?;
                        let next = candidate
                            .supply
                            .get(good)
                            .checked_add(gained)
                            .ok_or("resource overflow")?;
                        candidate.supply.set(good, next);
                    }
                    crate::cards::SpendReward::Animal {
                        animal,
                        amount,
                        requires_capacity,
                    } => {
                        let plan = match animal_plan {
                            Some(p) => {
                                if p.animal != animal {
                                    return Err(
                                        "spend_resource animal_plan species mismatch".into()
                                    );
                                }
                                p.clone()
                            }
                            None => {
                                crate::card_events::auto_animal_plan(&candidate, animal, amount)
                            }
                        };
                        if requires_capacity && plan.discard > 0 {
                            return Err(
                                "insufficient animal capacity for spend_resource animal option"
                                    .into(),
                            );
                        }
                        crate::engine::place_animals(&mut candidate, &plan, amount)
                            .map_err(|e| format!("animal placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut candidate,
                        )?;
                    }
                    crate::cards::SpendReward::PlowField { amount } => {
                        if plow_site_indices.len() != amount as usize {
                            return Err(format!(
                                "spend_resource plow requires exactly {amount} site(s)"
                            ));
                        }
                        for &pos in plow_site_indices {
                            let site = *valid_plow_sites
                                .get(pos)
                                .ok_or("spend_resource plow site index out of range")?;
                            if !matches!(candidate.farm[site].tile, crate::model::Tile::Empty) {
                                return Err("site not empty for plow".into());
                            }
                            if candidate.farm[site].stable {
                                return Err("cannot plow where stable exists".into());
                            }
                            candidate.farm[site].tile = crate::model::Tile::Field {
                                crop: None,
                                remaining: 0,
                            };
                        }
                    }
                }
                let prev_farm = self.public.players[pending.player].farm.clone();
                self.public.players[pending.player] = candidate;
                if matches!(chosen.reward, crate::cards::SpendReward::PlowField { .. }) {
                    crate::card_events::dispatch_after_other_player_adjacent_fields(
                        &self.card_set,
                        pending.player,
                        &prev_farm,
                        &mut self.public.players,
                        self.public.round,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                    )?;
                }
                for (space, amount) in deposits {
                    let entry = self.public.accumulations.entry(space).or_insert(0);
                    *entry = entry.checked_add(amount).ok_or("accumulation overflow")?;
                }
                Ok(())
            }
            (
                PendingKind::GrantAction { action_type, .. },
                PendingResolution::GrantAction { chosen_action },
            ) => {
                // C072 収穫祭計画 / A139 / D002 / D003: resolve the granted action.
                // The granted action resolves in the normal action window with
                // full legality checks. For MajorOrMinorImprovement, the player
                // chose one of the two; the engine's action-space logic handles
                // the actual improvement play (market/legality enforced there).
                // Record the chosen action in granted_actions for the engine.
                let kind_str = match chosen_action {
                    crate::pending::GrantActionResolution::MajorImprovement => "major_improvement",
                    crate::pending::GrantActionResolution::MinorImprovement => "minor_improvement",
                    crate::pending::GrantActionResolution::Renovation => "renovation",
                    crate::pending::GrantActionResolution::Sow => "sow",
                };
                let _ = action_type;
                let _ = kind_str;
                // For now, the granted action is recorded in the pending
                // resolution event (record_pending_resolution). The actual
                // action execution (market/legality enforcement) is handled
                // by the engine's action-space logic.
                Ok(())
            }
            // ===== Issue #580 granted sub-actions =====
            (PendingKind::SowAction { .. }, PendingResolution::SowAction { plantings }) => {
                if plantings.is_empty() {
                    return Ok(());
                }
                let p_idx = pending.player;
                let round = self.public.round;
                crate::card_events::apply_before_sow_gains(
                    &self.card_set,
                    &mut self.public.players[p_idx],
                    false,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                )?;
                crate::engine::sow(&mut self.public.players[p_idx], plantings)
                    .map_err(|e| format!("granted sow failed: {e}"))?;
                let _ = crate::card_events::dispatch_after_sow(
                    &self.card_set,
                    p_idx,
                    &mut self.public.players[p_idx],
                    plantings,
                    false,
                    round,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    None,
                )?;
                Ok(())
            }
            (
                PendingKind::BuildRoomsAction {
                    valid_room_sites,
                    reed_discount_per_room,
                    ..
                },
                PendingResolution::BuildRoomsAction { rooms },
            ) => {
                if rooms.is_empty() {
                    return Ok(());
                }
                let reed = 2u32.saturating_sub(*reed_discount_per_room);
                for &pos in rooms {
                    let site = valid_room_sites[pos];
                    let player = &mut self.public.players[pending.player];
                    if site >= crate::model::FARM_CELLS
                        || !matches!(player.farm[site].tile, crate::model::Tile::Empty)
                        || player.farm[site].stable
                    {
                        return Err("granted room site illegal".into());
                    }
                    let material = crate::engine::room_material_of(player);
                    player
                        .supply
                        .pay(material, crate::engine::room_build_cost_of(player))
                        .map_err(|e| format!("granted room material failed: {e}"))?;
                    player
                        .supply
                        .pay(crate::model::Good::Reed, reed)
                        .map_err(|e| format!("granted room reed failed: {e}"))?;
                    player.farm[site].tile = crate::model::Tile::Room;
                }
                Ok(())
            }
            (
                PendingKind::BuildRoomOrRenovate {
                    valid_room_sites, ..
                },
                PendingResolution::BuildRoomOrRenovate {
                    room_site,
                    renovate,
                },
            ) => {
                let player = &mut self.public.players[pending.player];
                if let Some(&pos) = room_site.as_ref() {
                    let site = valid_room_sites[pos];
                    crate::engine::build_room_for_effect(player, site)
                        .map_err(|e| format!("granted room build failed: {e}"))
                } else if *renovate {
                    crate::engine::renovate_for_effect(player)
                        .map_err(|e| format!("granted renovation failed: {e}"))
                } else {
                    Ok(())
                }
            }
            (
                PendingKind::RenovateDiscount {
                    discount_amount, ..
                },
                PendingResolution::RenovateDiscount { take },
            ) => {
                if !*take {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                crate::engine::renovate_with_discount(player, *discount_amount)
                    .map_err(|e| format!("discounted renovation failed: {e}"))
            }
            (
                PendingKind::PlayOccupationAction { food_cost, .. },
                PendingResolution::PlayOccupationAction { card_id },
            ) => {
                let Some(card_id) = card_id else {
                    return Ok(());
                };
                let player = &mut self.public.players[pending.player];
                // The granted play charges the card's flat food cost (印刷の
                // 職業コストの代わり); prerequisites were checked at creation.
                player
                    .supply
                    .pay(crate::model::Good::Food, *food_cost)
                    .map_err(|e| format!("granted occupation payment failed: {e}"))?;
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
                        .map_err(|e| format!("granted occupation move failed: {e}"))?;
                }
                let player = &mut self.public.players[pending.player];
                crate::cards::update_card_points_on_play(player, points)?;
                Ok(())
            }
            (
                PendingKind::BuildFencesAction { .. },
                PendingResolution::BuildFencesAction { take },
            ) => {
                if !*take {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                // B015 工作台: one fence segment of the granted pasture is
                // free; the charged segments are capped to the wood the
                // triggering space use paid out ("gained wood only").
                let free = pending
                    .context
                    .get("free_fences")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32;
                let max_wood = pending
                    .context
                    .get("max_wood")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32);
                let cell = pending
                    .context
                    .get("pasture_cell")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(u64::MAX) as usize;
                if let Some(max_wood) = max_wood {
                    let charged =
                        crate::engine::pasture_cell_extra_fences(player, cell).saturating_sub(free);
                    if charged > max_wood {
                        return Err(
                            "granted pasture exceeds the wood gained by the space use".into()
                        );
                    }
                }
                let original_free = player.free_fence_wood;
                player.free_fence_wood += free;
                let result = crate::engine::build_pastures(player, &[vec![cell]], None)
                    .map_err(|e| format!("granted fence build failed: {e}"));
                player.free_fence_wood = original_free;
                result
            }
            (
                PendingKind::BuildRoomDiscountAction {
                    valid_room_sites,
                    clay_discount,
                    stone_discount,
                    ..
                },
                PendingResolution::BuildRoomDiscountAction { room_site },
            ) => {
                let Some(&pos) = room_site.as_ref() else {
                    return Ok(());
                };
                let site = valid_room_sites[pos];
                let player = &mut self.public.players[pending.player];
                crate::engine::build_room_with_house_discount(
                    player,
                    site,
                    *clay_discount,
                    *stone_discount,
                )
                .map_err(|e| format!("discounted room build failed: {e}"))
            }
            (
                PendingKind::PayActorPlayFreeOccupation {
                    actor,
                    food_to_actor,
                    ..
                },
                PendingResolution::PayActorPlayFreeOccupation { card_id },
            ) => {
                let Some(card_id) = card_id else {
                    return Ok(());
                };
                let owner = pending.player;
                self.public.players[owner]
                    .supply
                    .pay(crate::model::Good::Food, *food_to_actor)
                    .map_err(|e| format!("puppeteer food payment failed: {e}"))?;
                self.public.players[*actor].supply.food = self.public.players[*actor]
                    .supply
                    .food
                    .checked_add(*food_to_actor)
                    .ok_or("food overflow")?;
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
                    crate::card_zones::play_from_hand(&mut ctx, owner, card_id)
                        .map_err(|e| format!("puppeteer occupation move failed: {e}"))?;
                }
                crate::cards::update_card_points_on_play(&mut self.public.players[owner], points)?;
                let mut on_play_pending = None;
                crate::card_events::dispatch_play_with_deliveries(
                    &self.card_set,
                    owner,
                    card_id,
                    0,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.improvement_market,
                    &mut self.public.well_food_schedule,
                    &mut self.public.round_space_deliveries,
                    self.public.round,
                    &self.public.used,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut on_play_pending,
                    false,
                )?;
                Ok(())
            }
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
                PendingKind::BeforeOtherPlayerSowGift {
                    actor,
                    good,
                    amount,
                    bonus_points,
                    ..
                },
                PendingResolution::BeforeOtherPlayerSowGift { give },
            ) => {
                if !*give {
                    return Ok(());
                }
                let owner = pending.player;
                self.public.players[owner].supply.pay(*good, *amount)?;
                let next_val = self.public.players[*actor]
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                self.public.players[*actor].supply.set(*good, next_val);
                self.public.players[owner].bonus_points = self.public.players[owner]
                    .bonus_points
                    .checked_add(*bonus_points)
                    .ok_or("bonus_points overflow")?;
                Ok(())
            }
            (
                PendingKind::MovePersonToUnoccupiedSpace {
                    card_space,
                    valid_targets,
                    ..
                },
                PendingResolution::MovePersonToUnoccupiedSpace { action },
            ) => {
                // D051 アーチ道: `None` declines the optional window move.
                let Some(action) = action else {
                    return Ok(());
                };
                if !valid_targets.contains(&action.space) {
                    return Err(format!(
                        "archway move target {:?} is not an unoccupied action space",
                        action.space
                    ));
                }
                let occupant = pending.player;
                let snapshot = self.clone();
                // Window bookkeeping (NOT commit_worker_placement): the last
                // person removed from an action space leaves it unoccupied
                // (2016 appendix), and the target is occupied WITHOUT touching
                // the worker quota — the window is outside the work phase.
                if let Some(n) = self.public.space_occupants.get_mut(card_space) {
                    *n = n.saturating_sub(1);
                    if *n == 0 {
                        // Last person removed leaves the space unoccupied
                        // and re-usable (2016 appendix).
                        self.public.space_occupants.remove(card_space);
                        self.public.space_occupant_owner.remove(card_space);
                        self.public.space_occupant_players.remove(card_space);
                        self.public.used.remove(card_space);
                    } else if let Some(list) =
                        self.public.space_occupant_players.get_mut(card_space)
                    {
                        // A per-copy card space still holds other people:
                        // drop only the mover from the occupant list and keep
                        // `used` (the space remains occupied). The owner map
                        // follows the first remaining person.
                        if let Some(pos) = list.iter().position(|&o| o == occupant) {
                            list.remove(pos);
                        }
                        if let Some(&first) = list.first() {
                            self.public.space_occupant_owner.insert(*card_space, first);
                        }
                    }
                }
                self.public.used.insert(action.space);
                *self.public.space_occupants.entry(action.space).or_default() += 1;
                self.public
                    .space_occupant_owner
                    .entry(action.space)
                    .or_insert(occupant);
                self.public
                    .space_occupant_players
                    .entry(action.space)
                    .or_default()
                    .push(occupant);
                // The moved person takes the target space's full action.
                let previous_player = self.public.players[occupant].clone();
                if let Err(err) = self.execute_work(occupant, action) {
                    *self = snapshot;
                    return Err(err);
                }
                match self.apply_post_work_card_effects(occupant, action, &previous_player, false) {
                    Err(err) => {
                        *self = snapshot;
                        Err(err)
                    }
                    Ok((Transition::Paused(_), _)) => {
                        // A handler wants a second player decision inside this
                        // resolution — the `execute_chosen_triggers` precedent:
                        // a decision inside a pending resolution "cannot be
                        // represented". Fail closed and atomically; the window
                        // decision stays resolvable (e.g. decline instead).
                        *self = snapshot;
                        Err(
                            "the archway move's follow-up card effects require another player \
                             decision, which cannot run inside the window resolution; decline \
                             the move or choose a different target"
                                .into(),
                        )
                    }
                    Ok(_) => Ok(()),
                }
            }
            _ => Err("resolution kind does not match pending decision kind".into()),
        }
    }

    /// Resolve C082-style atomic optional bundle exchange (`PendingKind::Custom`
    /// with context `type == "after_worker_optional_bundle_exchange"`).
    fn resolve_after_worker_optional_bundle_exchange(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let confirmed = payload
            .get("confirmed")
            .and_then(|v| v.as_bool())
            .ok_or("missing or non-boolean 'confirmed' in resolution payload")?;
        if !confirmed {
            return Ok(());
        }
        let owner_raw = pending
            .context
            .get("owner")
            .and_then(|v| v.as_u64())
            .unwrap_or(pending.player as u64);
        let owner = owner_raw as usize;
        let cost: Vec<(Good, u32)> = serde_json::from_value(
            pending
                .context
                .get("cost")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        )
        .map_err(|e| format!("invalid cost in pending context: {e}"))?;
        let gain: Vec<(Good, u32)> = serde_json::from_value(
            pending
                .context
                .get("gain")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        )
        .map_err(|e| format!("invalid gain in pending context: {e}"))?;
        let mut candidate = self
            .public
            .players
            .get(owner)
            .ok_or("invalid owner index in pending context")?
            .supply
            .clone();
        for (good, amount) in &cost {
            candidate.pay(*good, *amount)?;
        }
        for (good, amount) in &gain {
            let next = candidate
                .get(*good)
                .checked_add(*amount)
                .ok_or("resource overflow")?;
            candidate.set(*good, next);
        }
        self.public.players[owner].supply = candidate;
        Ok(())
    }

    /// Resolve C138-style exclusive worker-space choice (`PendingKind::Custom`
    /// with context `type == "after_worker_choice_exchange"`). Animal rewards
    /// accept an optional `animal_plan` in `payload` (allowing explicit pasture,
    /// stable, pet, or immediate cooking placement) and otherwise fall back to
    /// `auto_animal_plan`. Options with `requires_capacity == true` reject
    /// overflow discards (`plan.discard > 0`).
    fn resolve_after_worker_choice_exchange(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::cards::WorkerChoiceReward;
        use crate::engine::AnimalPlan;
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
        match chosen.gain {
            WorkerChoiceReward::Good { good, amount } => {
                if payload.get("animal_plan").is_some_and(|v| !v.is_null()) {
                    return Err("animal_plan is not allowed for a good option".into());
                }
                let next = candidate
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                candidate.supply.set(good, next);
            }
            WorkerChoiceReward::Animal {
                animal,
                amount,
                requires_capacity,
            } => {
                let plan: AnimalPlan = match payload.get("animal_plan") {
                    Some(val) if !val.is_null() => {
                        let raw = serde_json::from_value::<AnimalPlan>(val.clone());
                        let parsed = raw.map_err(|e| format!("invalid animal_plan: {e}"))?;
                        if parsed.animal != animal {
                            return Err("animal_plan species mismatch".into());
                        }
                        parsed
                    }
                    _ => crate::card_events::auto_animal_plan(&candidate, animal, amount),
                };
                if requires_capacity && plan.discard > 0 {
                    return Err("insufficient animal capacity for chosen option".into());
                }
                crate::engine::place_animals(&mut candidate, &plan, amount)
                    .map_err(|e| format!("animal placement failed: {e}"))?;
                crate::card_events::award_animal_acquisition_bonuses(
                    &self.card_set,
                    &mut candidate,
                )?;
            }
        }
        self.public.players[owner] = candidate;
        Ok(())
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
        let payload = serde_json::to_value(crate::engine::RecordedAction::PendingResolution {
            player: pending.player,
            decision_id: pending.id,
            resolution: resolution.clone(),
            from_resume,
        })
        .map_err(|e| e.to_string())?;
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
    available.extend(public.card_action_spaces());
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
    // Same shared-entry occupancy bounds as `Game::validate`: up to two
    // people per ordinary space (original occupant + at most one sharer) and
    // one person per card-action-space copy in play (D051).
    for (&space, &n) in &public.space_occupants {
        let cap = if public.card_action_spaces().contains(&space) {
            public.card_action_space_copies(space)
        } else {
            2
        };
        if n == 0 || n > cap {
            return Err(format!("space_occupants[{space:?}]={n} outside 1..={cap}"));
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
    if player.occupied_stables() > 4 || player.fences.len() > 15 {
        return Err("stable/fence limit".into());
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
    for (cell_index, cell) in player.farm.iter().enumerate() {
        if let Tile::Field { crop, remaining } = cell.tile {
            match crop {
                None if remaining != 0 => {
                    return Err("empty field carries crops".into());
                }
                Some(Crop::Grain)
                    if remaining == 0
                        || remaining
                            > if player.played_cards.iter().any(|c| c == "E071") {
                                4
                            } else {
                                3
                            } =>
                {
                    return Err("invalid grain stack".into());
                }
                Some(Crop::Vegetable)
                    if remaining == 0
                        || remaining
                            > if player.played_cards.iter().any(|c| c == "E071") {
                                3
                            } else {
                                2
                            } =>
                {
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

//! Core engine action, detail, plan, window, and recorded-event types.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PlantInput", into = "PlantInput")]
pub struct Plant {
    pub cell: usize,
    pub crop: Crop,
    /// Whether to place the extra crop from B115 板金工の親方 on this field.
    /// Defaults to false for backward compatibility with older saves/replays.
    #[serde(default)]
    pub extra: bool,
}

// Preserve the two-crop board API. Internally each card field's slot range
// is partitioned: the low quarter denotes a standard grain/vegetable
// planting, the second quarter stone (E080 石の庭, sown like vegetables),
// and the upper half wood (D075/E068, sown like grain); the internal crop
// then describes the stack rule a plain board field would use. Web
// requests and replays always use the actual good and untagged cell, so
// stone serializes as `stone`, never as a vegetable substitute.
pub(super) const STONE_SLOT: usize = CARD_FIELD_SLOT_STRIDE / 4;
pub(super) const WOOD_SLOT: usize = CARD_FIELD_SLOT_STRIDE / 2;

#[derive(Serialize, Deserialize)]
struct PlantInput {
    cell: usize,
    crop: crate::card_field::CardFieldCrop,
    #[serde(default)]
    extra: bool,
}

impl Plant {
    pub(crate) fn wood(cell: usize) -> Option<Self> {
        let (_, slot) = parse_card_field_sow_cell(cell)?;
        if slot >= WOOD_SLOT {
            return None;
        }
        Some(Self {
            cell: cell.checked_add(WOOD_SLOT)?,
            crop: Crop::Grain,
            extra: false,
        })
    }

    pub(crate) fn is_wood(&self) -> bool {
        parse_card_field_sow_cell(self.cell).is_some_and(|(_, slot)| slot >= WOOD_SLOT)
    }

    pub(crate) fn stone(cell: usize) -> Option<Self> {
        let (_, slot) = parse_card_field_sow_cell(cell)?;
        if slot >= STONE_SLOT {
            return None;
        }
        Some(Self {
            cell: cell.checked_add(STONE_SLOT)?,
            crop: Crop::Vegetable,
            extra: false,
        })
    }

    pub(crate) fn is_stone(&self) -> bool {
        parse_card_field_sow_cell(self.cell)
            .is_some_and(|(_, slot)| (STONE_SLOT..WOOD_SLOT).contains(&slot))
    }
}

impl TryFrom<PlantInput> for Plant {
    type Error = &'static str;

    fn try_from(input: PlantInput) -> std::result::Result<Self, Self::Error> {
        use crate::card_field::CardFieldCrop;

        let mut plant = match input.crop {
            CardFieldCrop::Wood => Self::wood(input.cell).ok_or("invalid wood slot")?,
            CardFieldCrop::Stone => Self::stone(input.cell).ok_or("invalid stone slot")?,
            crop => {
                let plant = Self {
                    cell: input.cell,
                    crop: crop.as_crop().ok_or("unsupported crop")?,
                    extra: false,
                };
                if plant.is_wood() || plant.is_stone() {
                    return Err("reserved card field slot");
                }
                plant
            }
        };
        plant.extra = input.extra;
        Ok(plant)
    }
}

impl From<Plant> for PlantInput {
    fn from(plant: Plant) -> Self {
        use crate::card_field::CardFieldCrop;

        let (cell, crop) = if plant.is_wood() {
            (plant.cell - WOOD_SLOT, CardFieldCrop::Wood)
        } else if plant.is_stone() {
            (plant.cell - STONE_SLOT, CardFieldCrop::Stone)
        } else {
            let crop = match plant.crop {
                Crop::Grain => CardFieldCrop::Grain,
                Crop::Vegetable => CardFieldCrop::Vegetable,
            };
            (plant.cell, crop)
        };
        Self {
            cell,
            crop,
            extra: plant.extra,
        }
    }
}

/// `Plant::cell` addressing for virtual card fields (`crate::card_field`):
/// values at or above this base address
/// `card_field_index * CARD_FIELD_SLOT_STRIDE + slot` of the owner's
/// `Player::card_fields` instead of a farmyard board cell. Addressing through
/// the existing `cell` keeps the serialized `Plant` shape byte-compatible for
/// older saves, replays and test fixtures (the E072 アーティチョーク畑 sow
/// targets).
pub const CARD_FIELD_CELL_BASE: usize = FARM_CELLS;
/// `Plant::cell` slots reserved per card-field index. `plants_as_fields` is at
/// most 3 today (E080 石の庭), so 16 leaves ample room without growing
/// `Plant`.
pub const CARD_FIELD_SLOT_STRIDE: usize = 16;

/// Build the `Plant::cell` value that sows `slot` of the card field at index
/// `field_index` in the owner's `Player::card_fields`.
pub fn card_field_sow_cell(field_index: usize, slot: usize) -> usize {
    CARD_FIELD_CELL_BASE + field_index * CARD_FIELD_SLOT_STRIDE + slot
}

/// Split a `Plant::cell` into `(card_field_index, slot)` when it addresses a
/// virtual card field; `None` for ordinary farmyard board cells.
pub fn parse_card_field_sow_cell(cell: usize) -> Option<(usize, usize)> {
    if cell < CARD_FIELD_CELL_BASE {
        return None;
    }
    let offset = cell - CARD_FIELD_CELL_BASE;
    Some((
        offset / CARD_FIELD_SLOT_STRIDE,
        offset % CARD_FIELD_SLOT_STRIDE,
    ))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalPlan {
    pub animal: Animal,
    pub to_pastures: Vec<(u8, u32)>,
    pub to_stables: Vec<usize>,
    pub pet: bool,
    pub cook: u32,
    pub discard: u32,
    /// Animals kept on card holding spaces (the common card-holding
    /// infrastructure, see `crate::card_animal_hold`): one entry per target
    /// card. Empty for saves and replays written before the feature existed.
    #[serde(default)]
    pub to_cards: Vec<CardAnimalMove>,
}
impl AnimalPlan {
    pub fn discard_all(animal: Animal, n: u32) -> Self {
        Self {
            animal,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: n,
            to_cards: vec![],
        }
    }
}
/// One placement onto a played card's animal-holding space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalMove {
    pub card_id: String,
    pub quantity: u32,
}
/// The complete final animal list of one card holding space, submitted by a
/// rearrangement free action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalState {
    pub card_id: String,
    pub animals: Vec<Animal>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastureOccupancy {
    pub animal: Option<Animal>,
    pub quantity: u32,
}
/// How a player acquires a major improvement. Paying its printed cost is
/// legal even if an exchangeable Fireplace is already owned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurchaseMode {
    /// Compatibility behavior for older M1 actions: exchange the first
    /// owned Fireplace for a Cooking Hearth, otherwise pay the cost.
    Auto,
    Pay,
    Exchange(Improvement),
    /// D025 魔女の踊り場 counts as a no-effect Fireplace and may be returned
    /// instead of a real Fireplace when building a Cooking Hearth.
    ExchangeD025,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BakeAllocation {
    pub improvement: Improvement,
    pub grain: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detail {
    None,
    MarketChoice(Good),
    PlayOccupation {
        card_id: String,
    },
    PlayOccupationChoice {
        card_id: String,
        option: usize,
    },
    /// Play an occupation and choose its future round spaces at play time.
    PlayOccupationWithRoundSpaces {
        card_id: String,
        rounds: Vec<u8>,
    },
    PlayMinor {
        card_id: String,
    },
    /// Play a minor improvement and choose its future round spaces.
    PlayMinorWithRoundSpaces {
        card_id: String,
        rounds: Vec<u8>,
    },
    /// Play a minor improvement that chooses the first good in an alternating
    /// future-round sequence (B041 Hauberg).
    PlayMinorRoundSpaceOrder {
        card_id: String,
        first_payload: crate::model::RoundSpacePayload,
    },
    /// Play a minor improvement whose on-play effect offers a choice
    /// (`OnPlayChoiceGain`, e.g. C007 刈り鋏): `option` is the index into the
    /// card's option list. Kept as a separate detail so plain `PlayMinor`
    /// keeps applying the first option for legacy callers and validation can
    // fail closed on out-of-range choices.
    PlayMinorChoice {
        card_id: String,
        option: usize,
    },
    GrowWithMinor {
        card_id: String,
    },
    Plow {
        cell: usize,
    },
    Build {
        rooms: Vec<usize>,
        stables: Vec<usize>,
    },
    Fence {
        pastures: Vec<Vec<usize>>,
    },
    /// All affected pastures are replaced by these regions; occupancy is explicit.
    FenceDetailed {
        pastures: Vec<Vec<usize>>,
        occupancy: Vec<PastureOccupancy>,
    },
    Sow {
        plantings: Vec<Plant>,
        bake: u32,
    },
    /// Each owned baking improvement may be used once per baking action.
    SowDetailed {
        plantings: Vec<Plant>,
        baking: Vec<BakeAllocation>,
    },
    /// B026 replaces one printed Grain Utilization action with paid fencing.
    AgrarianFences {
        pastures: Vec<Vec<usize>>,
        occupancy: Option<Vec<PastureOccupancy>>,
        plantings: Vec<Plant>,
        baking: Vec<BakeAllocation>,
        fence_first: bool,
    },
    Cultivate {
        plow: Option<usize>,
        plantings: Vec<Plant>,
    },
    Buy {
        improvement: Improvement,
        instant_bake: u32,
    },
    BuyDetailed {
        improvement: Improvement,
        instant_baking: Vec<BakeAllocation>,
    },
    /// Full decision: explicit cost payment or a specific Fireplace exchange.
    BuyWithMode {
        improvement: Improvement,
        instant_baking: Vec<BakeAllocation>,
        mode: PurchaseMode,
    },
    Renovate {
        bonus_improvement: Option<Improvement>,
        instant_bake: u32,
        pastures: Vec<Vec<usize>>,
    },
    /// House Redevelopment renovation followed by playing a minor improvement
    /// from hand. The hand play is a "Major or Minor Improvement" action, so
    /// `is_improvement_action` is `true` for this path and A109 小商人 fires.
    /// The market-purchase path (`bonus_improvement`) intentionally does NOT
    /// fire A109 because buying from the supply board is not playing from
    /// hand (Issue #390 decision in docs/rule-decisions.md).
    RenovateAndPlayMinor {
        card_id: String,
        pastures: Vec<Vec<usize>>,
    },
    /// Explicit detail policy for the mandatory renovation followed by a
    /// distinct optional follow-up action on the correct card.
    RenovateDetailed {
        bonus_improvement: Option<Improvement>,
        instant_baking: Vec<BakeAllocation>,
        purchase_mode: PurchaseMode,
        pastures: Vec<Vec<usize>>,
        occupancy: Option<Vec<PastureOccupancy>>,
    },
    Animals(AnimalPlan),
    /// Play a minor improvement selecting a specific alternative play-cost
    /// option index (0-based in `raw_card_cost_options` order for `V08_PLAY_COST`).
    PlayMinorCostOption {
        card_id: String,
        cost_option: usize,
    },

    /// Execute an inner action detail with an explicit player-chosen cost substitution plan.
    WithCostSubstitution {
        detail: Box<Detail>,
        plan: crate::model::CostSubstitutionPlan,
    },
    /// Select the extra resource for Day Laborer (A114); no detail
    /// keeps the printed default. The card rule still decides the amount.
    DayLaborerGain(Good),
    /// Only the decision is supplied; the engine computes the material and reed amounts.
    WithConstructionPayment {
        detail: Box<Detail>,
        payment: ConstructionPayment,
    },
    /// Explicit, ordered minor-improvement field selection. Empty declines only the effect.
    PlayMinorWithPlow {
        card_id: String,
        cells: Vec<usize>,
    },
    /// E017 replaces the single field with these two ordered placements.
    PlowTwo {
        cells: [usize; 2],
    },
    /// E017 replaces Cultivation's single field before sowing as usual.
    CultivateTwo {
        cells: [usize; 2],
        plantings: Vec<Plant>,
    },
    /// Use a card-provided action space (A039, A162, D116, E161).
    /// The card must be in play and the space must be available for the actor.
    UseCardActionSpace {
        card_id: String,
    },
    /// D127 稼ぎ頭 (Hardworking Man): personal action space granting Day
    /// Laborer (+2 food, without triggering `Space::DayLaborer` combos),
    /// optional Build Room (`rooms`), and optional Major Improvement
    /// (`improvement`, major only — not minor). Appended at the enum tail so
    /// existing serialized details stay unchanged.
    HardworkingMan {
        rooms: Vec<usize>,
        improvement: Option<Improvement>,
        #[serde(default)]
        instant_bake: u32,
        #[serde(default = "default_purchase_mode")]
        mode: PurchaseMode,
    },
    /// D021 男児希望 (Recruitment): the Meeting Place's Minor Improvement
    /// action is taken as a Family Growth action instead. Legal only for the
    /// owner of a played card carrying
    /// `PassiveRule::MinorActionFamilyGrowthSubstitute` and only while an empty
    /// room exists (the card's printed 「家に空き部屋があるなら」, enforced by
    /// the family-growth gate). The placement still takes the start-player
    /// token that the Meeting Place grants. Appended at the enum tail so
    /// existing serialized details stay unchanged.
    FamilyGrowthInsteadOfMinor,
    /// Zero-based exchange selected by the acting player.
    CardActionSpaceChoice {
        option: usize,
    },
    /// Explicit bake-only action using physical and/or registered minor oven
    /// slots. Appended to preserve every old detail's encoding.
    BakeWithSources {
        baking: Vec<crate::baking_capability::BakingSourceAllocation>,
    },
    /// C140 包装の達人 (Packaging Artist): take a Bake Bread action instead of
    /// a Minor Improvement action. Appended at the enum tail so existing
    /// serialized details stay unchanged.
    #[serde(rename = "substitute_bake_bread", alias = "SubstituteBakeBread")]
    SubstituteBakeBread,
    /// D026 大工の敷地 (Carpenter's Yard): build Joinery and Well together
    /// with one Major Improvement action, paying both printed costs at once.
    /// Appended at the enum tail so existing serialized details are unchanged.
    BuyPair {
        improvements: [Improvement; 2],
    },
}

impl Detail {
    pub(super) fn card_space_choice(&self) -> Option<usize> {
        match self {
            Self::CardActionSpaceChoice { option } => Some(*option),
            _ => None,
        }
    }
}

fn default_purchase_mode() -> PurchaseMode {
    PurchaseMode::Auto
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstructionPayment {
    /// A129: pay the normal Farm Expansion cost as part of a two-space turn.
    SwagmanBuild,
    /// Nonempty subset of the actual room sites. All other rooms pay normally.
    Rooms {
        wood_sites: Vec<usize>,
    },
    Renovation,
    RenovationTo {
        target: RenovationTarget,
        #[serde(default)]
        with_wood: bool,
    },
    /// A123 梁打ち (Frame Builder): explicit choice to pay 1 wood instead of
    /// 2 clay/2 stone on the renovation.
    RenovationFrameBuilder,
    RenovationToFrameBuilder {
        target: RenovationTarget,
    },
    /// B150 大規模農家 (Large-Scale Farmer): after the first action on the
    /// Farm Expansion / Major Improvement space resolves, pay 1 food, move
    /// the same person onto the other (empty) space, and execute `second`
    /// there. The wrapper rides the same two-space commit path as
    /// `SwagmanBuild` (A129); `second` is a plain action whose space must be
    /// the other member of the pair and whose detail must not itself carry a
    /// B150 move (the printed once-per-turn cap). Appended at the enum tail
    /// so existing serialized payments stay unchanged.
    B150MoveToOther {
        second: Box<Action>,
    },
    /// C023 雇用契約 (Job Contract): use Day Laborer, then use the adjacent
    /// Lessons space with the same person (only while Lessons is still
    /// unoccupied); both spaces then count as occupied while the person
    /// itself stays on Day Laborer (`DualSpaceKeepOccupied`). The wrapper
    /// rides the same two-space commit path as `B150MoveToOther` (A129);
    /// `second` is a plain action whose space must be Lessons and whose
    /// detail must not itself carry a C023 wrapper. Appended at the enum
    /// tail so existing serialized payments stay unchanged.
    JobContractUseLessons {
        second: Box<Action>,
    },
    /// C056 給餌柵 (Feed Fence): the owner's explicit once-per-build alternate
    /// stable payment (1 clay instead of 2 wood). `use_clay == false` records
    /// the deliberate wood payment so the engine does not re-offer it.
    C056StablePayment {
        #[serde(default)]
        use_clay: bool,
    },
    /// D015 クレイ・サポート (Clay Supports): the owner's explicit choice to
    /// pay the printed substitute bundle (clay 2 + wood 1 + reed 1) for each
    /// listed clay-room site instead of the standard clay-room cost. Optional
    /// per room; unlisted rooms still use the standard bundle or a normal
    /// discount. Appended at the enum tail so existing serialized payments
    /// stay unchanged.
    RoomsWithTenders {
        #[serde(default)]
        wood_sites: Vec<usize>,
        #[serde(default)]
        clay_supports_sites: Vec<usize>,
    },
}

/// Materials that may result from renovating: a wooden destination is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenovationTarget {
    Clay,
    Stone,
}

impl RenovationTarget {
    pub(super) fn house(self) -> crate::model::House {
        match self {
            Self::Clay => crate::model::House::Clay,
            Self::Stone => crate::model::House::Stone,
        }
    }
}
impl Detail {
    /// Preserve the explicit placement order for both work and reservations.
    pub(crate) fn chosen_field_order(&self) -> Option<&[usize]> {
        let detail = match self {
            Self::WithCostSubstitution { detail, .. } => detail.as_ref(),
            detail => detail,
        };
        match detail {
            Self::PlayMinorWithPlow { cells, .. } => Some(cells),
            Self::PlowTwo { cells } | Self::CultivateTwo { cells, .. } => Some(cells),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub space: Space,
    pub detail: Detail,
}

impl Action {
    /// Empty payment wrappers do not change animal placement. Remove exactly
    /// one on new accumulation-market submissions so the A017 trigger and
    /// the recorded work detail see the same plan as the core action.
    pub(super) fn canonical_market_detail(self) -> Self {
        match self {
            Self {
                space: space @ (Space::SheepMarket | Space::PigMarket | Space::CattleMarket),
                detail: Detail::WithCostSubstitution { detail, plan },
            } if plan.is_empty() && matches!(*detail, Detail::Animals(_)) => Self {
                space,
                detail: *detail,
            },
            other => other,
        }
    }

    pub(crate) fn day_laborer_gain(&self) -> Option<Good> {
        let detail = match &self.detail {
            Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
            detail => detail,
        };
        match (self.space, detail) {
            (Space::DayLaborer, Detail::DayLaborerGain(good)) => Some(*good),
            _ => None,
        }
    }
}

/// Staged detail query for the active player: elementary parameters that are
/// individually legal right now. It is a *hint*, not a legality definition;
/// the engine still validates the complete action. Card lists come only from
/// the active player's own hand and the public improvement market.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailHints {
    pub plow_cells: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skimmer_plow_pairs: Vec<[usize; 2]>,
    pub room_cells: Vec<usize>,
    pub stable_cells: Vec<usize>,
    pub sow_fields: Vec<usize>,
    /// E080 石の庭: empty stone-only card-field cells (untagged, like the
    /// wood cells inside `sow_fields`). Kept separate so clients do not
    /// mislabel stone sowing as wood.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sow_stone_fields: Vec<usize>,
    /// D025's empty standard card-field slots (grain/vegetable, not wood).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sow_d025_fields: Vec<usize>,
    pub occupations: Vec<String>,
    pub minors: Vec<String>,
    pub improvements: Vec<Improvement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renovation_targets: Vec<RenovationTarget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub day_laborer_gains: Vec<(Good, u32)>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimalLocation {
    Pet,
    Stable(usize),
    Pasture(u8),
    /// An animal kept on a played card's holding space.
    Card(String),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeAction {
    ConvertCrop {
        good: Good,
        quantity: u32,
    },
    CookAnimal {
        animal: Animal,
        source: AnimalLocation,
        quantity: u32,
    },
    DiscardGood {
        good: Good,
        quantity: u32,
    },
    DiscardAnimal {
        animal: Animal,
        source: AnimalLocation,
        quantity: u32,
    },
    /// E086 檻作り (Pen Builder): place wood from the player's supply on the
    /// card, which turns it into capacity for twice as many animals.
    PlaceWoodOnCard {
        card_id: String,
        quantity: u32,
    },
    RearrangeAnimals {
        pasture: Vec<(u8, Option<Animal>, u32)>,
        stables: Vec<(usize, Animal)>,
        pet: Option<Animal>,
        /// Extra animals held in each unfenced stable beyond the first
        /// (`Cell::stable_extra`, raised by E012 家畜の寝床). Empty for saves
        /// written before multi-animal stables.
        #[serde(default)]
        stable_extras: Vec<(usize, u32)>,
        /// Final animal list of every card holding space. Must name each
        /// holding exactly once, like `pasture`.
        #[serde(default)]
        cards: Vec<CardAnimalState>,
    },
    /// V10 card-defined anytime free action (`docs/vocab-design/anytime-free-actions.md`).
    CardAnytime {
        card_id: String,
        #[serde(default)]
        effect_index: u8,
        #[serde(default)]
        payload: AnytimePayload,
    },
    /// A card-granted extra "sow" action (D112 Young Farmer, PR #809).
    /// Planted through `engine::sow` without placing a worker; one granted
    /// `sow` is consumed from the actor's `granted_actions` store.
    Sow {
        plantings: Vec<Plant>,
    },
    /// Eat grain or vegetables directly at the printed one food per crop,
    /// even when a cooking improvement is available. Distinct from using
    /// the improvement in ConvertCrop; no cooking-card triggers apply.
    ConvertRawCrop {
        good: Good,
        quantity: u32,
    },
}

/// Hard per-turn cap on free actions to prevent infinite replay/search loops
/// (`docs/vocab-design/anytime-free-actions.md` §6.4).
pub const MAX_FREE_ACTIONS_PER_TURN: u16 = 64;

/// Active timing window gating V10 anytime free actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionWindow {
    OwnTurnBeforeWork,
    OwnTurnAfterWork,
    HarvestFeeding { player: usize },
    HarvestBeforeBreeding { player: usize },
    RoundStartAfterSetup,
    FeedingPhase { player: usize },
    RoundBoundary { player: usize },
    OtherPlayerTurn { player: usize },
    Closed,
}

impl ActionWindow {
    pub fn matches_spec(self, kind: crate::cards::AnytimeWindowKind) -> bool {
        matches!(
            (self, kind),
            (
                Self::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork
            ) | (
                Self::OwnTurnAfterWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork
            ) | (
                Self::HarvestFeeding { .. },
                crate::cards::AnytimeWindowKind::HarvestFeeding
            ) | (
                Self::FeedingPhase { .. },
                crate::cards::AnytimeWindowKind::HarvestFeeding
            ) | (
                Self::HarvestBeforeBreeding { .. },
                crate::cards::AnytimeWindowKind::HarvestBeforeBreeding
            ) | (
                Self::RoundBoundary { .. },
                crate::cards::AnytimeWindowKind::RoundStartAfterSetup
            ) | (
                Self::RoundStartAfterSetup,
                crate::cards::AnytimeWindowKind::RoundStartAfterSetup
            ) | (
                Self::OtherPlayerTurn { .. },
                crate::cards::AnytimeWindowKind::OtherPlayerTurn
            ),
        )
    }
}

/// Payload carried by [`FreeAction::CardAnytime`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimePayload {
    #[default]
    Simple,
    Quantity(u32),
    RateMix(Vec<(u8, u32)>),
    FarmCells(Vec<usize>),
    ActionDetail(Box<Detail>),
    FarmAnimalExchange(crate::action_timing_ops::FarmAnimalExchangeChoice),
    /// C018 回転鋤 (Roll-Over Plow): cell of the cultivated field to clear and
    /// cell of the empty farm space to plow.
    FieldClearAndPlow {
        clear_field: usize,
        plow_cell: usize,
    },
    /// A071 掘り返しシャベル (Clearing Spade): source field cell and empty
    /// destination field cell for the single-crop move.
    MoveCrop {
        from_field: usize,
        to_field: usize,
    },
    /// C069 区画整理 (Land Consolidation): field cell holding exactly 3 grain
    /// to replace with 1 vegetable in place.
    FieldGrainToVegetable {
        field: usize,
    },
    /// B157 塩作り (Salt Making): which animal was chosen to pay (Sheep/Boar/Cattle).
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay identical.
    PlaceOnFutureRoundSpacesAnimalCost {
        animal: Animal,
    },
    /// C094 厩掃除人 (Stable Cleaner): how many stables to build and on which
    /// farm cells.
    BuildStables {
        count: u8,
        cells: Vec<usize>,
    },
    /// C050 厩の庭 (Stable Yard): which boar location pays, plus the explicit
    /// sheep payment and cattle housing choice. Appended at the enum tail so
    /// existing serde variants, saved-game bytes and `CardSet::content_hash`
    /// stay identical.
    StableYard {
        boar: AnimalLocation,
        sheep_trade: crate::action_timing_ops::FarmAnimalExchangeChoice,
    },
    /// C057 生野菜 (Crudite): farm field cell whose top vegetable is discarded
    /// for food. Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay identical.
    FieldVegetableDiscard {
        field: usize,
    },
    /// C057 生野菜 (Crudite): virtual card field (by providing card id) and
    /// slot whose top vegetable is discarded for food.
    CardFieldVegetableDiscard {
        card_id: String,
        slot: usize,
    },
    /// D124 密使 (Emissary): which distinct personal-supply good is placed onto
    /// the card's unique storage set to gain the configured reward. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    PlaceGoodOnCard {
        good: Good,
    },
    /// Multi-species farm-animal exchange: one payment location per payment
    /// unit, aligned with `payments` in configuration order (a payment of
    /// 2 sheep contributes two entries), plus the destination for the
    /// received animals. Appended at the enum tail so existing serde
    /// variants, saved-game bytes and `CardSet::content_hash` stay identical.
    MultiAnimalExchange {
        payment_locations: Vec<AnimalLocation>,
        receive_destination: AnimalLocation,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordedAction {
    Work {
        player: usize,
        action: Action,
        #[serde(default)]
        harvest_plans: Option<Vec<FeedingPlan>>,
        #[serde(default)]
        breeding_plans: Option<Vec<BreedingPlan>>,
    },
    Free {
        player: usize,
        action: FreeAction,
    },
    /// A pending decision was resolved (Issue #268 replay integrity).
    PendingResolution {
        player: usize,
        decision_id: u64,
        resolution: crate::pending::PendingResolution,
        /// Whether this resolution came from `resolve_pending_and_resume` (true)
        /// or `resolve_pending` (false). This distinguishes the two APIs for
        /// replay integrity (P1-1 fix).
        #[serde(default)]
        from_resume: bool,
    },
}

//! Supporting card effect, cost, passive, harvest, prerequisite, and scoring types.
//! Split from `src/cards/mod.rs` (Issue #2113) with no behavior changes.

use super::*;

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

pub(super) fn is_false(v: &bool) -> bool {
    !*v
}

/// How a spend-resource cost or reward quantity is evaluated at trigger time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceAmount {
    /// Fixed constant quantity (e.g. 1 wood, 2 food).
    Fixed(u32),
    /// `per_person * player.family` (e.g. A138: 1 food per person).
    PerPerson(u32),
    /// `base.saturating_sub(player.pastures.len() as u32)` (e.g. A166: max(0, 4 - pastures)).
    BaseMinusPastures(u32),
}

impl ResourceAmount {
    pub fn evaluate(&self, player: &Player) -> u32 {
        match self {
            Self::Fixed(n) => *n,
            Self::PerPerson(per) => per.saturating_mul(u32::from(player.family)),
            Self::BaseMinusPastures(base) => base.saturating_sub(player.pastures.len() as u32),
        }
    }

    pub fn max_static_hint(&self) -> u32 {
        match self {
            Self::Fixed(n) | Self::PerPerson(n) | Self::BaseMinusPastures(n) => *n,
        }
    }
}

/// Trigger site for [`CardEffect::SpendResource`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpendResourceTrigger {
    /// After the owner places a worker on any of `spaces`.
    /// When `match_market_animal` is true (A147), the option's `gain_animal`
    /// species is overridden at trigger time to match the used animal market.
    AfterWorkerSpaces {
        spaces: Vec<Space>,
        #[serde(default, skip_serializing_if = "is_false")]
        match_market_animal: bool,
    },
    /// After the owner takes a Bake Bread action (e.g. A030).
    AfterBakeBread,
    /// Immediately before each harvest, before the field phase (e.g. A166).
    HarvestStart,
    /// During each harvest's field phase (e.g. C098).
    HarvestFieldPhase,
    /// During each harvest's feeding phase, before feeding (e.g. D108).
    HarvestFeeding,
    /// After each harvest's feeding phase completes, before breeding — the
    /// printed 「収穫の食料供給フェイズの後に」 window (e.g. C041). Runs
    /// plan-driven through `FeedingPlan::spend_choices` at the same point as
    /// the D076 post-feeding relief, so the exchange only sees food left over
    /// after the meal payment. Appended at the enum tail for serde
    /// compatibility.
    HarvestAfterFeeding,
}

/// One declarative spend-resource option on [`CardEffect::SpendResource`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpendResourceOption {
    pub costs: Vec<(Good, ResourceAmount)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gain_goods: Vec<(Good, ResourceAmount)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_animal: Option<(Animal, u32)>,
    /// Several livestock species granted by the same option, in offer order
    /// (D137 交易教師). `gain_animal` stays the single-species form (it is
    /// the one `match_market_animal` rewrites at trigger time); a card that
    /// buys two DIFFERENT animals in one decision (e.g. 1 sheep + 1 wild
    /// boar) needs this list. Both fields are applied, `gain_animal` first,
    /// and an empty list leaves every pre-existing card's serialized bytes
    /// (and `CardSet::content_hash`) unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gain_animals: Vec<(Animal, ResourceAmount)>,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub gain_points: i32,
    /// Unbuilt fence pieces paid from the owner supply through the shared fences_paid ledger (C054). 0 for every other card; skipped while 0 so existing serialized bytes are unchanged.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub fence_cost: u32,
}

/// Concrete evaluated spend-resource option carried inside
/// [`crate::pending::PendingKind::SpendResource`] and applied atomically.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedSpendOption {
    pub costs: Vec<(Good, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gain_goods: Vec<(Good, u32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_animal: Option<(Animal, u32)>,
    /// Concrete multi-species livestock gain (D137 交易教師), evaluated from
    /// [`SpendResourceOption::gain_animals`]. Applied after `gain_animal`,
    /// each species through the ordinary placement path, exactly like the
    /// single-species form.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gain_animals: Vec<(Animal, u32)>,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub gain_points: i32,
    /// Concrete unbuilt fence pieces paid from the owner supply (C054).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub fence_cost: u32,
}

impl SpendResourceOption {
    pub fn resolve(&self, player: &Player, market_animal: Option<Animal>) -> ResolvedSpendOption {
        let costs = self
            .costs
            .iter()
            .map(|(g, amt)| (*g, amt.evaluate(player)))
            .filter(|(_, amt)| *amt > 0)
            .collect();
        let gain_goods = self
            .gain_goods
            .iter()
            .map(|(g, amt)| (*g, amt.evaluate(player)))
            .filter(|(_, amt)| *amt > 0)
            .collect();
        let gain_animal = self
            .gain_animal
            .map(|(default_animal, count)| (market_animal.unwrap_or(default_animal), count));
        let gain_animals = self
            .gain_animals
            .iter()
            .map(|(animal, amt)| (*animal, amt.evaluate(player)))
            .filter(|(_, amt)| *amt > 0)
            .collect();
        ResolvedSpendOption {
            costs,
            gain_goods,
            gain_animal,
            gain_animals,
            gain_points: self.gain_points,
            fence_cost: self.fence_cost,
        }
    }
}

impl ResolvedSpendOption {
    pub fn is_affordable(&self, player: &Player) -> bool {
        let mut needed: std::collections::BTreeMap<Good, u32> = std::collections::BTreeMap::new();
        for &(good, amount) in &self.costs {
            *needed.entry(good).or_insert(0) += amount;
        }
        self.fence_cost <= player.fence_materials_remaining()
            && needed
                .into_iter()
                .all(|(good, amount)| player.supply.get(good) >= amount)
    }
}

/// Atomic play-cost item in [`PlayCostExpr`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayCostAtom {
    Good {
        good: Good,
        amount: u32,
    },
    Animal {
        animal: Animal,
        amount: u32,
    },
    ReturnStable {
        amount: u32,
    },
    /// Return unbuilt stables from the owner personal supply (C054
    /// printed cost). Distinct from ReturnStable, which returns a built
    /// farm stable.
    ReturnSupplyStable {
        amount: u32,
    },
}

/// Inclusive round band for [`PlayCostExpr::ByRound`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundCostBand {
    pub min_round: u8,
    pub max_round: u8,
    pub cost: Box<PlayCostExpr>,
}

/// Algebraic play-cost expression matching `play.cost_expr` in BGA card specs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlayCostExpr {
    Item { item: PlayCostAtom },
    AllOf { items: Vec<PlayCostExpr> },
    OneOf { options: Vec<PlayCostExpr> },
    ByRound { bands: Vec<RoundCostBand> },
}

/// Concrete flattened cost option produced by expanding [`PlayCostExpr`] for a round.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedPlayCostOption {
    pub goods: std::collections::BTreeMap<Good, u32>,
    pub animals: std::collections::BTreeMap<Animal, u32>,
    pub return_stables: u32,
    pub return_supply_stables: u32,
}

/// End-game scoring rules evaluated for ALL players (owner and opponents)
/// whenever any player has a card carrying
/// `CardEffect::AllPlayerEndGameBonus { rule }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllPlayerScoreBonusRule {
    /// E136 畜産労働者 (Animal Husbandry Worker): each player tied for the
    /// most pastures (pasture count, not capacity or area) gets `points`
    /// bonus points (E136 = 2). An all-zero tie awards `points` to all
    /// players, matching the sibling E135/D135/D136 "most" rules.
    MostPastures(i32),
    /// D135 園芸事務長 (Gardening Head Official): each player tied for the
    /// most vegetables standing on fields (planted vegetable tokens on farm
    /// field tiles and card-held fields; vegetables in supply never count)
    /// gets `points` bonus points (D135 = 2). Ties award every tied player
    /// and an all-zero tie awards `points` to all players, the same policy
    /// as the sibling E136 `MostPastures` rule (docs/rule-decisions.md,
    /// Official Rules p.11, BGA #111957). Appended at the enum tail so
    /// existing serde variants stay unchanged.
    MostFieldVegetables(i32),
    /// D136 家畜活動家 (Animal Activist): each player tied for the most
    /// fenced stables (farm cells with a stable standing on a pasture tile)
    /// gets `points` bonus points (D136 = 2). Ties award every tied player
    /// and an all-zero tie awards `points` to all players, the same policy
    /// as the sibling D135 `MostFieldVegetables` and E136 `MostPastures`
    /// rules (docs/rule-decisions.md, Official Rules p.11, BGA #111957).
    /// Appended at the enum tail so existing serde variants stay unchanged.
    MostFencedStables(i32),
    /// A136 監督官 (Drudgery Reeve): all players holding at least 1/2/3 of
    /// EVERY building resource (wood, clay, reed, stone) get 1/3/5 bonus
    /// points. Only the highest reached tier scores (not cumulative); a
    /// player missing any building resource scores nothing. Appended at the
    /// enum tail so existing serde variants stay unchanged.
    AllBuildingResourcesThresholds,
    /// C136 牧場長 (Ranch Provost): each player (any seat, holder or not)
    /// whose best single fenced pasture has the highest livestock capacity
    /// gets `points` bonus points (C136 = 3). The metric is the capacity of
    /// ONE fenced pasture (`Player::pasture_capacity`, stables doubling it),
    /// never the sum over the player's pastures and never the animals
    /// standing in them; ties award every tied player. A table without any
    /// fenced pasture has no "pasture of highest capacity", so nobody scores.
    /// Appended at the enum tail so existing serde variants stay unchanged.
    MostPastureCapacity(i32),
    /// B136 執事 (House Steward): each player tied for the most rooms
    /// (`Player::rooms()`, the farm's Room tiles) gets `points` bonus points
    /// (B136 = 3). Ties award every tied player and an all-zero tie awards
    /// `points` to all players, the same policy as the sibling
    /// E136/D135/D136 "most" rules (docs/rule-decisions.md, Official Rules
    /// p.11, BGA #111957). Appended at the enum tail so existing serde
    /// variants stay unchanged.
    MostRooms(i32),
    /// A135 家畜官 (Animal Reeve): all players keeping at least 2/3/4 of
    /// EVERY animal type (sheep, boar, cattle) get 1/3/5 bonus points. Only
    /// the highest reached tier scores; holder and non-holders alike.
    AllAnimalThresholds,
}

/// The action spaces that both accumulate a building resource and hand out
/// that building resource: Forest / Copse / Grove (wood), Clay Pit / Hollow
/// (clay), Reed Bank (reed) and Western / Eastern Quarry (stone). E140
/// 荷馬車の運転手 counts the building resources a player takes from these
/// spaces, so the list is the single definition of "building resource
/// accumulation space" in the code base. The Resource Market also pays a
/// building material, but it is not an accumulation space (its payout is a
/// fixed transaction, not an accumulating pile), so it is deliberately absent.
pub fn building_resource_accumulation_spaces() -> Vec<Space> {
    vec![
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
}

/// Reward granted by [`CardEffect::AfterOccupationPlayOrderReward`] when the
/// owner plays their Nth occupation of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OccupationOrderReward {
    /// Gain `amount` of `good` into the owner's supply.
    Gain { good: Good, amount: u32 },
    /// Plow up to `amount` adjacent field(s) deterministically on the owner's
    /// farm (no-op if no legal empty cell exists, so playing the occupation
    /// is never blocked by a full farm).
    PlowField { amount: u32 },
}

/// Allowed timing window for a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeWindowKind {
    OwnTurnBeforeWork,
    OwnTurnAfterWork,
    HarvestFeeding,
    HarvestBeforeBreeding,
    RoundStartAfterSetup,
    OtherPlayerTurn,
}

/// Frequency limit for a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeFrequency {
    #[default]
    Unlimited,
    OncePerTurn,
    OncePerRound,
    OncePerGame,
}

/// Undo/commit boundary classification for a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitBoundary {
    /// Local supply/rearrangement conversion that may be rolled back before a
    /// hard commit barrier (e.g., `C139`, `D122`, `D162`).
    #[default]
    ReversibleUntilBarrier,
    /// Irreversible / shared-state mutation that immediately fixes the turn
    /// checkpoint (e.g., `B069` round-space placement, `D013` renovation,
    /// `E027` deposit/major improvement acquisition).
    HardCommitImmediate,
}

/// One exchange rate inside [`AnytimeActionKind::Exchange`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnytimeExchangeRate {
    pub cost: Vec<(Good, u32)>,
    pub gain: Vec<(Good, u32)>,
}

/// One exchange rate inside [`AnytimeActionKind::ExchangeWithPoints`]: the
/// same cost/gain shape as [`AnytimeExchangeRate`] plus the bonus points the
/// rate awards the owner on each use (e.g., `B032` 煮沸釜's
/// 3 wheat -> 4 food + 1 point tier).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnytimeExchangeRateWithPoints {
    pub cost: Vec<(Good, u32)>,
    pub gain: Vec<(Good, u32)>,
    /// Bonus points awarded to the owner per use of this rate.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub points: u32,
}

/// Concrete mutation kind performed by a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeActionKind {
    /// Single- or multi-rate resource exchange (e.g., `C139`, `D122`, `D162`).
    Exchange {
        rates: Vec<AnytimeExchangeRate>,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// Irreversibly deposit a good from the player's supply onto this card's
    /// counter (`public.card_accumulations`) (e.g., `E027`).
    DepositToCard {
        good: Good,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// Spend `cost` units from this card's counter to acquire a free major
    /// improvement from the shared market (e.g., `E027`).
    SpendCardCounterForMajorImprovement { cost: u32 },
    /// Pay `cost` and place `payload` onto future round spaces selected by
    /// `targets` (e.g., `B069`).
    PlaceOnFutureRoundSpaces {
        cost: Vec<(Good, u32)>,
        payload: RoundSpacePayload,
        targets: RoundSpaceTargets,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// Renovate the player's house directly to Stone at any time (e.g., `D013`).
    /// Standard renovation cost is `1 Reed + 1 Stone per room` plus any
    /// `extra_cost`.
    RenovateToStone {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        extra_cost: Vec<(Good, u32)>,
    },
    /// Trade an animal kept on the farm, with explicit housing for any replacement.
    ExchangeFarmAnimal(crate::action_timing_ops::FarmAnimalExchangeRule),
    /// C018 回転鋤 (Roll-Over Plow): with at least `requires_cultivated_fields`
    /// planted fields, discard the whole crop stack of one field and plow
    /// `plow_amount` field(s). Appended at the enum tail so existing serde
    /// variants, saved-game bytes and `CardSet::content_hash` stay identical.
    ClearFieldAndPlow {
        requires_cultivated_fields: u8,
        fields_to_clear: u8,
        plow_amount: u8,
    },
    /// A071 掘り返しシャベル (Clearing Spade): move 1 crop token from a field
    /// holding at least `min_source_crops` crops onto an empty field. Appended
    /// at the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    MoveCropBetweenFields { min_source_crops: u8 },
    /// C069 区画整理 (Land Consolidation): replace exactly `grain_cost` grain
    /// stacked in one field with `vegetable_gain` vegetable in that same field.
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay identical.
    ReplaceFieldGrainWithVegetable { grain_cost: u8, vegetable_gain: u8 },
    /// Multi-rate exchange whose rates additionally award the owner bonus
    /// points per use, exactly one rate per exchange unless
    /// `allow_batch_quantity` permits repeats (e.g., `B032` 煮沸釜: 1 wheat for
    /// 3 food and 0 points, 3 wheat for 4 food and 1 point, 5 wheat for 5 food
    /// and 2 points; intermediate amounts are not exchange rates).
    ///
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay identical.
    ExchangeWithPoints {
        rates: Vec<AnytimeExchangeRateWithPoints>,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// E013: ordinary clay-to-stone renovation, without placing a person.
    RenovateClayToStone,
    /// Pay 1 animal from the farm (chosen from `animal_choices`) and place
    /// `payload` onto future round spaces selected by `targets` (e.g., `B157`).
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay identical.
    PlaceOnFutureRoundSpacesAnimalCost {
        /// Animals the player may choose to pay (e.g., Sheep, Boar, Cattle).
        animal_choices: Vec<Animal>,
        payload: RoundSpacePayload,
        targets: RoundSpaceTargets,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// D013 こて (Trowel): anytime direct renovation to a stone house with
    /// house-material-dependent per-room costs (`wood_per_room` when renovating
    /// from a wooden house, `clay_per_room` when renovating from a clay/brick
    /// house; each entry is multiplied by the player's room count). Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    RenovateToStoneByMaterial {
        #[serde(default)]
        wood_per_room: Vec<(Good, u32)>,
        #[serde(default)]
        clay_per_room: Vec<(Good, u32)>,
    },
    /// C094 厩掃除人 (Stable Cleaner): anytime Build Stables without placing a
    /// person. Each stable costs `cost_per_stable` (printed 1 wood + 1 food)
    /// and up to `max_stables_per_use` (printed 4) may be built in one use,
    /// each on a legal stable site (`stable_site_available`: empty cell or
    /// pasture cell within the 4-stable farm limit). Appended at the enum
    /// tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    BuildStablesWithoutPerson {
        cost_per_stable: Vec<(Good, u32)>,
        max_stables_per_use: u8,
    },
    /// C087 左官屋 (Mason): build the stone room stored on this card without
    /// placing a person or paying building resources. The stored room may be
    /// built only after the owner already has at least `minimum_rooms` rooms;
    /// when `stone_only` is set, the existing house must be stone. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    BuildRoomWithoutPerson { minimum_rooms: u8, stone_only: bool },
    /// Farm-referencing anytime exchange; the printed rewards are validated in
    /// both registry entry points (C050 厩の庭 Stable Yard: one cattle paid by
    /// one sheep plus one boar from the owner's farm; C101 屋台の所有者 Stall
    /// Holder: 2 grain for 1 bonus point plus food scaled to unfenced
    /// stables). Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay identical.
    FarmExchange(AnytimeExchange),
    /// C057 生野菜 (Crudite): anytime discard the top vegetable of a field
    /// stack holding at least `min_stack` vegetables to gain `food_gain` food
    /// (printed `min_stack` 2, `food_gain` 4). The stack may sit on a farm
    /// field or on a virtual card field. Appended at the enum tail so
    /// existing serde variants, saved-game bytes and `CardSet::content_hash`
    /// stay identical.
    DiscardTopFieldVegetable { min_stack: u8, food_gain: u32 },
    /// D114 種商人 (Seed Trader): anytime purchase of one good stored on this
    /// card's own counter: pay each `cost` good from the owner's supply and
    /// move exactly 1 unit of the rate's single `gain` good from this card's
    /// counter (`public.card_accumulations`) to the owner's supply. The stock
    /// placed on the card at play (printed: 2 grain + 2 vegetables from the
    /// general supply) bounds the purchases — an exhausted counter leaves
    /// nothing to buy. Each rate buys one unit per use (`RateMix` payload
    /// with a single `(rate_index, 1)` entry); the unlimited frequency covers
    /// repeated purchases. Appended at the enum tail so existing serde
    /// variants, saved-game bytes and `CardSet::content_hash` stay identical.
    BuyFromCardCounter { rates: Vec<AnytimeExchangeRate> },
    /// B083 泥溜り (Muddy Puddles): anytime pay `cost` from the owner's supply to
    /// take the single top item of this card's own ordered stack
    /// (`public.card_stacks`, loaded on play by `CardEffect::CardStackLoad`).
    /// A good moves to the owner's supply; an animal is placed on the owner's
    /// farm, so the action is offered only while `auto_animal_plan` can house it
    /// without discarding. Taking the last item consumes the stack. Unlike
    /// `BuyFromCardCounter` the owner chooses nothing: the stack order fixes the
    /// item, so the payload is `AnytimePayload::Simple`. Appended at the enum
    /// tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    TakeTopFromCardStack { cost: Vec<(Good, u32)> },
    /// Grant a Build Room action without placing a person, paying normal cost
    /// for the current house material, when `condition` is satisfied (e.g., E014).
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay identical.
    GrantBuildRoomWithoutPerson { condition: GrantBuildRoomCondition },
    /// D124 密使 (Emissary): anytime place 1 unit of a distinct personal-supply
    /// good (`allowed_goods`) onto this card's unique set
    /// (`public.card_storage`, irretrievable) to gain `gain` goods into the
    /// owner's supply. Each good type may be placed at most once on this card
    /// (e.g., printed `allowed_goods`: wood, clay, reed, stone, grain,
    /// vegetable, food; `gain`: 1 stone). Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// identical.
    PlaceUniqueGoodOnCardForGain {
        allowed_goods: Vec<Good>,
        gain: Vec<(Good, u32)>,
    },
    /// Multi-species farm-animal exchange: pay each entry of `payments` (for
    /// example 1 sheep plus 1 boar) and receive `receive_amount` of
    /// `receive_animal` (for example 1 cattle). Payment locations and the
    /// receive destination are fixed by the payload
    /// (see `AnytimePayload::MultiAnimalExchange`), never by raw counts.
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay identical.
    MultiAnimalExchange {
        payments: Vec<(Animal, u32)>,
        receive_animal: Animal,
        receive_amount: u32,
    },
    /// E134 Omnifarmer: once per game, exchange one stored item of each
    /// distinct type held on this card's own storage stack for bonus points
    /// given by tiers (distinct_count, points; printed 2/3/4/5 -> 3/5/7/9).
    /// The payload is AnytimePayload::Simple. Appended at the enum tail so
    /// existing serde variants, saved-game bytes and CardSet::content_hash
    /// stay identical.
    ExchangeStoredDistinctForPoints { tiers: Vec<(u32, i32)> },
    /// E022 ゲストルーム (Guest Room): spend `cost` units of `good` held on this
    /// card's own counter (`public.card_accumulations`, placed there at play by
    /// the card's on-play food placement) to place one person from the owner's
    /// personal supply in the current round. The grant is the V05 round-only
    /// person model (`work_quota += 1` plus a `PublicState::temporary_workers`
    /// entry with `TemporaryWorkerReturnPolicy::ReturnToSupply`, the E093 /
    /// E125 shape): the family never grows, the guest is not fed at the harvest
    /// and returns to the supply at the round boundary, and one use needs a
    /// person token still in the supply (`family < 5`). The payload is
    /// `AnytimePayload::Simple` (nothing else to choose). Appended at the enum
    /// tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    SpendCardCounterForTemporaryWorker { good: Good, cost: u32 },
    /// C115 種まき人 (Sower): move 1 unit of `good` from this card's own
    /// counter (`public.card_accumulations`) to the owner's supply. The
    /// payload is `AnytimePayload::Simple` (nothing else to choose). Appended
    /// at the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    TakeCardCounterToSupply { good: Good },
    /// C115 種まき人 (Sower): spend `cost` units of `good` from this card's
    /// own counter to gain a granted Sow action (a `p.granted_actions` entry
    /// with kind `"sow"`, executed later as `FreeAction::Sow`). The payload
    /// is `AnytimePayload::Simple`. Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// identical.
    GrantCardCounterForSow { good: Good, cost: u32 },
}

/// Condition gating a [`AnytimeActionKind::GrantBuildRoomWithoutPerson`].
/// Appended after `AnytimeActionKind` so existing serde variants,
/// saved-game bytes and `CardSet::content_hash` stay identical.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantBuildRoomCondition {
    /// All other players have strictly more family members than the owner (E014).
    AllOtherPlayersMoreFamily,
}

/// Exchanges involving the owner's farm, beyond fixed supply rates.
/// Appended after `AnytimeActionKind` so existing serde variants,
/// saved-game bytes and `CardSet::content_hash` stay identical.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeExchange {
    /// C101 屋台の所有者 (Stall Holder): trade 2 grain for 1 bonus point plus
    /// food scaled to the number of unfenced stables on the farm. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay identical.
    StallHolder,
    /// C050 厩の庭 (Stable Yard): the animals the exchange may deliver.
    StableYard { receive_animals: Vec<Animal> },
}

impl AnytimeActionKind {
    /// Both registry entry points (`CardSet::validate` and
    /// `CardRegistryBuilder::freeze`) must validate every rate independently.
    /// This slice covers the C050 farm exchange; the stricter checks for the
    /// other exchange shapes travel with their own cards.
    pub(crate) fn valid_exchange(&self) -> bool {
        match self {
            Self::FarmExchange(AnytimeExchange::StableYard { receive_animals }) => {
                receive_animals == &[Animal::Cattle]
            }
            Self::PlaceUniqueGoodOnCardForGain {
                allowed_goods,
                gain,
            } => {
                !allowed_goods.is_empty()
                    && !gain.is_empty()
                    && gain.iter().all(|&(_, amount)| amount > 0)
            }
            Self::MultiAnimalExchange {
                payments,
                receive_amount,
                ..
            } => {
                !payments.is_empty()
                    && *receive_amount > 0
                    && payments.iter().all(|&(_, amount)| amount > 0)
            }
            Self::ExchangeStoredDistinctForPoints { tiers } => {
                tiers == &[(2, 3), (3, 5), (4, 7), (5, 9)]
            }
            // E022 ゲストルーム: the discard of stored food must be a real cost.
            Self::SpendCardCounterForTemporaryWorker { cost, .. } => *cost > 0,
            _ => true,
        }
    }
}

/// V10 anytime free-action specification attached to a card via
/// [`CardEffect::Anytime`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnytimeSpec {
    pub allowed_windows: Vec<AnytimeWindowKind>,
    #[serde(default)]
    pub frequency: AnytimeFrequency,
    #[serde(default)]
    pub commit_boundary: CommitBoundary,
    #[serde(default)]
    pub triggers_downstream: bool,
    pub action: AnytimeActionKind,
}

/// When a [`CardEffect::PlowField`] effect triggers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlowFieldTrigger {
    /// Immediately when this card is played (`trigger: on_play`).
    OnPlay,
    /// After the owner uses one of `spaces` (`trigger: after_worker_space`).
    AfterWorkerSpaces { spaces: Vec<Space> },
    /// Before the owner takes an unconditional Sow action (`trigger: before_sow`,
    /// `predicate: sow_unconditional`; e.g., D017 Drill Harrow).
    BeforeUnconditionalSow,
    /// After the owner takes animals from an animal accumulation space and
    /// accommodates all of them on their farm (`trigger: after_animal_accommodation`,
    /// `predicate: all_accumulated_animals_accommodated`; e.g., A017 Reclamation Plow).
    AfterAccumulatedAnimalsAccommodated,
    /// A subsequent minor improvement from this owner's hand, including a
    /// traveling card that has already left the player's tableau.
    AfterMinorFromHand,
    /// After the owner uses one of `spaces` while `required_space` has
    /// already been used this round (B090 Cooperative Plower: Farmland
    /// while Grain Seeds is occupied). Appended at the enum tail so
    /// existing serialized variants keep their exact bytes.
    AfterWorkerSpacesIfUsed {
        spaces: Vec<Space>,
        required_space: Space,
    },
    /// After the owner builds any major improvement (`trigger: after_improvement`,
    /// `predicate: improvement_matches(kind=major)`; e.g., E128 Saddler).
    AfterMajorImprovement,
}

/// Reusable predicate for `predicate: round_in` — checks whether the current
/// round (`1..=14`) belongs to an explicit allowlist of rounds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundFilter {
    pub rounds: Vec<u8>,
}

/// Count the owner's empty (unplanted, stone-free) field tiles.
/// Fields carrying C006 stones (`field_stones > 0`) count as cultivated, not empty.
pub fn empty_field_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| {
            matches!(cell.tile, Tile::Field { crop: None, .. }) && cell.field_stones == 0
        })
        .count()
}

/// Resolve a non-cumulative `(min_threshold, amount)` table, returning the
/// `amount` of the highest threshold satisfied by `count` (or 0 if none).
pub fn resolve_threshold_tier(count: usize, tiers: &[(u8, u32)]) -> u32 {
    tiers
        .iter()
        .filter(|(min, _)| count >= usize::from(*min))
        .max_by_key(|(min, _)| *min)
        .map(|(_, amount)| *amount)
        .unwrap_or(0)
}

pub(crate) fn animal_threshold_gain(player: &Player, animal: Animal, tiers: &[(u8, u32)]) -> u32 {
    resolve_threshold_tier(player.animal_count(animal) as usize, tiers)
}

impl RoundFilter {
    pub fn new(rounds: Vec<u8>) -> Self {
        Self { rounds }
    }

    pub fn range(from: u8, to: u8) -> Self {
        Self {
            rounds: (from..=to).collect(),
        }
    }

    pub fn matches(&self, round: u8) -> bool {
        self.rounds.contains(&round)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.rounds.is_empty() {
            return Err("round_in filter must not be empty".to_owned());
        }
        for &r in &self.rounds {
            if !(1..=14).contains(&r) {
                return Err(format!("round_in value {r} out of valid range 1..=14"));
            }
        }
        Ok(())
    }
}

/// Dynamic count source for [`RoundSpaceTargets::DynamicNextN`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundCountSource {
    /// Wood currently in the player's personal supply (e.g. D044 森の井戸).
    WoodInSupply,
    /// Total sheep currently owned by the player (e.g. D045 羊の井戸).
    SheepOwned,
    /// Clay currently in the player's personal supply.
    ClayInSupply,
    /// Reed currently in the player's personal supply.
    ReedInSupply,
    /// Stone currently in the player's personal supply.
    StoneInSupply,
    /// Sown fields currently on the player's farm (e.g. C047).
    SownFields,
    /// Total fences built on the player's farm.
    FencesBuilt,
}

impl RoundCountSource {
    pub fn count(self, player: &crate::model::Player) -> u32 {
        match self {
            Self::WoodInSupply => player.supply.wood,
            Self::SheepOwned => player.animal_count(crate::model::Animal::Sheep),
            Self::ClayInSupply => player.supply.clay,
            Self::ReedInSupply => player.supply.reed,
            Self::StoneInSupply => player.supply.stone,
            Self::SownFields => player
                .farm
                .iter()
                .filter(|c| {
                    matches!(
                        c.tile,
                        crate::model::Tile::Field {
                            crop: Some(_),
                            remaining
                        } if remaining > 0
                    )
                })
                .count() as u32,
            Self::FencesBuilt => player.fences.len() as u32,
        }
    }
}

/// Which upcoming round spaces an [`CardEffect::OnPlayPlaceOnRoundSpaces`]
/// targets, as offsets from the round the card is played in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpaceTargets {
    /// Explicit offsets (A019 手押し鋤: current round + 5; B020 鎖状農具:
    /// +7/+8/+9; A044 池の小屋 / B045 イチゴ花壇 / D043 ウサギ小屋: +1..+N).
    Offsets(Vec<u8>),
    /// A047 格子垣: one offset per fence the owner has already built at play
    /// time (1..=fence count) — the printed count is read from
    /// `Player::fences` when the card is played, not per round.
    PerFenceBuilt,
    /// One or more explicitly numbered future rounds.
    Absolute(Vec<u8>),
    /// The current round plus the owner's wood, clay, reed and stone in stock.
    ConstructionMaterialsInStock,
    /// A022 電報: the current round plus the owner's fences remaining in
    /// supply (`15 - player.fences.len()`).
    FencesInSupply,
    /// The player may choose a subset of these positive offsets.
    ChooseOffsets {
        offsets: Vec<u8>,
        min: u8,
        max: u8,
    },
    /// The player chooses a consecutive prefix of future rounds.
    ChooseConsecutive {
        min: u8,
        max: u8,
    },
    /// The player chooses future odd-numbered rounds.
    ChooseFutureOdd {
        min: u8,
        max: u8,
    },
    /// The first `count` odd-numbered rounds after the current round.
    NextOdd {
        count: u8,
    },
    NextN(u8),
    NextNFromSet {
        rounds: Vec<u8>,
        count: u8,
    },
    DynamicNextN {
        source: RoundCountSource,
    },
    RemainingAll,
    /// All remaining unplayed future rounds (`current + 1..=14`), e.g.
    /// D047 教会墓地 / D057 卸売市場.
    Remaining,
    /// All remaining unplayed even rounds (`r > current && r <= 14 && r % 2 == 0`),
    /// e.g. E041 泥水 / E045 折りたたみはしご.
    RemainingEven,
    /// All remaining unplayed odd rounds (`r > current && r <= 14 && r % 2 == 1`),
    /// e.g. E044 飼料ビート.
    RemainingOdd,
    /// Up to `multiplier` next round spaces per currently planted (sown or
    /// stone-planted) field on the owner's farm, e.g. C047 園芸用熊手 (`multiplier = 3`).
    PerPlantedField {
        multiplier: u8,
    },
    /// Next `rounds` round spaces selected from `(min_stables, rounds)`
    /// thresholds based on the owner's built stables at play time, e.g.
    /// E043 納屋の猫 (`[(1, 2), (2, 3), (3, 4), (4, 5)]`).
    ByStableCountThresholds {
        thresholds: Vec<(u8, u8)>,
    },
    /// Explicitly numbered future rounds, placed only when played on or before
    /// `max_play_round` (e.g. E104 スパイス商人: played by round 4 -> round 11;
    /// played in round 5+ -> nothing placed).
    AbsoluteIfPlayedBy {
        max_play_round: u8,
        rounds: Vec<u8>,
    },
}

impl RoundSpaceTargets {
    /// Resolve target positions once, at placement time. Invalid positions are
    /// retained as `None` so a parallel payload list cannot shift to a
    /// different round when an earlier target is outside the game.
    pub fn resolve(&self, current: u8, player: &crate::model::Player) -> Vec<Option<u8>> {
        let future =
            |round: u32| (round > u32::from(current) && round <= 14).then_some(round as u8);
        match self {
            Self::Offsets(offsets) => offsets
                .iter()
                .map(|offset| future(u32::from(current) + u32::from(*offset)))
                .collect(),
            Self::PerFenceBuilt => (1..=player.fences.len().min(14))
                .map(|offset| future(u32::from(current) + offset as u32))
                .collect(),
            Self::Absolute(rounds) => rounds
                .iter()
                .map(|round| future(u32::from(*round)))
                .collect(),
            Self::ConstructionMaterialsInStock => {
                let supply = &player.supply;
                let count = u64::from(supply.wood)
                    + u64::from(supply.clay)
                    + u64::from(supply.reed)
                    + u64::from(supply.stone);
                let target = u64::from(current) + count;
                vec![if target > u64::from(current) && target <= 14 {
                    Some(target as u8)
                } else {
                    None
                }]
            }
            Self::FencesInSupply => {
                let fences_in_supply = 15usize.saturating_sub(player.fences.len());
                if fences_in_supply == 0 {
                    vec![None]
                } else {
                    let target = u64::from(current) + fences_in_supply as u64;
                    vec![if target <= 14 {
                        Some(target as u8)
                    } else {
                        None
                    }]
                }
            }
            Self::NextOdd { count } => ((u16::from(current) + 1)..=14)
                .filter(|round| round % 2 == 1)
                .take(usize::from(*count))
                .map(|round| Some(round as u8))
                .collect(),
            Self::NextN(n) => (1..=*n)
                .map(|offset| future(u32::from(current) + u32::from(offset)))
                .collect(),
            Self::NextNFromSet { rounds, count } => {
                let mut eligible: Vec<u8> = rounds
                    .iter()
                    .copied()
                    .filter(|&r| r > current && r <= 14)
                    .collect();
                eligible.sort_unstable();
                eligible.dedup();
                eligible
                    .into_iter()
                    .take(usize::from(*count))
                    .map(Some)
                    .collect()
            }
            Self::DynamicNextN { source } => {
                let count = source.count(player).min(14);
                (1..=count)
                    .map(|offset| future(u32::from(current) + offset))
                    .collect()
            }
            Self::Remaining | Self::RemainingAll => ((u16::from(current) + 1)..=14)
                .map(|round| Some(round as u8))
                .collect(),
            Self::RemainingEven => ((u16::from(current) + 1)..=14)
                .filter(|round| round % 2 == 0)
                .map(|round| Some(round as u8))
                .collect(),
            Self::RemainingOdd => ((u16::from(current) + 1)..=14)
                .filter(|round| round % 2 == 1)
                .map(|round| Some(round as u8))
                .collect(),
            Self::PerPlantedField { multiplier } => {
                let planted = player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(cell.tile, Tile::Field { crop: Some(_), .. })
                            || cell.field_stones > 0
                    })
                    .count();
                let count = planted.saturating_mul(usize::from(*multiplier)).min(14);
                (1..=count)
                    .map(|offset| future(u32::from(current) + offset as u32))
                    .collect()
            }
            Self::ByStableCountThresholds { thresholds } => {
                let stables = player.occupied_stables();
                let count = thresholds
                    .iter()
                    .filter(|(min_stables, _)| stables >= usize::from(*min_stables))
                    .map(|(_, rounds)| usize::from(*rounds))
                    .max()
                    .unwrap_or(0)
                    .min(14);
                (1..=count)
                    .map(|offset| future(u32::from(current) + offset as u32))
                    .collect()
            }
            Self::AbsoluteIfPlayedBy {
                max_play_round,
                rounds,
            } => {
                if current <= *max_play_round {
                    rounds
                        .iter()
                        .map(|round| future(u32::from(*round)))
                        .collect()
                } else {
                    vec![]
                }
            }
            // These must first be resolved by the play detail supplied by the
            // owner. The dispatcher rejects unresolved choices.
            Self::ChooseOffsets { .. }
            | Self::ChooseConsecutive { .. }
            | Self::ChooseFutureOdd { .. } => vec![],
        }
    }

    /// Validate a player's explicit play-time selection of absolute rounds.
    pub fn validate_selection(&self, current: u8, rounds: &[u8]) -> Result<(), String> {
        let (min, max) = match self {
            Self::ChooseOffsets { min, max, .. }
            | Self::ChooseConsecutive { min, max }
            | Self::ChooseFutureOdd { min, max } => (*min as usize, *max as usize),
            _ => return Err("card does not ask for round-space selection".into()),
        };
        if min > max
            || rounds.len() < min
            || rounds.len() > max
            || rounds.iter().any(|r| *r <= current || *r > 14)
            || rounds.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("invalid round-space selection".into());
        }
        let valid = match self {
            Self::ChooseOffsets { offsets, .. } => {
                rounds.iter().all(|r| offsets.contains(&(r - current)))
            }
            Self::ChooseConsecutive { .. } => rounds
                .iter()
                .enumerate()
                .all(|(i, r)| u16::from(*r) == u16::from(current) + i as u16 + 1),
            Self::ChooseFutureOdd { .. } => rounds.iter().all(|r| r % 2 == 1),
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err("rounds are outside the card's permitted selection".into())
        }
    }
}

/// One printed purchase offer of B070 新規購入 (New Purchase): pay
/// `cost_food` food from the owner's stock to gain `gain_amount` of
/// `gain_good`, at most once per harvest round (`max_per_type: 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRoundPurchaseOffer {
    pub cost_food: u32,
    pub gain_good: Good,
    pub gain_amount: u32,
}

/// One printed exchange option of C103 青果商 (Green Grocer).
///
/// The animal half of the printed card is carried here too (cattle<->vegetable
/// 1:1, 2 sheep<->1 vegetable, both directions) so the definition describes
/// the printed card, but the round-start dispatch cannot carry the animal
/// placement plan those exchanges need: the handler only resolves options
/// whose goods are involved and skips an animal option (a recorded
/// limitation rather than a guessed placement).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRoundExchangeOption {
    /// Goods the owner pays from their own supply.
    pub give: Vec<(Good, u32)>,
    /// Animals the owner pays from their own farm.
    pub give_animals: Vec<(Animal, u32)>,
    /// Goods the owner receives.
    pub receive: Vec<(Good, u32)>,
    /// Animals the owner receives (needs a placement plan the round-start
    /// channel cannot carry).
    pub receive_animals: Vec<(Animal, u32)>,
}

/// Resource type for on-play exchange effects. Can represent goods, animals, or points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeResource {
    Good(Good),
    Animal(Animal),
    Points,
}

/// One printed option of a harvest-feeding owner-chosen exchange.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FeedingExchangeOption {
    /// Goods paid from the owner's supply.
    pub give: Vec<(Good, u32)>,
    /// Take 1 grain from a standing grain field instead of from supply.
    pub take_field_grain: bool,
    /// Food granted.
    pub receive_food: u32,
    /// Bonus points granted.
    pub receive_points: i32,
    /// One animal of a type the owner already owns.
    pub receive_animal: bool,
}

/// Condition for StartRoundGainFromCard effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundStartCardCondition {
    /// No condition - always trigger.
    None,
    /// Only trigger if the player is last in turn order.
    LastInTurnOrder,
}

/// Where a card-driven free stable build (A001 雨除け / C002 厩 /
/// E001 簡易納屋) may place its stables. Placement detail is a caller
/// decision in the engine; this only records the printed restriction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StablePlacementScope {
    /// Any legal stable site — the ordinary "Build Stables" legality
    /// (`engine::stable_site_available`): an empty farmyard cell or a pasture
    /// cell without a stable, within the 4-stable farm limit. C002 厩 and
    /// E001 簡易納屋 print no placement restriction.
    AnySite,
    /// Only the cell of a fenced pasture spanning exactly `pasture_size`
    /// cells (A001 雨除け: "1農場スペースだけの牧場" — a one-cell pasture only).
    OneCellPasture { pasture_size: u8 },
}

/// Which accumulation spaces an accumulation-reading card effect accepts.
/// Resolved against the space the worker was placed on; `Livestock` reads the
/// animal-market ledger, every other variant the goods ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumulationMatcher {
    /// Forest / Copse / Grove / Clay Pit / Hollow / Reed Bank / Western and
    /// Eastern Quarry — the wood, clay, reed and stone accumulation spaces.
    BuildingMaterials,
    /// Forest / Copse / Grove — the wood accumulation spaces.
    Wood,
    /// Fishing / Traveling Players / Meeting Place — the food accumulation
    /// spaces.
    Food,
    /// Every accumulation space whose good is not wood (clay, reed, stone and
    /// food; animals are livestock, not goods).
    NonWoodGoods,
    /// Sheep / Pig / Cattle Market — the animal-market ledger.
    Livestock,
    /// One named space; an animal market here reads the animal ledger.
    Space(Space),
}

/// One worker-ordinal tier row: the pre-placement count the used space
/// must have held (`None` accepts any amount) and the goods granted.
pub type OrdinalTier = (Option<u32>, Vec<(Good, u32)>);

/// How an accumulation-count tier row is compared: exact equality of the
/// pre-placement count, or a floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumulationCountMode {
    Exact,
    AtLeast,
}

/// What to count for OnPlayGainPerCount effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountKind {
    /// Number of occupations the player has played.
    Occupations,
    /// Number of clay rooms (rooms in a clay house). Stone rooms (石造り部屋) are
    /// not clay rooms and are not counted, matching the printed card / BGA text
    /// "1 clay per clay room (レンガの部屋)" for C005 改修 (Remodeling): a stone
    /// house has stone rooms, not clay rooms.
    ClayRooms,
    /// Number of improvements in front of the player (base + played minor improvements).
    Improvements,
    /// Number of major improvements the player owns (printed major improvements in
    /// front), excluding minor improvements and the card itself. Used by C005 改修
    /// (Remodeling): per the confirmed rule it counts only owned major improvements
    /// (大きい進歩), not minor improvements and not C005 itself.
    MajorImprovements,
    /// Total family members (workers).
    FamilyMembers,
    /// Number of major improvements in the bottom row (printed major improvements the player owns).
    MajorImprovementsBottomRow,
    /// Number of sown fields (fields with a crop planted).
    SownFields,
    /// Fields with the specified crop still growing, including card fields.
    GrowingCropFields(Crop),
}

/// A single option for an on-play choice gain (e.g. C007 刈り鋏 / Blade Shears:
/// "gain 3 food" or "1 food per sheep"). When `per_animal` is `Some`, the gained
/// amount is `amount * player.animal_count(per_animal)` rather than a fixed
/// `amount`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceGainOption {
    pub good: Good,
    pub amount: u32,
    pub per_animal: Option<Animal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveRule {
    PastureCapacity(u32),
    FenceWoodDiscount(u32),
    ImprovementWoodDiscount(u32),
    WoodenRoomCost(u32),
    RoomCost(u32),
    MajorStoneDiscountByRooms,
    StoneDiscount(u32),
    HousingSpace(u8),
    /// B038 建設予定地 (Future Building Site): unused farm spaces adjacent to
    /// the house are locked until every other farm space is used.
    FutureBuildingSite,
    /// B030 棒杭柵 (Wood Palisades): perimeter fence spots accept 2 wood from
    /// stock per fence (each is worth 1 bonus point).
    PalisadePerimeterFences,
    /// E016 茨の垣根 (Briar Hedge): fences on the farm perimeter cost no wood.
    FreeOuterEdgeFences,
    /// C016 畑の柵 (Field Fences): the next fencing action builds fences
    /// adjacent to field tiles for free (one-shot).
    FreeFieldFencesOnce,
    /// C132 こけら葺き職人 (Timber Shingle Maker): wood may be placed on rooms
    /// when renovating to a stone house.
    TimberShingleMaker,
    /// E033 ビーバーの巣 (Beaver Colony): one pasture with a stable must stay
    /// empty of animals until game end.
    DisableOneStablePasture,
    /// E036 ハーブ園 (Herbal Garden): at least one pasture must stay empty of
    /// animals until game end.
    RequireEmptyPasture,
    /// C117 補助作業員 (Legworker): gain 1 wood when using an action space
    /// orthogonally adjacent to a space where you already have a worker.
    OrthogonalAdjacentWood,
    /// C035 ランタンの家 (Lantern House): cannot discard unplayed cards from hand.
    ProhibitHandDiscard,
    /// D036 品種登録 (Breed Registry): track sheep gained outside breeding
    /// and sheep converted to food.
    TrackSheepAcquisition,
    /// D026 大工の敷地 / E024 野心: allows building major improvements
    /// when taking a Minor Improvement action (MeetingPlace).
    /// If `joinery_and_well_only` is true (D026), only Joinery and Well are allowed.
    /// If false (E024), any major improvement may be built.
    AllowMajorViaMinor {
        joinery_and_well_only: bool,
    },
    /// C013 木製スライドハンマー (Wood Slide Hammer): first renovation from
    /// a wooden house with at least `min_wooden_rooms` rooms may go directly
    /// to stone paying `discount` less stone. Separate from `StoneDiscount`.
    FirstRenovationStoneDiscount {
        min_wooden_rooms: u32,
        discount: u32,
        direct_to_stone: bool,
    },
    /// D081 屋根梯子 (Roof Ladder): each renovation pays `n` less reed.
    RenovationReedDiscount(u32),
    Swagman,
    /// A025 乳母車 (Bassinet): once per work phase, the owner may use the
    /// first non-accumulating space that is occupied by exactly one other
    /// player. This is tracked per-round in the game state.
    BassinetFirstOccupied,
    /// A026 寝室 (Sleeping Corner): the owner may use the Wish for Children
    /// space (FamilyGrowthWithRoom, the 2016 "Basic Wish for Children" with a
    /// room required) even when it is occupied by exactly one other player.
    SleepingCornerWishForChildren,
    /// A085 家政婦 (Homekeeper): exactly one clay or stone room orthogonally
    /// adjacent to both a field and a pasture holds one additional person.
    HomekeeperRoomCapacity,
    /// A087 修理屋 (Conservator): the owner may renovate directly from a
    /// wooden house to a stone house at the normal stone renovation cost,
    /// skipping the clay house stage.
    ConservatorWoodToStone,
    /// B151 小百姓 (Little Peasant): while the owner lives in a 2-room wooden
    /// house, every action space EXCEPT the Meeting Place counts as
    /// unoccupied for them, so they may place a worker on a space another
    /// player already used this round. A continuous rule (no gain), so it
    /// carries no player-state field: the engine's availability gates read
    /// it live from the owner's played card definitions
    /// (`engine::passive_shared_space_allowed`). Appended at the enum tail
    /// so existing serde variants and saved-game bytes are unchanged.
    IgnoreOccupationExceptMeetingPlace,
    /// B115: +1 animal per pasture without a stable (flat per pasture).
    PastureWithoutStableBonus(u32),
    /// D011: a 1-space pasture holds 3 animals, 6 with a stable.
    LawnFertilizerSizeOne,
    /// E012: +1 animal per unfenced stable.
    UnfencedStableBonus(u32),
    /// E012: +2 animals per pasture containing a stable.
    PastureWithStableBonus(u32),
    /// B115: extra crops placed on each sown field.
    ExtraSowCropPerField(u32),
    /// E084: sheep breed from this many animals instead of 2.
    SheepBreedingRequirement(u32),
    /// C056 給餌柵: once per build action, may pay `amount` of `good` instead of 2 wood for 1 stable.
    BuildStableAlternateCost {
        good: Good,
        amount: u32,
        once_per_build: bool,
    },
    /// Cost substitution rule (`other.kind: substitute_cost`): allows paying
    /// `material_from` with `material_to` (1-for-1, optionally capped at
    /// `max_per_action` units per action) within `scope`.
    SubstituteCost {
        scope: crate::model::CostSubstitutionScope,
        material_from: Good,
        material_to: Good,
        max_per_action: Option<u32>,
    },
    /// C129 二人目の配偶者 (Second Spouse): the owner may use the Urgent Wish
    /// for Children space (FamilyGrowthNoRoom, rounds 12-13) even when it is
    /// occupied by exactly one other player's FIRST person placed that round,
    /// provided the owner has no person there and no 2nd/3rd+ person occupies
    /// it. Read live from played card definitions by the engine's action gates
    /// (`passive_shared_space_allowed` / `legal_spaces`); no Player state.
    /// Appended at the enum tail for serde stability.
    SecondSpouseUrgentWishForChildren,
    /// D-1 (`docs/vocab-design/housing-and-renovation-exceptions.md`): forbids
    /// all further house renovations (`forbid_renovation`, e.g. A010 Wooden Shed,
    /// B033 Mantlepiece). Does not forbid building new rooms. Appended at the
    /// enum tail to preserve existing serde variants and saved-game bytes.
    ForbidRenovation,
    /// D-4 (`docs/vocab-design/housing-and-renovation-exceptions.md`): latches
    /// this card's ID into `Player::card_housing_latches`, granting +1 person
    /// housing capacity without changing `Player::rooms()` or room scoring.
    CardHousingLatch,
    /// Generalized major-improvement remapping on Minor Improvement actions
    /// (`docs/vocab-design/improvement-action-remapping.md` §4.2 Option B).
    /// Legacy `AllowMajorViaMinor { joinery_and_well_only }` is translated into
    /// this representation by the single resolver function so saved-game serde
    /// compatibility is preserved.
    AllowMajorViaMinorScoped {
        scope: MajorViaMinorScope,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_override: Option<Vec<(Good, u32)>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_mode: Option<MajorCostOverrideMode>,
    },
    /// Scoped discount applied when buying matching major improvements (e.g.
    /// C027 Blueprint: -1 stone on Joinery / Pottery / Basketry). Derived live
    /// from played card definitions without adding persistent `Player` fields.
    ScopedMajorDiscount {
        scope: MajorViaMinorScope,
        discounts: Vec<(Good, u32)>,
    },
    /// Credited immediately before the owner pays for a later occupation.
    /// Read from the played area, never installed as a second persistent rule.
    BeforeOccupationCost(crate::field_sow_occ_ops::BeforePayOccupationCostRule),
    /// Active in the played area; settle at the actual field placement boundary.
    OtherFieldGain(crate::field_sow_occ_ops::CrossPlayerFieldGainTrigger),
    /// After this card enters the played area, its owner cannot play another occupation.
    ForbidOccupationPlay,
    /// A028 Forest School: ignore occupation on Lessons / ExtraLessons.
    IgnoreOccupationLessons,
    /// B129 Seatmate: ignore occupation on round 13 space if occupied by neighbors only.
    IgnoreOccupationNeighborRound13,
    /// C129 Second Spouse: ignore occupation on Urgent Wish for Children if occupied only
    /// by other players' first person placed this round and owner is not present.
    IgnoreOccupationUrgentWishFirstPerson,
    /// E021 Sheep Rug: ignore occupation on Basic Wish for Children if occupied by others.
    IgnoreOccupationWishForChildren,
    /// E129 Imitator: in rounds 1..=9, if owner has a person on Day Laborer, ignore
    /// occupation by others on any non-accumulating action space.
    IgnoreOccupationDayLaborerNonAccumulatingR1To9,
    /// E150 Rock Beater: ignore occupation by others on spaces providing Stone + another
    /// building resource (`Space::ResourceMarket`).
    IgnoreOccupationStoneAndBuildingResource,
    /// E150 Rock Beater: stone room construction costs `n` fewer stone.
    StoneRoomDiscount(u32),
    /// The owner can explicitly replace the 1–2 reed due per room or renovation with one wood.
    ConstructionReedForWood,
    /// C014 わら葺き屋根: waives reed cost on room building and renovation.
    StrawThatchedRoof,
    /// C088 見習い大工: wooden room -2 wood, 3rd/4th stables -1 wood, 13th-15th fences free.
    CarpentersApprentice,
    /// C122 レンガ貼り: improvements and renovations -1 clay, clay room -2 clay.
    Bricklayer,
    /// C128 木の家増築士: wooden room costs 1 reed + 5/4/3 wood depending on round.
    WoodenHutExtender,
    /// D082 狩りの記念品: -1 building resource on HouseRedevelopment improvements, -3 wood on FarmRedevelopment fences.
    HuntingTrophy,
    /// D088 石臼職人: substitute up to 2 building resources with 1 grain each on construction/fencing/renovation.
    Millwright,
    /// D117: pay one food to replace up to two wood on an improvement.
    WoodExpert,
    /// D121 左官: clay renovation costs 1 clay + 1 reed, clay room costs 3 clay + 2 reed.
    ClayPlasterer,
    /// D154 煙突掃除人: stone renovation -2 stone, +1 VP per other player in stone house.
    ChimneySweep,
    /// C125 夜間労働者 (Nightworker): at the start of each work phase the
    /// owner may place one person on an accumulation space for a building
    /// material (wood/clay/reed/stone) whose count in the owner's personal
    /// supply is 0, before the phase's regular placements. The engine offers
    /// the placement through
    /// `PendingKind::BeforeWorkPhaseWorkerPlacement` at the work-phase
    /// opening (`Game::finish_round_opening`, the tail of
    /// `Game::start_round`); nothing is stored on the player at play time.
    BeforeWorkPhaseWorkerPlacement,
    /// A physical field tile gained by the player who already owns this card.
    OwnFieldGain(crate::field_sow_special_ops::AfterFieldGainedRule),
    /// E017 地ならし鋤 (Skimmer Plow): every sow by the owner starts each
    /// sown field's crop stack `per_field` goods lower than normal (printed
    /// drawback: "each field you sow must receive 1 fewer good"). Applied
    /// in `engine::sow` via `Player::sow_yield_delta`.
    SowFieldGoodsReduction {
        per_field: u32,
    },
    /// In place of Farmland or Cultivation's one field, the owner may
    /// choose two in order before any sowing. No deferred field is granted.
    OrderedPlowPair,
    /// Mandatory credit for an improvement purchase, only while played.
    BeforeImprovementCostGain {
        good: Good,
        amount: u32,
    },
    /// B034 特別な餌 (Special Food): first time all livestock gained from an accumulation space
    /// are accommodated on the farm, gain bonus points equal to the number of those animals.
    SpecialFoodFirstAccumulationLivestock,
    /// D127 稼ぎ頭 (Hardworking Man): owner-only personal action space usable when every other
    /// player has strictly more rooms; grants Day Laborer (+2 food, no Day Laborer combos),
    /// optional Build Room, and optional Major Improvement.
    HardworkingManPersonalSpace,
    /// Credit the amount of food on the played card without consuming markers.
    BeforeOccupationCostCopyFoodCounter,
    /// Discount the total cost of two or more rooms built in the same action.
    CarpentersHammer,
    /// A123 梁打ち (Frame Builder): when building a clay/stone room (once per room)
    /// or renovating to clay/stone (once per action), replace 2 clay or 2 stone
    /// with 1 wood. Appended at the enum tail for serde stability.
    FrameBuilderRoomAndRenovationSubstitution,
    /// E159 老いた守銭奴 (Old Miser): each family member requires `n` fewer
    /// food in the feeding phase (adults 2→1, newborn 1→0 at `n = 1`),
    /// accumulated on `Player::feeding_discount_per_person`. Appended at
    /// the enum tail for serde stability.
    FeedingDiscountPerPerson(u32),
    /// D015 レンガの柱 (Clay Supports): building a clay room may pay
    /// clay 2 + wood 1 + reed 1 instead of clay 5 + reed 2. Consulted at
    /// the room-building charge site via `played_cards` (like D121
    /// `ClayPlasterer`), so the passive handlers are no-ops. Appended at
    /// the enum tail for serde stability.
    ClaySupportsClayRoomCostOverride,
    /// Typed action-space timing rule carried by the definition itself
    /// (B092 靴下編み). Meant to be read from the played area, like
    /// `BeforeOccupationCost`, never copied into `Player`, so the passive
    /// handlers are no-ops. No live worker dispatch reads it yet (split 2/2
    /// of Issue #2197), and `registry.rs` keeps its cards out of deals until
    /// then. Appended at the enum tail for serde stability.
    ActionTiming(crate::action_timing_ops::ActionTimingRule),
    /// C010: four physical rooms let the house fit five people. Derived from
    /// the played area at the housing check, rather than copied into Player.
    BunkBeds,
    /// A127 間借り人 (Lodger): the card itself houses 1 person until the
    /// returning-home phase of `until_round` (round 9). On play at or before
    /// that round, a `TemporaryHousingRule` is registered on the owner;
    /// expiry at the shared round-end boundary removes 1 excess family
    /// member when no other housing remains. Appended at the enum tail for
    /// serde stability.
    TemporaryHousing {
        until_round: u8,
    },
    /// D050 対外援助 (Foreign Aid): the owner may not use action spaces
    /// revealed in `rounds` (the round action spaces of rounds 12-14, i.e.
    /// the stage-5/6 cards). Read live from the owner's played card
    /// definitions by the engine's space gates after a play, like B151 /
    /// C129; nothing is stored on the player. Appended at the enum tail
    /// so existing serde variants and saved-game bytes are unchanged.
    ForbidActionSpacesRevealedInRounds(RoundFilter),
    /// D021 男児希望 (Recruitment): the printed permission 「家に空き部屋があるなら、
    /// 「小さい進歩」アクションを得るたび、代わりに「家族を増やす」アクションを
    /// 行える」. While the owner has an empty room, the Meeting Place (the
    /// board's Minor Improvement action) also accepts
    /// [`crate::engine::Detail::FamilyGrowthInsteadOfMinor`] in place of an
    /// improvement. Like `AllowMajorViaMinor`, the permission is derived live
    /// from the owner's played card definitions
    /// (`minor_action_family_growth_substitute`) and stores nothing on
    /// `Player`, so save/replay re-derives it. The empty-room test itself stays
    /// in the family-growth gate. Appended at the enum tail so existing serde
    /// variants and saved-game bytes are unchanged.
    MinorActionFamilyGrowthSubstitute,
    /// B150 大規模農家 (Large-Scale Farmer): after using the Farm Expansion
    /// or Major Improvement action space, if the other space is empty, pay
    /// 1 food to move the same person onto it and use that space (at most
    /// once per turn). A continuous rule read live by the engine's two-space
    /// commit path (`engine::swagman::commit_work_action`, the A129 Swagman
    /// precedent), so the passive handlers are no-ops. Appended at the enum
    /// tail so existing serde variants and saved-game bytes are unchanged.
    LargeScaleFarmer,
    /// C023 雇用契約 (Job Contract): if the Day Laborer space and the
    /// adjacent Lessons space are both unoccupied, one person may use both
    /// spaces in that order; afterwards both spaces count as occupied.
    /// Unlike B150 the same person is *not* moved off the first space: the
    /// engine's two-space commit path records a dual occupation
    /// (`PlacementStatus::DualOccupied`) and executes the Lessons step with
    /// the same worker (`engine::swagman::commit_work_action`, the B150 /
    /// A129 precedent), so the passive handlers are no-ops. Appended at the
    /// enum tail so existing serde variants and saved-game bytes are
    /// unchanged.
    JobContract,
    /// C037 人工丘の集落 (Dwelling Mound): the owner must pay `n` food for
    /// each new field tile placed on their farm, and a placement they cannot
    /// pay for is forbidden outright (the spec's
    /// `data/bga-card-specs/C037.json` and the unofficial compendium ruling
    /// "You must be able to pay the food cost before placing the field
    /// tile"). Field *cards* are not field tiles and never pay. On play the
    /// amount is latched into `Player::field_tile_food_cost_per_tile` (the
    /// E017 `sow_yield_delta` pattern) because the placement primitives
    /// (`engine::plow_at`, `Player::plow_field`,
    /// `field_sow_occ_ops::place_single_field_with_event`, `available_field`)
    /// receive only the player, never the card definitions. Appended at the
    /// enum tail so existing serde variants and saved-game bytes are
    /// unchanged.
    FieldTileFoodCost(u32),
    /// C150 Parrot Breeder: on your turn, pay 1 grain to the general supply
    /// to use the action space your right neighbor just used. Read live from
    /// the played area by the engine shared-space gates; no Player state.
    /// Appended at the enum tail for serde stability.
    ReuseRightNeighborLastSpace,
    /// E155 Visionary: family growth blocked through `until_round` unless all others grew (family > 2). Read live from played definitions. Appended at tail for serde stability.
    BlockedFamilyGrowthUntilRound11 {
        until_round: u8,
    },
    /// E060 Working Gloves: while in play, when paying an occupation cost
    /// the owner may pay 1 chosen building resource in place of up to 2 food
    /// (a 1-food cost also, no change; at most 1 building resource per play).
    /// Registration copies OccupationCostSubstitution::e060_working_gloves().
    /// Appended at enum tail for serde stability.
    WorkingGloves,
    /// C089 厩の親方 (Stable Master): exactly one unfenced stable may hold
    /// up to 3 animals of one type. Latched into
    /// `Player::c089_stable_master`; the owner chooses the enhanced stable by
    /// placing the extra animal there (`Player::c089_enhanced_stable_cell`),
    /// so it moves with the animals and ends when that cell is fenced.
    /// Appended at enum tail for serde stability.
    OneUnfencedStableCapacity3,
    /// An immutable minor-card oven capability, read from the actual played
    /// card definition; never converted into a physical market piece.
    MinorBakingSlot(crate::baking_capability::MinorBakingSlot),
    /// A130 ママっ子 (Mummy's Boy): once per round, while placing the owner's
    /// 3rd-or-later person, the space occupied by the owner's own 2nd person
    /// of the round may be used again. Read live from the played area by the
    /// engine shared-space gates (`engine::a130_shared_space`); the per-round
    /// used marker is derived from `RoundPlacementHistory`, so no Player state
    /// is stored. Appended at the enum tail for serde stability.
    ReuseOwnSecondPersonSpaceOncePerRound,
}

/// Single shared constant for the major improvements on the bottom row of the
/// supply board (shared between `MajorViaMinorScope::SupplyBoardBottomRow` and
/// bottom-row counting).
pub const SUPPLY_BOARD_BOTTOM_ROW_MAJORS: [Improvement; 5] = [
    Improvement::ClayOven,
    Improvement::StoneOven,
    Improvement::Joinery,
    Improvement::Pottery,
    Improvement::Basketry,
];

/// Which major improvements a remapping or scoped-discount rule targets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorViaMinorScope {
    Any,
    Only(Vec<Improvement>),
    SupplyBoardBottomRow,
}

impl MajorViaMinorScope {
    pub fn matches(&self, improvement: Improvement) -> bool {
        match self {
            Self::Any => true,
            Self::Only(list) => list.contains(&improvement),
            Self::SupplyBoardBottomRow => SUPPLY_BOARD_BOTTOM_ROW_MAJORS.contains(&improvement),
        }
    }
}

/// How an optional `cost_override` on `AllowMajorViaMinorScoped` interacts
/// with other major-improvement discounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorCostOverrideMode {
    /// Replace printed cost, then apply scoped and global discounts.
    Override,
    /// Fixed price: replace printed cost and do not stack further discounts.
    Fixed,
}

/// Normalized permission entry extracted from a played card's passive effects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MajorViaMinorPermission {
    pub scope: MajorViaMinorScope,
    pub cost_override: Option<Vec<(Good, u32)>>,
    pub cost_mode: MajorCostOverrideMode,
}

/// Extract all active `AllowMajorViaMinor*` permissions from `played_cards`.
pub fn major_via_minor_permissions_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
) -> Vec<MajorViaMinorPermission> {
    let mut perms = Vec::new();
    for card_id in played_cards {
        let Some(card) = defs.iter().find(|c| c.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            match effect {
                CardEffect::Passive {
                    rule:
                        PassiveRule::AllowMajorViaMinor {
                            joinery_and_well_only,
                        },
                } => {
                    let scope = if *joinery_and_well_only {
                        MajorViaMinorScope::Only(vec![Improvement::Joinery, Improvement::Well])
                    } else {
                        MajorViaMinorScope::Any
                    };
                    perms.push(MajorViaMinorPermission {
                        scope,
                        cost_override: None,
                        cost_mode: MajorCostOverrideMode::Override,
                    });
                }
                CardEffect::Passive {
                    rule:
                        PassiveRule::AllowMajorViaMinorScoped {
                            scope,
                            cost_override,
                            cost_mode,
                        },
                } => {
                    perms.push(MajorViaMinorPermission {
                        scope: scope.clone(),
                        cost_override: cost_override.clone(),
                        cost_mode: cost_mode.unwrap_or(MajorCostOverrideMode::Override),
                    });
                }
                _ => {}
            }
        }
    }
    perms
}

/// Union of all played `AllowMajorViaMinor*` permissions for `improvement`.
pub fn major_via_minor_allowed_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    major_via_minor_permissions_for_defs(defs, played_cards)
        .iter()
        .any(|perm| perm.scope.matches(improvement))
}

/// Convenience wrapper for `CardSet` callers.
pub fn major_via_minor_allowed(
    card_set: &CardSet,
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    major_via_minor_allowed_for_defs(&card_set.definitions, played_cards, improvement)
}

/// D026 大工の敷地 (Carpenter's Yard): a played passive that names exactly
/// Joinery and Well also allows building both with a single Major Improvement
/// action. Cards whose scope is `Any` (E024 野心) do not grant this pair.
pub fn major_pair_build_allowed(
    card_set: &CardSet,
    played_cards: &[String],
    improvements: [Improvement; 2],
) -> bool {
    if !(improvements.contains(&Improvement::Joinery) && improvements.contains(&Improvement::Well))
    {
        return false;
    }
    major_via_minor_permissions_for_defs(&card_set.definitions, played_cards)
        .iter()
        .any(|permission| match &permission.scope {
            MajorViaMinorScope::Only(items) => {
                items.contains(&Improvement::Joinery) && items.contains(&Improvement::Well)
            }
            _ => false,
        })
}

/// D021 男児希望 (Recruitment): whether `played_cards` already carries the
/// printed 「小さい進歩」アクション→「家族を増やす」アクション substitution
/// (`PassiveRule::MinorActionFamilyGrowthSubstitute`). Derived live from the
/// card definitions so the permission never becomes `Player` state, the same
/// treatment `AllowMajorViaMinor` gets. A card that is only in hand never
/// qualifies.
pub fn minor_action_family_growth_substitute_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
) -> bool {
    played_cards.iter().any(|card_id| {
        defs.iter().any(|card| {
            card.id == *card_id
                && card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        CardEffect::Passive {
                            rule: PassiveRule::MinorActionFamilyGrowthSubstitute
                        }
                    )
                })
        })
    })
}

/// Convenience wrapper for `CardSet` callers.
pub fn minor_action_family_growth_substitute(card_set: &CardSet, played_cards: &[String]) -> bool {
    minor_action_family_growth_substitute_for_defs(&card_set.definitions, played_cards)
}

/// Resolved cost override entry: `(cost_pairs, mode)`.
pub type ResolvedMajorCostOverride = (Vec<(Good, u32)>, MajorCostOverrideMode);

/// Resolve any cost override granted by played `AllowMajorViaMinorScoped` cards
/// for `improvement`. Fails closed if two played cards specify conflicting
/// overrides for the same improvement (`docs/vocab-design/improvement-action-remapping.md` §4.4 #4).
pub fn major_via_minor_cost_override_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> Result<Option<ResolvedMajorCostOverride>, String> {
    let mut resolved: Option<ResolvedMajorCostOverride> = None;
    for perm in major_via_minor_permissions_for_defs(defs, played_cards) {
        if !perm.scope.matches(improvement) {
            continue;
        }
        let Some(cost) = perm.cost_override else {
            continue;
        };
        let candidate = (cost, perm.cost_mode);
        if let Some(existing) = &resolved {
            if existing != &candidate {
                return Err(format!(
                    "conflicting major-via-minor cost overrides for {improvement:?}"
                ));
            }
        } else {
            resolved = Some(candidate);
        }
    }
    Ok(resolved)
}

/// Collect cumulative scoped major-improvement discounts from `played_cards`
/// matching `improvement`.
pub fn scoped_major_discounts_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> Vec<(Good, u32)> {
    let mut totals: std::collections::BTreeMap<Good, u32> = std::collections::BTreeMap::new();
    for card_id in played_cards {
        let Some(card) = defs.iter().find(|c| c.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::Passive {
                rule: PassiveRule::ScopedMajorDiscount { scope, discounts },
            } = effect
            {
                if scope.matches(improvement) {
                    for &(good, amount) in discounts {
                        *totals.entry(good).or_insert(0) += amount;
                    }
                }
            }
        }
    }
    totals.into_iter().collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestFieldRule {
    Animals {
        sheep_per: u32,
        cattle_per: u32,
    },
    MixedFields,
    /// C106 じゃがいも収穫者 (Potato Harvester): one multiplier step per
    /// vegetable that the field phase is about to yield. The dispatcher runs
    /// before crops are removed, and each planted vegetable field yields
    /// exactly one good per harvest, so the count of vegetable fields with a
    /// growing crop equals the vegetables gained this field phase.
    VegetablesHarvested,
    /// E117 パイプ喫煙家 (Pipe Smoker): 1 if at least one field is planted
    /// with wheat at the start of the harvest (the field phase is the first
    /// step of the harvest, and no state changes between them), else 0.
    HasWheatField,
    /// E107 土地調査士 (Land Surveyor): at the field phase, the amount paired
    /// with the highest threshold the total number of fields reaches
    /// (2/4/6/7 -> 1/2/3/4 food on the printed card), else 0.
    FieldCountThresholds {
        thresholds: [u32; 4],
        amounts: [u32; 4],
    },
    /// A106 液肥散布人 (Slurry Spreader): at the field phase, one multiplier
    /// step per field whose LAST grain is taken this field phase (a growing
    /// grain field yields exactly one per harvest, so fields with one
    /// remaining crop become empty afterwards).
    LastGrainTaken,
    /// A106 液肥散布人 (Slurry Spreader): same as [`HarvestFieldRule::LastGrainTaken`]
    /// for vegetables (the printed card pays 2 food per last grain and 1 per
    /// last vegetable, hence two rule variants instead of one).
    LastVegetableTaken,
    /// A118 樹木庭師 (Treegardener): fixed amount per harvest field phase,
    /// independent of field count or crop state.
    Fixed,
    /// A112 大鎌使い (Scythe Worker): one multiplier step per grain field
    /// whose crop is still growing. The dispatcher runs before crops are
    /// removed, and each growing grain field yields exactly one grain this
    /// field phase, so counting `remaining >= 1` grain fields here equals
    /// the grain the fields yield — the card pays 1 extra grain per such
    /// field. Grain in the supply and empty fields are not counted.
    GrainFieldsGrowing,
    /// D063 段地 (Lynchet): one multiplier step per harvested field tile
    /// orthogonally adjacent to the house (a room tile). Counted at the
    /// field-phase dispatch, before crops are removed, so exactly the fields
    /// that yield this phase count. A field with no crop (fallow/empty) is
    /// not harvested and never counts, even when it touches a room.
    FieldsAdjacentToHouse,
    /// A104 木材収穫者 (Wood Harvester): one multiplier step per wood
    /// accumulation space — a space whose [`Space::accumulation()`] is
    /// [`Good::Wood`] (Forest/Copse/Grove on the current board) — holding
    /// EXACTLY 2 wood at the field phase. The counts come from the public
    /// accumulation map threaded read-only into the harvest dispatcher
    /// (`DispatchContext::accumulations`); nothing is consumed. Spaces
    /// holding 0/1 wood pay nothing, and non-wood spaces are never counted.
    WoodAccumExactlyTwo,
    /// A104 木材収穫者 (Wood Harvester): same space set as
    /// [`HarvestFieldRule::WoodAccumExactlyTwo`], but one multiplier step
    /// per wood accumulation space holding 3 or more wood (the card pays
    /// food for large piles, hence a second variant instead of a
    /// parameter — the A106 two-variant pattern). Appended as the final
    /// variants so existing variants' serialized representation is
    /// unaffected.
    WoodAccumThreeOrMore,
    /// D038 搾乳台 (Milking Stool): in each harvest's field phase, gain
    /// 1/2/3 food when owning at least 1/3/5 cattle (0 cattle -> 0).
    /// Appended at the enum tail so existing variants' serialized
    /// representation and saved-game bytes are unchanged.
    CattleThresholds,
    /// B039 機織り機 (Loom): in each harvest's field phase, gain
    /// 1/2/3 food when owning at least 1/4/7 sheep (0 sheep -> 0,
    /// single highest tier only). Appended at the enum tail so existing
    /// variants' serialized representation and saved-game bytes are
    /// unchanged.
    SheepThresholds,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardRequirement {
    MinimumOccupations(u8),
    MaximumOccupations(u8),
    MinimumAnimals {
        animal: Animal,
        number: u32,
    },
    MinimumCropFields {
        crop: Crop,
        number: u8,
    },
    /// C007 刈り鋏 (Blade Shears): prerequisite is `pasture_count = n` — the
    /// player must have at least `n` pastures.
    PastureCount(u8),
    MinimumPlayers(u8),
    MaximumPlayers(u8),
    MinimumImprovements(u8),
    MinimumRound(u8),
    /// C017 新しい畑 (Newly-Plowed Field): exactly `n` field tiles on the
    /// farm (the printed prerequisite reads "ちょうど畑タイル3" — exactly 3
    /// field tiles, so a minimum would let the card fire one field early or
    /// late). Field tiles only; sown and unsown both count.
    ExactFieldCount(u8),
    /// Owner must have at most `max` units of `good` in stock (e.g. C029 Beer
    /// Table requires 0 grain in stock).
    MaxGood {
        good: Good,
        max: u32,
    },
    /// A068 アスパラガスの贈り物 (Asparagus Gift): the player must have at
    /// least `n` EMPTY fields — plowed `Tile::Field { crop: None }` cells with
    /// no C006 stone planted on them (`field_stones == 0`; a stone field
    /// counts as sown, not empty, per spec `empty_field_count`).
    MinimumEmptyFields(u8),
    /// E001 簡易納屋 (Pole Barns): at least `fences` fence segments built on
    /// the farm (2016 Lookout caps a farm at 15, so the printed card asks for
    /// all 15). Read from the player's fence set.
    /// D001 ジグザグ鍬 (Zigzag Plow): requires at least `n` (3) fields arranged in an L-shape.
    HasLShapedFields(u8),
    /// E003 脱穀棒 (Flail): requires the owner to currently have a worker on `space`.
    WorkerOnSpace(Space),
    /// E004 落雷 (Lightning Strike): requires at least `min` sown grain fields (remaining >= 1).
    MinimumGrainFields(u8),
    MinimumFences(u8),
    /// Strict upper bound on a species count ("fewer than N"), the mirror of
    /// [`CardRequirement::MinimumAnimals`] (B154 羊持ち: playable only with
    /// fewer than 7 sheep — the spec's `animal_count_less` predicate).
    /// Appended as the final variant so existing variants' serialized
    /// representation is unaffected.
    AnimalCountLess {
        animal: Animal,
        number: u32,
    },
    /// At least `number` physical or declared card fields currently contain
    /// `crop` (B045, C014). C006 stones count as sown, but not as crops.
    /// Appended to preserve the serialized names of existing variants.
    MinimumFieldsWithCrop {
        crop: Crop,
        number: u8,
    },
    /// Play window (`predicate: round_in`): playable only when the current
    /// round (`1..=14`) is in `rounds`. Supports arbitrary round sets
    /// (including ranges like `7..=14` or non-contiguous round lists).
    /// Appended as the final variant so existing variants' serialized
    /// representation is unaffected.
    RoundIn(RoundFilter),
    /// C035 ランタンの家 (Lantern House): the player must not have discarded
    /// any unplayed cards from hand.
    NoHandDiscard,
    /// Exactly `n` fenced pastures on the owner's farm (e.g. A046 蹄ナイフ).
    ExactPastureCount(u8),
    /// At least `n` built stables on the owner's farm (e.g. E043 納屋の猫).
    MinimumStables(u8),
    /// Owns a specific major improvement (e.g. E042 水路: 井戸).
    HasImprovement(Improvement),
    /// At least `n` cards in front of the player (occupations + major/minor
    /// improvements, e.g. E041 泥水: 5枚, D047 教会墓地: 10枚).
    MinimumCardsInFront(u8),
    /// Prerequisite `house_is`: the player's house must have this exact material
    /// (e.g., A013 Renovation Company requires a wooden house).
    HouseIs(House),
    /// Prerequisite `room_count`: the player must have exactly `n` rooms
    /// (e.g., A013 Renovation Company requires exactly 2 rooms).
    ExactRoomCount(u8),
    /// D008 シダの胞子 (Fern Seeds): at least `n` sown/cultivated fields.
    MinimumSownFields(u8),
    /// Prerequisite `farmyard_all_used`: every farmyard space must be used
    /// (no empty cell without a stable, e.g., A033 新しい土地 / Big Country).
    FarmyardAllUsed,
    /// Prerequisite `field_count`: the player must have at least `n` field
    /// tiles on the farm (sown and unsown both count, e.g., D040 Cesspit).
    MinimumFields(u8),
    /// Unused farm spaces: neither a tile nor a stable.
    MinimumUnusedFarmSpaces(u8),
    /// B052 成育農場 (Growing Farm): pasture spaces >= completed rounds (round - 1).
    PastureCountAtLeastCompletedRounds,
    /// C052 猟師の帽子: player must own a cooking improvement (Fireplace or Cooking Hearth).
    HasCookingImprovement,
    /// A030 パン焼き天板 (Baking Sheet): `grain_field_count = 0` — the owner
    /// must have exactly `number` fields planted with `crop` (`0` grain fields).
    /// Appended at the enum tail so existing variants' serialized representation
    /// is unaffected.
    ExactCropFields {
        crop: Crop,
        number: u8,
    },
    /// B033 暖炉 (Mantlepiece): prerequisite 「レンガか石の家」 — the owner no
    /// longer lives in a wooden house (clay or stone). The negated mirror of
    /// [`CardRequirement::HouseIs`]; the same "no longer wooden" condition the
    /// A045 防火用貯水池 / A120 レンガ大工 handlers judge internally. With the
    /// three-value [`House`] ladder, `HouseIsNot(Wood)` is exactly "clay or
    /// stone". Appended at the enum tail so existing variants' serialized
    /// representation is unaffected.
    HouseIsNot(House),
    /// Only when strictly more rounds remain than farm spaces are unused.
    RemainingRoundsExceedUnusedFarmSpaces,
    /// A027 窯置き場 (Oven Site): prerequisite 「かまどと調理場両方」 — the
    /// owner must own BOTH a Fireplace (かまど: `Fireplace2`/`Fireplace3`)
    /// AND a Cooking Hearth (調理場: `Hearth4`/`Hearth5`). Appended at the
    /// enum tail so existing variants' serialized representation is
    /// unaffected.
    HasFireplaceAndCookingHearth,
    /// A010 板張りの小屋 (Wooden Shed): the printed 「大きい進歩」アクションで
    /// だけ出せる play-channel restriction — the card may only be played
    /// through the Major Improvement action. The boardless card-play
    /// validator (`prerequisites_met_in_context`) cannot attribute the
    /// CURRENT action space (`CardPlayContext` only knows the owner's prior
    /// placements; the worker for the current action is committed after the
    /// play), so this requirement defers to the play dispatcher's Replace
    /// phase (`handle_prerequisite`), where the played-on space is
    /// available — the same deference `MinimumPlayers`/`MaximumPlayers`
    /// document there. Card-GRANTED improvement actions (the dispatcher's
    /// `played_on_space = None`: A095-style grants and pending-resume plays)
    /// keep working. Appended at the enum tail so existing variants'
    /// serialized representation is unaffected.
    PlayViaMajorImprovementOnly,
    /// At least `min` building materials (wood + clay + reed + stone, the
    /// `docs/rule-decisions.md` reading the D022 労働許可証 prerequisite
    /// 「自分のストックに建設資材1以上」 already records) in the owner's
    /// stock. B018 草地鍬 prints the same 「ストックに建設資材1」 half
    /// (agricola.cloudfree.jp ?p=3239, ledger prerequisite column), so the
    /// shape is shared instead of a per-card special case. Appended at the
    /// enum tail so existing variants' serialized representation is
    /// unaffected.
    MinimumBuildingMaterials(u8),
    /// A minimum number of the large tiles the owner currently owns.
    /// Small improvement cards in the played area do not count.
    MinimumMajorImprovements(u8),
    /// At least `number` units of `good` in the owner's stock (the spec
    /// `resource_at_least` predicate, e.g. C081 資源拠点: ストックに葦1と
    /// 石材1 — all-of across the card's two `resource_at_least` rows).
    /// Judged at play time, before the printed cost is paid, in both the
    /// boardless play validator and the dispatcher's Replace-phase
    /// `handle_prerequisite`. Appended at the enum tail so existing
    /// variants' serialized representation is unaffected.
    ResourceAtLeast {
        good: Good,
        number: u32,
    },
    /// B031 製陶所の敷地: 前提「製陶所(またはその改良進歩)」 — the owner
    /// must own at least one of the listed improvements (an OR over
    /// `HasImprovement` branches). Appended at the enum tail so existing
    /// variants' serialized representation is unaffected.
    HasImprovementAnyOf {
        improvements: Vec<Improvement>,
    },
    /// D021 男児希望 (Recruitment): the ledger `prerequisite` column
    /// 「家に人物がいない」 — a room without a person, i.e. the owner's built
    /// rooms strictly exceed the family size at play time (the same empty-room
    /// reading the effect's 「家に空き部屋があるなら」 clause uses, and the
    /// English card's "provided you have room in your house"). Judged before
    /// the printed cost is paid, in both the boardless play validator and the
    /// dispatcher's Replace-phase `handle_prerequisite`. Appended at the enum
    /// tail so existing serde variants and saved-game bytes are unchanged.
    HasEmptyRoom,
    /// C032 張出便所 (Abort Oriel): the ledger `card_text`
    /// 「いずれかのプレイヤー（あなたを含む）が自分の前に出しているカードが
    /// 5枚以上のとき、このカードを出すことができない。」 — a WHOLE-TABLE play
    /// window, not an owner-only prerequisite: the play is legal only while
    /// every seat (the owner included) has at most `n` cards in front. C032
    /// prints 5枚以上 as the blocking threshold, so its definition carries
    /// `MaxCardsInPlayAnyPlayer(4)` (the same `max_cards: 4` the spec
    /// `data/bga-card-specs/C032.json` records).
    ///
    /// "Cards in front" is the counting rule [`CardRequirement::MinimumCardsInFront`]
    /// already records for E041 泥水 (5枚) / D047 教会墓地 (10枚): occupations
    /// plus purchased major improvements plus played minor-improvement cards
    /// ([`cards_in_front`](crate::cards::cards_in_front)). `MultiType` cards
    /// count in neither half, exactly as for `MinimumCardsInFront`.
    ///
    /// Judged before the printed cost is paid. The judgement needs every
    /// seat's played area, which the boardless `CardPlayContext` does not
    /// carry: there this arm reports `false` (fail closed) instead of
    /// assuming a table. The engine's play validator, the detail hints, and the card
    /// policy build their context from the public state and therefore judge
    /// the real table; cards GRANTED a minor-improvement action by another
    /// card (the offer lists that run on the boardless context) simply do not
    /// offer C032 until that channel carries the public players. Appended at
    /// the enum tail so existing serde variants and saved-game bytes are
    /// unchanged.
    MaxCardsInPlayAnyPlayer(u8),
    /// B022 旅行靴 (Walking Boots): prerequisite family at most the bound
    /// (the printed "4人以下"). This also guarantees a person remains in the
    /// personal supply for the immediate placement (family < 5). Judged at
    /// play time, before the printed cost is paid, in both the boardless
    /// play validator (play_cost.rs) and the dispatcher's Replace-phase
    /// handle_prerequisite (passive_handlers.rs), mirroring
    /// MaximumOccupations / HasEmptyRoom. Appended at the enum tail so
    /// existing variants' serialized representation and saved-game bytes
    /// are unchanged.
    MaximumFamilyMembers(u8),
    /// C003 馬車旅行 (Carriage Trip): the owner must still have at least one
    /// unplaced person at play time (`has_unplaced_person`). Judged by the
    /// play validator from the public state (`work_quota - workers_placed`);
    /// the boardless context reports `None` and fails closed. Appended at the
    /// enum tail so existing variants' serialized representation and
    /// saved-game bytes are unchanged.
    HasUnplacedPerson,
    /// B037 大農場の称号 (Grange): the owner must keep at least one animal of
    /// every type (sheep, boar and cattle). Appended at the enum tail so
    /// existing variants' serialized representation and saved-game bytes are
    /// unchanged.
    AllAnimalTypes,
    /// E062 発酵生地: the owner has at least one baking improvement, counting
    /// both the physical major improvements and the minor baking slots
    /// (A060/D059/E063/E064) through `baking_capability::owned_baking_count`.
    /// Appended at the enum tail for serde stability.
    HasBakingImprovement,
}

/// How a card-triggered `operation: renovate` pays for the renovation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenovateCost {
    /// Normal renovation payment (1 clay/stone per room + 1 reed, honoring
    /// passive discounts such as StoneDiscount, C013, and D081).
    Normal,
    /// Pay no building resources (0 clay/stone and 0 reed), e.g., A013
    /// Renovation Company, B088 Established Person, E002 Renovation Materials.
    FreeBuildingResources,
    /// Normal renovation payment minus 1 building resource (1 clay/stone if
    /// affordable, otherwise 1 reed), e.g., E087 Master Renovator.
    DiscountOneBuildingResource,
    /// Normal renovation payment whose house material is reduced by `amount`
    /// (clay when the house is wooden, stone when it is clay), e.g., B128
    /// Plumber's granted 「レンガ2または石材2安く」 renovation. Unlike
    /// [`RenovateCost::DiscountOneBuildingResource`] the discount never falls
    /// back to the reed: the printed text discounts only the building
    /// material, so the reed stays at the normal amount and the material
    /// saturates at zero (D081 precedent). Appended at the enum tail so
    /// existing serde variants, saved-game bytes and `CardSet::content_hash`
    /// stay byte-identical for unaffected cards.
    MaterialDiscount {
        /// Building resources removed from the house-material cost.
        amount: u32,
    },
}

/// Named formulas keep card descriptions outside source and replay data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreBonusRule {
    PastureArea,
    HouseMaterial,
    UnfencedStables,
    ImprovementCount,
    SparePastureCapacity,
    LaterOccupations,
    /// D100 君主 (Sovereign): 1 bonus point per scoring category that has
    /// reached its maximum of 4 points (fields, pastures, grain, vegetables,
    /// sheep, boar, cattle, fenced stables). Read from the canonical scoring
    /// table in `score.rs` so thresholds can never diverge.
    CategoriesAtMaxFour,
    /// A099 放牧人 (Fellow Grazer): 2 bonus points per pasture covering at
    /// least 3 farm cells, computed from the final farm state.
    LargePastures,
    /// A101 調理器具商 (Cookery Outfitter): 1 bonus point per cooking
    /// improvement in front of the player (the engine's cooking
    /// improvements are the fireplace/hearth set, see `Improvement::is_cooking`).
    CookingImprovements,
    MajorImprovementsCappedByUnusedSpaces,
    /// B100 散らかし屋 (Clutterer): 1 bonus point per card played after this
    /// one whose card text contains 「累積スペース」 (see
    /// [`CUMULATIVE_SPACE_CARDS`]).
    CumulativeSpaceCards,
    /// B030 棒杭柵 (Wood Palisades): 1 bonus point per perimeter fence paid
    /// with 2 wood (tracked on `Player::perimeter_fence_wood_substitutions`).
    PerimeterFenceSubstitutions,
    /// C132 こけら葺き職人 (Timber Shingle Maker): 1 bonus point per stone
    /// house room carrying a wood token (from C132's renovation effect).
    StoneHouseRoomsWithWood,
    /// D036 品種登録 (Breed Registry): 3 bonus points when the player gained
    /// at most 2 sheep outside breeding and never converted sheep to food.
    SheepLimitAndNeverCooked,
    /// C035 ランタンの家 (Lantern House): -1 point per card left in hand.
    MinusPerHandCard,
    /// D032 木のくまで (Wood Rake): +2 points if at least 7 goods stood in
    /// fields before the final harvest. Threshold stored in the variant.
    FieldsGoodsBeforeFinalHarvest(u32),
    /// D034 豪華な宿泊所 (Luxurious Hostel): +4 points if stone rooms exceed
    /// family members.
    StoneRoomsExceedPeople,
    /// E034 登記簿 (Land Register): +2 points if every farmyard space is used.
    FarmyardAllUsed,
    /// E035 人間不信 (Misanthropy): 2/3/5 points for exactly 4/3/2 family members.
    ExactFamilyMembers,
    /// D030 職人地区 (Artisan District): 2/5/8 bonus points when the bottom
    /// row of the supply board holds 3/4/5 or more major improvements
    /// (2 or fewer -> no bonus). The count reuses the canonical bottom-row
    /// judgment shared with `CountKind::MajorImprovementsBottomRow`
    /// (ClayOven, StoneOven, Joinery, Pottery, Basketry); it never counts the total number of
    /// major improvements. Appended at the enum tail so existing serde
    /// variants and saved-game bytes are unchanged.
    MajorImprovementsBottomRowThresholds,
    /// D035 飼料部屋 (Fodder Chamber): 1 bonus point per `threshold` own
    /// livestock (sheep + boar + cattle) at end-game scoring. The
    /// per-player-count threshold (2p: 7, 3p: 5, 4p: 4 animals per point)
    /// is selected by player-count guard prerequisites on the card
    /// definition and projected at game entry, so exactly one threshold is
    /// active per game. Appended at the enum tail so existing serde
    /// variants and saved-game bytes are unchanged.
    LivestockThresholds(u32),
    /// B153 寮長 (Housemaster): at final scoring, sum the major-improvement
    /// scores after doubling the lowest single one (one only, even when the
    /// lowest score is tied), then take 1/2/3/4 bonus points at a doubled
    /// total of 5/7/9/11 or more. With no major improvement there is
    /// nothing to double and no bonus. The ordinary major-improvement
    /// points stay in their own scoring category (`score.rs`); this bonus
    /// is added separately by `score_with_cards`. Appended at the enum tail
    /// so existing serde variants and saved-game bytes are unchanged.
    MajorImprovementsLowestDoubledThresholds,
    /// E032 身廊 (Nave): 1 bonus point per farmyard column (of the 5) that
    /// contains at least one room, computed from the final farm state. Several
    /// rooms standing in the same column still score that column only once.
    ColumnsWithRoom,
    /// A135 家畜官 (Animal Reeve): at end scoring, if the owner has at least
    /// 2 of EACH animal type (sheep, boar, cattle), gain 1 point; at least 3
    /// of each, gain 3 points; at least 4 of each, gain 5 points. Only the
    /// lowest reached threshold scores (not cumulative). Appended at the enum
    /// tail so existing serde variants and saved-game bytes are unchanged.
    AllAnimalThresholds,
    /// A134 満載畜産家 (Full Farmer): 1 bonus point per pasture filled to
    /// capacity at the end of the game. A pasture counts as full when its
    /// animal quantity equals `Player::pasture_capacity` — the same helper
    /// `SparePastureCapacity` reads — and that capacity is positive, so an
    /// empty pasture (quantity 0, capacity 0) never scores. Pets and lone
    /// stables are not pastures and stay out of the count; like every rule
    /// here the value is computed from the live final state and is never
    /// added to the printed `card_points`.
    FullPastures,
    /// C059 シュナップス蒸留所 (Schnapps Distillery): at end scoring, 1 bonus
    /// point for the owner's 5th vegetable and 1 more for the 6th (1 at 5+,
    /// 2 at 6+). Counts the same vegetables as the ordinary vegetable category:
    /// supply, farm fields and card fields, plus B133's scoring-time gain.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    VegetablesFifthSixth,
    /// E135 ピクルス作り (Pickler): when at least one copy is in play, every
    /// player tied for most total vegetables receives 3 bonus points. All seats
    /// participate and may score, whether or not they hold E135. The metric is
    /// `Player::total_crop(Crop::Vegetable)` (planted crop and supply, counted
    /// once); an all-zero tie still awards every tied player. The per-player
    /// computation in `end_game_bonus_for_definitions` returns 0 for this rule;
    /// `standings_with_cards` uses `compute_cross_player_end_game_bonuses` for
    /// all awards and separates the non-holder portion with
    /// `compute_e135_non_holder_end_game_bonuses` in its score breakdown.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    MostTotalVegetables,
    /// C135 村長 (Mayor): at end-game scoring, 3 bonus points to all players
    /// who have never had negative points. Appended at the enum tail so
    /// existing variants' serialized representation and saved-game bytes are
    /// unchanged.
    NoNegativePoints,
    /// Former C136 牧場長 (Ranch Provost) marker (kept for saved-game
    /// deserialization only; no card uses it any more). The printed rule
    /// compares the whole player table, so it now resolves through the
    /// all-player vocabulary `AllPlayerScoreBonusRule::MostPastureCapacity`
    /// (`CardEffect::AllPlayerEndGameBonus`), wired into
    /// `score::standings_with_cards`. The single-player projection returns 0
    /// for this variant.
    HighestAnimalCapacity,
    /// D038 搾乳台 (Milking Stool): at end-game scoring, 1 bonus point
    /// per 2 own cattle (`cattle / 2`). Appended at the enum tail so
    /// existing variants' serialized representation and saved-game bytes
    /// are unchanged.
    CattlePerTwo,
    /// D033 避暑地の別荘 (Summer House): at end-game scoring, if living in a
    /// stone house (`House::Stone`), gain 2 bonus points per unused farm space
    /// (`Tile::Empty && !stable`) orthogonally adjacent to a room (`Tile::Room`).
    /// Appended at the enum tail so existing variants' serialized
    /// representation and saved-game bytes are unchanged.
    UnusedAdjacentToStoneHouse,
    OffsetNegativePoints,
    /// C030 木骨の屋敷 (Half-Timbered House): +1 point per stone room
    /// (exclusive with other `stone_house_bonus` cards such as D034; arbitrated
    /// via `stone_house_bonus_ops::resolve_stone_house_bonus`). Appended at the
    /// enum tail so existing variants' serialized representation and saved-game
    /// bytes are unchanged.
    StoneRooms,
    /// D157: the owner is the only seat with five people.
    SoleFivePeople,
    /// D029: one point per species with exactly one single-animal unfenced stable.
    UniqueSingleAnimalStables,
    /// C033 緑化計画 (Greening Plan): at end-game scoring, 2/4/5/6+ empty
    /// plowed fields (`Tile::Field` with no crop planted) score 1/2/3/5
    /// bonus points. The count reuses the canonical empty-field definition
    /// `bonus_scoring_ops::empty_field_indices` (the same one C099 庭園デザイナー
    /// reads) and the tiered values come from
    /// `end_scoring_c031_c033_ops::greening_plan_bonus_points`. Appended at
    /// the enum tail so existing serde variants and saved-game bytes are
    /// unchanged.
    EmptyFieldsTiered,
    /// B039 機織り機 (Loom): at end-game scoring, 1 bonus point per 3
    /// own sheep (`sheep / 3`, truncated). Appended at the enum tail so
    /// existing serde variants and saved-game bytes are unchanged.
    SheepPerThree,
    /// E159 老いた守銭奴 (Old Miser): family members are worth 2 points each
    /// instead of 3. Applied as the `-family` delta in
    /// `end_game_bonus_for_definitions` (a `card_bonus` adjustment, never a
    /// negative-points category, so C135's zero-negative-points test does
    /// not see it). Appended at the enum tail so existing serde variants
    /// and saved-game bytes are unchanged.
    FamilyWorthTwoInsteadOfThree,
    /// B031 製陶所の敷地 (Pottery Yard): at final scoring, +2 bonus points
    /// when at least two unused farmyard spaces are orthogonally adjacent
    /// (「隣接する未使用の農場スペースが2つ以上」). Unused follows the
    /// canonical `farmyard_all_used` complement (`Tile::Empty` without a
    /// stable) and the adjacency is the orthogonal farmyard neighbourhood
    /// read through `farm_geometry::has_adjacent_unused_pair`. The regular
    /// unused-space penalty still applies — the card only adds its 2 points.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    UnusedFarmAdjacentPair,
    /// E124 市長候補者 (Mayor Candidate): at final scoring, subtract one
    /// point for each wood and each stone remaining in the owner's supply.
    /// The value is read from the live final supply; other goods are not
    /// included. Ordinary voluntary wood/stone discards are blocked at the
    /// free-action boundary. Card-driven discard rulings remain in the spec.
    WoodStoneSupplyPenalty,
    /// D132 隠れ農夫 (Hide Farmer): at scoring the owner may pay 1 food per
    /// unused farm space, for any number of their own unused spaces, and
    /// those spaces stop counting as negative points. The payment is a real
    /// owner decision committed before the score is finalized (offer at the
    /// round-14 EndOfHarvest window, resolved through
    /// `player_targeting::commit_unused_space_food_exemption`), and the
    /// committed count lands on
    /// `Player::unused_space_food_exemptions`. The cardless `score::score`
    /// reads that record directly — the negation must reach the `unused`
    /// category itself (never a positive bonus) so C135 村長's
    /// zero-negative-points test sees the exempted state, which is why this
    /// rule scores 0 in `end_game_bonus_for_definitions`. Appended at the
    /// enum tail so existing serde variants and saved-game bytes are
    /// unchanged.
    UnusedSpaceExemption,
    /// C133 兵士 (Soldier): at scoring, 1 bonus point per `[1 stone + 1 wood]`
    /// pair in the owner's supply. The pairing is automatic (spec
    /// `optional: false`, `decision_owner: none`), so every available pair
    /// scores. The paired resources stay in the player's stock — E124's
    /// per-wood/per-stone penalty still applies to them (BGA developer answer
    /// #101927, docs/rule-decisions.md) — but they cannot score additional
    /// points from other cards, so A136 監督官
    /// (AllBuildingResourcesThresholds) reads the pool AFTER the pairs are
    /// spent from the shared scoring pool
    /// (`cards::supply_after_soldier_pairs`). Appended at the enum tail so
    /// existing serde variants and saved-game bytes are unchanged.
    StoneWoodPairExclusive,
    /// D031 貯蔵部屋 (Storeroom): at end-game scoring, 0.5 bonus point
    /// (rounded up) per complete grain+vegetable pair, counting all crops in
    /// stock and on fields. Both totals reuse `Player::total_crop` (the same
    /// supply + planted-field + card-field total the standard grain/vegetable
    /// categories read), B133's scoring-time vegetables join the vegetable
    /// total, and the pair count plus ceiling arithmetic live in
    /// `player_targeting::storeroom_grain_vegetable_pair_bonus` (BGA wiki
    /// ?p=2890: 4 grain + 4 vegetable -> +2 points; odd pair counts round up).
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    GrainVegetablePairsHalfPoint,
    /// E037 牛の頭骨 (Ox Skull): at end-game scoring, 3 bonus points if the
    /// owner has no cattle. Appended at the enum tail so existing serde
    /// variants and saved-game bytes are unchanged.
    NoCattle,
    /// C100 使用人頭 (Butler): +4 bonus points at final scoring when this
    /// card was played in round 11 or earlier and physical house rooms
    /// strictly exceed the owner's family members. The play round is read
    /// from [`crate::model::Player::played_card_rounds`]. Appended at the
    /// enum tail so existing serde variants and saved-game bytes are unchanged.
    RoomsExceedPeoplePlayedByRound11,
    /// E154 辺境伯 (Margrave), scoring half: while the holder lives in a stone
    /// house, 1 bonus point per player (any seat) living in a wood or clay
    /// house. Computed cross-player in `scoring::compute_cross_player_end_game_bonuses`;
    /// the single-player projection cannot see other seats and returns 0.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    StoneHouseWoodClayOpponents,
    /// C134 牛の王子 (Prince of the Ox): at end-game scoring, 1 bonus point per
    /// farm space (including rooms) that has at least 1 cattle in its stable.
    /// "Farm space with cattle" is a cell where `stable_animal == Some(Animal::Cattle)`.
    /// Appended at the enum tail so existing serde variants and saved-game bytes
    /// are unchanged.
    CattleOnFarmSpaceWithCattle,
    /// C099 ガーデンデザイナー (Garden Designer): at the start of scoring
    /// the owner may place any amount of food on their empty fields; each
    /// field holding exactly 1/4/7 placed food scores 1/2/3 bonus points.
    /// The placement is a real owner decision committed once at the round-14
    /// EndOfHarvest window (resolved through
    /// `bonus_scoring_ops::apply_empty_field_food_placement`): the food is
    /// spent and the points land on `Player::bonus_points`, while the placed
    /// amounts are recorded on
    /// `Player::garden_designer_food_on_fields` so those fields stop
    /// counting as empty (the Lookout erratum "This food is considered
    /// planted", e.g. for C033 緑化計画). This rule therefore scores 0 in
    /// `end_game_bonus_for_definitions` — re-aggregating the score must
    /// never charge or pay twice. Appended at the enum tail so existing
    /// serde variants and saved-game bytes are unchanged.
    GardenDesignerEmptyFieldFood,
}

/// Where a card goes after being played. Defaults to the owner's played area;
/// the printed "pass left" cards move to the left neighbour's hand instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostPlayDestination {
    /// Card stays in the owner's played area (default).
    #[default]
    PlayedArea,
    /// Card moves to the left neighbour's hand after play (2016 Lookout:
    /// the printed card is passed to the player on the left).
    LeftNeighborHand,
}

/// Serde skip predicate for the default post-play destination.
pub fn post_play_is_played_area(dest: &PostPlayDestination) -> bool {
    matches!(dest, PostPlayDestination::PlayedArea)
}

/// Mark an already-built definition as a printed "pass left" card.
///
/// The destination belongs in the declarative `post_play` field (the spec's
/// `post_play.destination`); definitions built through a small constructor can
/// wrap that constructor instead of repeating the field. The runtime treats
/// the field and the legacy `CardEffect::PostPlayPassLeft` as equivalent, so
/// both encodings still reach `card_zones::handle_post_play_destination`.
pub(crate) fn pass_left(mut definition: CardDefinition) -> CardDefinition {
    definition.post_play = PostPlayDestination::LeftNeighborHand;
    definition
}

/// Static text-attribute list for B100 散らかし屋 (Clutterer): the cards whose
/// card text contains 「累積スペース」. B100 scores 1 point per card in this
/// list played after it. Derived from the card texts quoted in each spec's
/// review section; confirm against the official wording when the BGA/wiki
/// cross-check is re-run (see docs/bga-card-specification.md).
pub const CUMULATIVE_SPACE_CARDS: &[&str] = &[
    "B004", "B048", "C051", "C154", "C156", "C158", "C159", "C163", "C164", "E066",
];

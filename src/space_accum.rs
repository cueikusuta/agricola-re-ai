//! Common action-space selector, accumulation-space query, and space-stock
//! mutation infrastructure (`V03_SPACE_ACCUM`).
//!
//! Covers the canonical V03 vocabulary in `docs/bga-card-effect-vocabulary.md`
//! (58 impacted cards; 5 solo blockers: `C154`, `C156`, `C159`, `D101`, `D105`):
//! - Canonical `Space` ID parsing/formatting (`"forest"`, `"small_theater"`,
//!   `"boar_market"`, etc.) and accumulation-kind classification.
//! - Unified [`SpaceSelector`] for exact spaces, accumulation/non-accumulation
//!   categories, most-recently-revealed round space, round slot / slot range,
//!   paired space (`other_of_pair`), and right-neighbor last used space.
//! - Accumulation predicates & expressions: board-wide totals (`B139`, `C158`),
//!   two-space comparison & difference (`C154`, `C159`), per-good threshold maps
//!   (`C081`, `D110`, `D143`), matching-space counts (`E158`), and
//!   [`TakenAccumRecord`] (`same_good_as_taken` for `D138`, `D146`).
//! - Accumulation mutations: [`add_to_accumulation`] from general supply or
//!   owner supply (`B028`, `C093`, `C156`, `D101`) and
//!   [`move_between_accumulations`] between same-kind accumulation spaces
//!   (`E166`).
//!
//! Because this module operates directly on existing [`PublicState`] fields
//! (`accumulations`, `animal_accumulations`, `revealed`, `used`), it adds zero
//! serialized state overhead and preserves `LOG_VERSION=5` `state_hash()`.

use crate::model::{Animal, Good, PublicState, Space, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Canonical kind of item accumulated on an accumulation action space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceAccumKind {
    Good(Good),
    Animal(Animal),
}

impl SpaceAccumKind {
    pub const fn is_building_resource(self) -> bool {
        matches!(
            self,
            Self::Good(Good::Wood | Good::Clay | Good::Reed | Good::Stone)
        )
    }

    pub const fn is_animal(self) -> bool {
        matches!(self, Self::Animal(_))
    }
}

/// Return the canonical `SpaceAccumKind` if `space` is an accumulation space.
pub const fn space_accum_kind(space: Space) -> Option<SpaceAccumKind> {
    match space {
        Space::Forest | Space::Copse | Space::Grove => Some(SpaceAccumKind::Good(Good::Wood)),
        Space::ClayPit | Space::Hollow => Some(SpaceAccumKind::Good(Good::Clay)),
        Space::ReedBank => Some(SpaceAccumKind::Good(Good::Reed)),
        Space::Fishing | Space::TravelingPlayers => Some(SpaceAccumKind::Good(Good::Food)),
        Space::WesternQuarry | Space::EasternQuarry => Some(SpaceAccumKind::Good(Good::Stone)),
        Space::SheepMarket => Some(SpaceAccumKind::Animal(Animal::Sheep)),
        Space::PigMarket => Some(SpaceAccumKind::Animal(Animal::Boar)),
        Space::CattleMarket => Some(SpaceAccumKind::Animal(Animal::Cattle)),
        Space::DayLaborer
        | Space::HardworkingMan
        | Space::GrainSeeds
        | Space::Farmland
        | Space::FarmExpansion
        | Space::MeetingPlace
        | Space::Lessons
        | Space::ExtraLessons
        | Space::MajorImprovement
        | Space::Fencing
        | Space::GrainUtilization
        | Space::FamilyGrowthWithRoom
        | Space::HouseRedevelopment
        | Space::VegetableSeeds
        | Space::FamilyGrowthNoRoom
        | Space::Cultivation
        | Space::FarmRedevelopment
        | Space::ResourceMarket
        | Space::AnimalMarket
        | Space::ModestFamilyGrowth
        | Space::ForestClayGap
        | Space::Chapel
        | Space::ForestInn
        | Space::Archway
        | Space::PioneeringSpirit
        | Space::AlchemistsLab
        | Space::Collector
        | Space::ForestOwner
        | Space::TreeInspector
        | Space::ElderBaker => None,
    }
}

/// Returns `true` iff `space` is an accumulation space (resource or animal).
pub const fn is_accumulation_space(space: Space) -> bool {
    space_accum_kind(space).is_some()
}

/// Returns `true` iff `space` accumulates a building resource (wood/clay/reed/stone).
pub const fn is_building_resource_accumulation(space: Space) -> bool {
    matches!(
        space_accum_kind(space),
        Some(k) if k.is_building_resource()
    )
}

/// Returns `true` iff `space` accumulates animals (sheep/boar/cattle).
pub const fn is_animal_accumulation(space: Space) -> bool {
    matches!(space_accum_kind(space), Some(SpaceAccumKind::Animal(_)))
}

/// Canonical snake_case identifier for `space` matching `docs/bga-card-effect-vocabulary.md`.
pub const fn canonical_space_id(space: Space) -> &'static str {
    match space {
        Space::Forest => "forest",
        Space::ClayPit => "clay_pit",
        Space::ReedBank => "reed_bank",
        Space::Fishing => "fishing",
        Space::DayLaborer => "day_laborer",
        Space::GrainSeeds => "grain_seeds",
        Space::Farmland => "farmland",
        Space::FarmExpansion => "farm_expansion",
        Space::MeetingPlace => "meeting_place",
        Space::Lessons => "lessons",
        Space::ExtraLessons => "extra_lessons",
        Space::MajorImprovement => "major_improvement",
        Space::Fencing => "fencing",
        Space::GrainUtilization => "grain_utilization",
        Space::SheepMarket => "sheep_market",
        Space::FamilyGrowthWithRoom => "family_growth_with_room",
        Space::HouseRedevelopment => "house_redevelopment",
        Space::WesternQuarry => "western_quarry",
        Space::VegetableSeeds => "vegetable_seeds",
        Space::PigMarket => "boar_market",
        Space::CattleMarket => "cattle_market",
        Space::EasternQuarry => "eastern_quarry",
        Space::FamilyGrowthNoRoom => "family_growth_no_room",
        Space::Cultivation => "cultivation",
        Space::FarmRedevelopment => "farm_redevelopment",
        Space::Copse => "copse",
        Space::ResourceMarket => "resource_market",
        Space::AnimalMarket => "animal_market",
        Space::ModestFamilyGrowth => "modest_family_growth",
        Space::Grove => "grove",
        Space::Hollow => "hollow",
        Space::TravelingPlayers => "small_theater",
        Space::ForestClayGap => "forest_clay_gap",
        Space::HardworkingMan => "hardworking_man",
        Space::Chapel => "chapel",
        Space::ForestInn => "forest_inn",
        Space::Archway => "archway",
        Space::PioneeringSpirit => "pioneering_spirit",
        Space::AlchemistsLab => "alchemists_lab",
        Space::ForestOwner => "forest_owner",
        Space::Collector => "collector",
        Space::TreeInspector => "tree_inspector",
        Space::ElderBaker => "elder_baker",
    }
}

/// Parse a canonical V03 space ID (including common aliases such as
/// `"traveling_players"` / `"small_theater"` and `"pig_market"` / `"boar_market"`).
pub fn parse_canonical_space_id(id: &str) -> Option<Space> {
    match id {
        "forest" => Some(Space::Forest),
        "clay_pit" => Some(Space::ClayPit),
        "reed_bank" => Some(Space::ReedBank),
        "fishing" => Some(Space::Fishing),
        "day_laborer" => Some(Space::DayLaborer),
        "grain_seeds" => Some(Space::GrainSeeds),
        "farmland" => Some(Space::Farmland),
        "farm_expansion" => Some(Space::FarmExpansion),
        "meeting_place" => Some(Space::MeetingPlace),
        "lessons" => Some(Space::Lessons),
        "extra_lessons" => Some(Space::ExtraLessons),
        "major_improvement" => Some(Space::MajorImprovement),
        "fencing" => Some(Space::Fencing),
        "grain_utilization" => Some(Space::GrainUtilization),
        "sheep_market" => Some(Space::SheepMarket),
        "family_growth_with_room" => Some(Space::FamilyGrowthWithRoom),
        "house_redevelopment" => Some(Space::HouseRedevelopment),
        "western_quarry" => Some(Space::WesternQuarry),
        "vegetable_seeds" => Some(Space::VegetableSeeds),
        "boar_market" | "pig_market" => Some(Space::PigMarket),
        "cattle_market" => Some(Space::CattleMarket),
        "eastern_quarry" => Some(Space::EasternQuarry),
        "family_growth_no_room" => Some(Space::FamilyGrowthNoRoom),
        "cultivation" => Some(Space::Cultivation),
        "farm_redevelopment" => Some(Space::FarmRedevelopment),
        "copse" => Some(Space::Copse),
        "resource_market" => Some(Space::ResourceMarket),
        "animal_market" => Some(Space::AnimalMarket),
        "modest_family_growth" => Some(Space::ModestFamilyGrowth),
        "grove" => Some(Space::Grove),
        "hollow" => Some(Space::Hollow),
        "hardworking_man" => Some(Space::HardworkingMan),
        "small_theater" | "traveling_players" => Some(Space::TravelingPlayers),
        "forest_clay_gap" => Some(Space::ForestClayGap),
        "chapel" => Some(Space::Chapel),
        "forest_inn" => Some(Space::ForestInn),
        "archway" => Some(Space::Archway),
        "pioneering_spirit" => Some(Space::PioneeringSpirit),
        "alchemists_lab" => Some(Space::AlchemistsLab),
        "forest_owner" => Some(Space::ForestOwner),
        "collector" => Some(Space::Collector),
        "tree_inspector" => Some(Space::TreeInspector),
        "elder_baker" => Some(Space::ElderBaker),
        _ => None,
    }
}

/// All defined action spaces in deterministic enum order.
pub const ALL_SPACES: &[Space] = &[
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::Fishing,
    Space::DayLaborer,
    Space::GrainSeeds,
    Space::Farmland,
    Space::FarmExpansion,
    Space::MeetingPlace,
    Space::Lessons,
    Space::ExtraLessons,
    Space::MajorImprovement,
    Space::Fencing,
    Space::GrainUtilization,
    Space::SheepMarket,
    Space::FamilyGrowthWithRoom,
    Space::HouseRedevelopment,
    Space::WesternQuarry,
    Space::VegetableSeeds,
    Space::PigMarket,
    Space::CattleMarket,
    Space::EasternQuarry,
    Space::FamilyGrowthNoRoom,
    Space::Cultivation,
    Space::FarmRedevelopment,
    Space::Copse,
    Space::ResourceMarket,
    Space::AnimalMarket,
    Space::ModestFamilyGrowth,
    Space::Grove,
    Space::Hollow,
    Space::TravelingPlayers,
    Space::ForestClayGap,
    Space::HardworkingMan,
    Space::Chapel,
    Space::ForestInn,
    Space::Archway,
    Space::PioneeringSpirit,
    Space::AlchemistsLab,
    Space::ForestOwner,
    Space::Collector,
    Space::TreeInspector,
    Space::ElderBaker,
];

/// Current accumulated stock sitting on `space` (transparently handles both
/// resource accumulations and animal accumulations).
pub fn accumulation_count(public: &PublicState, space: Space) -> u32 {
    match space_accum_kind(space) {
        Some(SpaceAccumKind::Good(_)) => public.accumulations.get(&space).copied().unwrap_or(0),
        Some(SpaceAccumKind::Animal(_)) => public
            .animal_accumulations
            .get(&space)
            .copied()
            .unwrap_or(0),
        None => 0,
    }
}

/// Contextual references for dynamic [`SpaceSelector`] evaluation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpaceQueryContext {
    /// Reference space (e.g. the space just used, for `OtherOfPair`).
    pub reference_space: Option<Space>,
    /// The space most recently used by the player's right neighbor.
    pub right_neighbor_last_used: Option<Space>,
}

/// Canonical V03 action-space selector shared across triggers, predicates, and
/// accumulation queries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceSelector {
    Exact(Space),
    AnyAccumulation,
    AnyNonAccumulation,
    AnyWoodAccumulation,
    AnyClayAccumulation,
    AnyReedAccumulation,
    AnyStoneAccumulation,
    AnyFoodAccumulation,
    AnyBuildingResourceAccumulation,
    AnyAnimalAccumulation,
    MostRecentlyRevealedRoundSpace,
    /// 1-indexed round slot (`1..=14`).
    RoundSlot(u8),
    /// Inclusive 1-indexed round slot range (e.g. `8..=11`).
    RoundSlotRange {
        start: u8,
        end: u8,
    },
    /// Resolves to the other space of a pair `[a, b]` relative to `ctx.reference_space`.
    OtherOfPair(Space, Space),
    /// Matches `ctx.right_neighbor_last_used`.
    RightNeighborLastUsed,
}

impl SpaceSelector {
    /// Returns `true` iff `candidate` satisfies this selector in `public` + `ctx`.
    pub fn matches(&self, public: &PublicState, candidate: Space, ctx: &SpaceQueryContext) -> bool {
        match *self {
            Self::Exact(s) => candidate == s,
            Self::AnyAccumulation => is_accumulation_space(candidate),
            Self::AnyNonAccumulation => !is_accumulation_space(candidate),
            Self::AnyWoodAccumulation => {
                matches!(
                    space_accum_kind(candidate),
                    Some(SpaceAccumKind::Good(Good::Wood))
                )
            }
            Self::AnyClayAccumulation => {
                matches!(
                    space_accum_kind(candidate),
                    Some(SpaceAccumKind::Good(Good::Clay))
                )
            }
            Self::AnyReedAccumulation => {
                matches!(
                    space_accum_kind(candidate),
                    Some(SpaceAccumKind::Good(Good::Reed))
                )
            }
            Self::AnyStoneAccumulation => {
                matches!(
                    space_accum_kind(candidate),
                    Some(SpaceAccumKind::Good(Good::Stone))
                )
            }
            Self::AnyFoodAccumulation => {
                matches!(
                    space_accum_kind(candidate),
                    Some(SpaceAccumKind::Good(Good::Food))
                )
            }
            Self::AnyBuildingResourceAccumulation => is_building_resource_accumulation(candidate),
            Self::AnyAnimalAccumulation => is_animal_accumulation(candidate),
            Self::MostRecentlyRevealedRoundSpace => public
                .revealed
                .last()
                .copied()
                .map(Space::from)
                .is_some_and(|s| s == candidate),
            Self::RoundSlot(slot) => slot
                .checked_sub(1)
                .and_then(|idx| public.revealed.get(usize::from(idx)))
                .copied()
                .map(Space::from)
                .is_some_and(|s| s == candidate),
            Self::RoundSlotRange { start, end } => {
                if start == 0 || start > end {
                    return false;
                }
                (start..=end).any(|slot| {
                    public
                        .revealed
                        .get(usize::from(slot - 1))
                        .copied()
                        .map(Space::from)
                        .is_some_and(|s| s == candidate)
                })
            }
            Self::OtherOfPair(a, b) => match ctx.reference_space {
                Some(r) if r == a => candidate == b,
                Some(r) if r == b => candidate == a,
                _ => false,
            },
            Self::RightNeighborLastUsed => ctx.right_neighbor_last_used == Some(candidate),
        }
    }

    /// Return all spaces in [`ALL_SPACES`] matching this selector in deterministic order.
    pub fn matching_spaces(&self, public: &PublicState, ctx: &SpaceQueryContext) -> Vec<Space> {
        ALL_SPACES
            .iter()
            .copied()
            .filter(|&s| self.matches(public, s, ctx))
            .collect()
    }
}

/// Comparison operator for accumulation predicates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareOp {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}

impl CompareOp {
    pub const fn eval(self, lhs: u32, rhs: u32) -> bool {
        match self {
            Self::Eq => lhs == rhs,
            Self::Ne => lhs != rhs,
            Self::Gt => lhs > rhs,
            Self::Gte => lhs >= rhs,
            Self::Lt => lhs < rhs,
            Self::Lte => lhs <= rhs,
        }
    }
}

/// Filter selecting which accumulation stocks contribute to a board-wide sum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumGoodFilter {
    Good(Good),
    Animal(Animal),
    /// Any non-wood resource accumulation (clay, reed, stone, food — e.g. `D143`).
    NonWoodGoods,
    AnyBuildingResource,
    AnyAnimal,
    Any,
}

impl AccumGoodFilter {
    pub const fn matches(self, kind: SpaceAccumKind) -> bool {
        match self {
            Self::Good(g) => matches!(kind, SpaceAccumKind::Good(x) if x as u8 == g as u8),
            Self::Animal(a) => matches!(kind, SpaceAccumKind::Animal(x) if x as u8 == a as u8),
            Self::NonWoodGoods => {
                matches!(kind, SpaceAccumKind::Good(g) if !matches!(g, Good::Wood))
            }
            Self::AnyBuildingResource => kind.is_building_resource(),
            Self::AnyAnimal => kind.is_animal(),
            Self::Any => true,
        }
    }
}

/// Total stock currently sitting on all board accumulation spaces matching `filter`.
pub fn board_accumulation_total(public: &PublicState, filter: AccumGoodFilter) -> u32 {
    let mut total = 0u32;
    for (&space, &qty) in &public.accumulations {
        if let Some(kind) = space_accum_kind(space) {
            if filter.matches(kind) {
                total = total.saturating_add(qty);
            }
        }
    }
    for (&space, &qty) in &public.animal_accumulations {
        if let Some(kind) = space_accum_kind(space) {
            if filter.matches(kind) {
                total = total.saturating_add(qty);
            }
        }
    }
    total
}

/// Evaluate `board_accumulation_total(public, filter) <op> threshold`.
pub fn eval_board_accumulation_total(
    public: &PublicState,
    filter: AccumGoodFilter,
    op: CompareOp,
    threshold: u32,
) -> bool {
    op.eval(board_accumulation_total(public, filter), threshold)
}

/// Compare the accumulated stock on `space_a` against `space_b` (`C154`, `C159`).
pub fn compare_accumulation_spaces(
    public: &PublicState,
    space_a: Space,
    space_b: Space,
    op: CompareOp,
) -> bool {
    op.eval(
        accumulation_count(public, space_a),
        accumulation_count(public, space_b),
    )
}

/// Positive difference `count(space_a).saturating_sub(count(space_b))` (`C159` 漁師の友人).
pub fn diff_accumulation_spaces(public: &PublicState, space_a: Space, space_b: Space) -> u32 {
    accumulation_count(public, space_a).saturating_sub(accumulation_count(public, space_b))
}

/// Find whether there exist two distinct accumulation spaces holding the same
/// [`SpaceAccumKind`] with equal stock `>= min_count` (`C154` 双子の研究者).
pub fn find_equal_pair_of_same_kind(
    public: &PublicState,
    min_count: u32,
) -> Option<(Space, Space, u32)> {
    let active: Vec<(Space, SpaceAccumKind, u32)> = ALL_SPACES
        .iter()
        .copied()
        .filter_map(|s| {
            let kind = space_accum_kind(s)?;
            let qty = accumulation_count(public, s);
            (qty >= min_count).then_some((s, kind, qty))
        })
        .collect();
    for i in 0..active.len() {
        for j in (i + 1)..active.len() {
            if active[i].1 == active[j].1 && active[i].2 == active[j].2 {
                return Some((active[i].0, active[j].0, active[i].2));
            }
        }
    }
    None
}

/// Evaluate per-good board accumulation thresholds (`C081`, `D110`): returns
/// `true` iff every `(good, min_total)` pair is satisfied across the board.
pub fn meets_per_good_thresholds(public: &PublicState, thresholds: &[(Good, u32)]) -> bool {
    thresholds.iter().all(|&(good, min_total)| {
        board_accumulation_total(public, AccumGoodFilter::Good(good)) >= min_total
    })
}

/// Count how many spaces matching `selector` currently hold at least `min_count`
/// accumulated items (`E158` 石材保管人: stone accumulation spaces with `>= 1` stone).
pub fn count_spaces_meeting_threshold(
    public: &PublicState,
    selector: &SpaceSelector,
    min_count: u32,
    ctx: &SpaceQueryContext,
) -> usize {
    selector
        .matching_spaces(public, ctx)
        .into_iter()
        .filter(|&s| accumulation_count(public, s) >= min_count)
        .count()
}

/// Record of goods/animals taken from an accumulation space (`same_good_as_taken`
/// for `D138`, `D146`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakenAccumRecord {
    pub space: Space,
    pub kind: SpaceAccumKind,
    pub amount: u32,
}

/// Source from which goods/animals are placed onto an accumulation space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumSource {
    /// Taken directly from the general supply (`C093`, `C156`, `D101`).
    GeneralSupply,
    /// Returned from the specified player's supply / pastures (`B028`).
    OwnerSupply(usize),
}

/// Add `amount` items of `space`'s native accumulation kind onto `space`
/// (`add_good_to_accumulation`), returning the updated stock on `space`.
pub fn add_to_accumulation(
    public: &mut PublicState,
    space: Space,
    amount: u32,
    source: AccumSource,
) -> Result<u32, String> {
    if amount == 0 {
        return Err("add_to_accumulation amount must be > 0".into());
    }
    let kind = space_accum_kind(space).ok_or_else(|| {
        format!(
            "space '{}' is not an accumulation space",
            canonical_space_id(space)
        )
    })?;
    if let AccumSource::OwnerSupply(pid) = source {
        let player = public
            .players
            .get_mut(pid)
            .ok_or_else(|| format!("invalid player index {pid}"))?;
        match kind {
            SpaceAccumKind::Good(good) => player.supply.pay(good, amount)?,
            SpaceAccumKind::Animal(animal) => player.remove_animals(animal, amount)?,
        }
    }
    let entry = match kind {
        SpaceAccumKind::Good(_) => public.accumulations.entry(space).or_insert(0),
        SpaceAccumKind::Animal(_) => public.animal_accumulations.entry(space).or_insert(0),
    };
    *entry = entry.saturating_add(amount);
    Ok(*entry)
}

/// Move `amount` accumulated items from `from_space` to `to_space`
/// (`move_good_between_accumulations`, e.g. `E166` 肉焼き名人). Both spaces must
/// be distinct accumulation spaces of the same [`SpaceAccumKind`]. Returns
/// `(new_from_count, new_to_count)`.
pub fn move_between_accumulations(
    public: &mut PublicState,
    from_space: Space,
    to_space: Space,
    amount: u32,
) -> Result<(u32, u32), String> {
    if amount == 0 {
        return Err("move_between_accumulations amount must be > 0".into());
    }
    if from_space == to_space {
        return Err("from_space and to_space must be distinct".into());
    }
    let from_kind = space_accum_kind(from_space).ok_or_else(|| {
        format!(
            "source space '{}' is not an accumulation space",
            canonical_space_id(from_space)
        )
    })?;
    let to_kind = space_accum_kind(to_space).ok_or_else(|| {
        format!(
            "destination space '{}' is not an accumulation space",
            canonical_space_id(to_space)
        )
    })?;
    if from_kind != to_kind {
        return Err("accumulation spaces must share the same good/animal kind".into());
    }
    let available = accumulation_count(public, from_space);
    if available < amount {
        return Err("insufficient stock on source accumulation space".into());
    }
    let map = match from_kind {
        SpaceAccumKind::Good(_) => &mut public.accumulations,
        SpaceAccumKind::Animal(_) => &mut public.animal_accumulations,
    };
    let from_new = available - amount;
    map.insert(from_space, from_new);
    let to_entry = map.entry(to_space).or_insert(0);
    *to_entry = to_entry.saturating_add(amount);
    Ok((from_new, *to_entry))
}

/// B081 手引き車 (Handcart) deterministic space policy: among building-resource
/// accumulation spaces whose own building resource (native accumulation plus
/// same-good `space_extra_goods`) meets the per-good threshold, choose the
/// highest resource priority (stone > reed > clay > wood), then the highest
/// stock, then canonical [`ALL_SPACES`] order. Returns `(space, good, take)`
/// or `None` when no space qualifies.
/// All building-resource accumulation spaces whose own stock meets the
/// card's printed threshold, in canonical [`ALL_SPACES`] order. Each entry
/// carries the space, its native good and the `take_amount` to take.
pub fn threshold_building_resource_candidates(
    accumulations: &BTreeMap<Space, u32>,
    space_extra_goods: &BTreeMap<Space, BTreeMap<Good, u32>>,
    players: usize,
    thresholds: &[(Good, u32)],
    take_amount: u32,
) -> Vec<(Space, Good, u32)> {
    if take_amount == 0 {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    for &space in ALL_SPACES {
        let Some(SpaceAccumKind::Good(good)) = space_accum_kind(space) else {
            continue;
        };
        if !SpaceAccumKind::Good(good).is_building_resource() {
            continue;
        }
        let Some(&(_, threshold)) = thresholds.iter().find(|(g, _)| *g == good) else {
            continue;
        };
        let count = crate::accum_hetero_ops::good_on_space_maps(
            accumulations,
            space_extra_goods,
            players,
            space,
            good,
        );
        if count >= threshold && count >= take_amount {
            candidates.push((space, good, take_amount));
        }
    }
    candidates
}

pub fn select_threshold_building_resource_space(
    accumulations: &BTreeMap<Space, u32>,
    space_extra_goods: &BTreeMap<Space, BTreeMap<Good, u32>>,
    players: usize,
    thresholds: &[(Good, u32)],
    take_amount: u32,
) -> Option<(Space, Good, u32)> {
    if take_amount == 0 {
        return None;
    }
    let mut best: Option<(u8, u32, Space, Good)> = None;
    for &space in ALL_SPACES {
        let Some(SpaceAccumKind::Good(good)) = space_accum_kind(space) else {
            continue;
        };
        if !SpaceAccumKind::Good(good).is_building_resource() {
            continue;
        }
        let Some(&(_, threshold)) = thresholds.iter().find(|(g, _)| *g == good) else {
            continue;
        };
        let priority = match good {
            Good::Stone => 4u8,
            Good::Reed => 3,
            Good::Clay => 2,
            Good::Wood => 1,
            _ => continue,
        };
        let count = crate::accum_hetero_ops::good_on_space_maps(
            accumulations,
            space_extra_goods,
            players,
            space,
            good,
        );
        if count < threshold || count < take_amount {
            continue;
        }
        let better = best.is_none_or(|(best_priority, best_count, _, _)| {
            priority > best_priority || (priority == best_priority && count > best_count)
        });
        if better {
            best = Some((priority, count, space, good));
        }
    }
    best.map(|(_, _, space, good)| (space, good, take_amount))
}

/// Take `amount` of `good` from `space` into `owner_supply`, draining native
/// accumulation first and then `space_extra_goods` (same contract as
/// [`crate::accum_hetero_ops::take_good_from_space`], map-level for the
/// work-phase-start dispatcher).
pub fn take_building_resource_from_accumulation_maps(
    accumulations: &mut BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
    players: usize,
    owner_supply: &mut Supply,
    space: Space,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    let next_supply = owner_supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource counter overflow")?;
    crate::accum_hetero_ops::drain_good_from_space_maps(
        accumulations,
        space_extra_goods,
        players,
        space,
        good,
        amount,
    )?;
    owner_supply.set(good, next_supply);
    Ok(())
}

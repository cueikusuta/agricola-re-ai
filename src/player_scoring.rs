//! Unified B6 Foundation: Cross-Player Targeting (V12), Cross-Player Aggregation,
//! and Extended End-Game Scoring (V06).
//!
//! Designed as a direct extension of [`crate::cards::CardEffect`],
//! [`crate::cards::ScoreBonusRule`], [`crate::score`], [`crate::card_events`],
//! and [`crate::pending`] so cards share one composable targeting, aggregation,
//! and scoring substrate rather than ad-hoc per-card logic.

use crate::cards::{CardEffect, CardSet, ScoreBonusRule};
use crate::model::{Animal, Crop, Good, House, Player, Space, Tile};
use crate::score::{score, Score};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Actor scope (aligned with B1 / PR #661 `TriggerActorScope`)
// ---------------------------------------------------------------------------

/// Which acting player(s) can fire a card's trigger (aligned with B1 `TriggerActorScope`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerActorScope {
    /// Only when the card owner is the actor.
    OwnerOnly,
    /// When any player (owner or opponent) is the actor.
    AnyPlayer,
    /// Only when another player (`actor != owner`) is the actor.
    OtherPlayerOnly,
}

impl TriggerActorScope {
    pub fn matches(self, owner: usize, actor: usize) -> bool {
        match self {
            Self::OwnerOnly => owner == actor,
            Self::AnyPlayer => true,
            Self::OtherPlayerOnly => owner != actor,
        }
    }
}

// ---------------------------------------------------------------------------
// Player metrics, predicates, selectors, and cross-player aggregation
// ---------------------------------------------------------------------------

/// Observable per-player metric used by both cross-player comparisons (V12/V06)
/// and scoring formulas (V06).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerMetric {
    Rooms,
    FamilySize,
    Fields,
    Pastures,
    FencedStables,
    UnfencedStables,
    UnusedFarmSpaces,
    /// Total vegetables currently planted on fields (D135).
    VegetablesOnFields,
    /// Total vegetables in supply + on fields (E135, D031).
    TotalVegetables,
    /// Total grain in supply + on fields (D031).
    TotalGrain,
    /// Complete grain + vegetable pairs across supply and fields: `min(total_grain, total_vegetables)` (D031).
    GrainVegetablePairs,
    /// Count of a specific animal species on the player's farm.
    AnimalCount(Animal),
    /// Total livestock (sheep + boar + cattle).
    TotalAnimals,
    /// Capacity of the player's single highest-capacity pasture; 0 if no pastures (C136).
    MaxSinglePastureCapacity,
    /// Total animal capacity across all pastures on the farm.
    TotalAnimalCapacity,
    /// Stock count of a specific good in personal supply.
    SupplyGood(Good),
    /// Number of farmyard cells (out of 15, including rooms) holding at least 1 cattle (C134).
    FarmSpacesWithCattle,
    /// Count of standard scoring categories that reached the maximum 4 points (D100 / E127).
    MaxScoringCategoriesCount,
    /// 1 if the player lives in a stone house, 0 otherwise (D154).
    HasStoneHouse,
    /// 1 if the player has zero negative points in scoring (including begging, unused spaces,
    /// negative categories, negative printed card points), 0 otherwise (C135).
    ZeroNegativePoints,
}

/// Condition evaluated against a single player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerPredicate {
    MetricAtLeast { metric: PlayerMetric, min: i32 },
    MetricAtMost { metric: PlayerMetric, max: i32 },
    MetricEquals { metric: PlayerMetric, value: i32 },
    HouseIs { house: House },
    ZeroNegativePoints,
    HasPlayedCard { card_id: String },
}

/// Unified player target selector shared by V12 interaction effects and V06 scoring bonuses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerSelector {
    /// Card owner (`owner`).
    Owner,
    /// The player whose action triggered the event (`acting_player`).
    ActingPlayer,
    /// Clockwise next neighbor: `(owner + 1) % n` (`left_neighbor`).
    LeftNeighbor,
    /// Counter-clockwise previous neighbor: `(owner + n - 1) % n` (`right_neighbor`).
    RightNeighbor,
    /// Every player except `owner`, in turn order starting after `owner` (`all_other_players`).
    AllOtherPlayers,
    /// All players in turn order starting from `active_player` (`all_players`).
    AllPlayers,
    /// Every player tied for the highest value of `metric` (`all_tied_most`).
    /// When `require_positive` is true, returns empty if the maximum value is `<= 0`.
    AllTiedMost {
        metric: PlayerMetric,
        #[serde(default)]
        require_positive: bool,
    },
    /// The single unique player with the highest value of `metric` (`sole_most`).
    /// Returns empty on a tie (or if `require_positive` and max `<= 0`).
    SoleMost {
        metric: PlayerMetric,
        #[serde(default)]
        require_positive: bool,
    },
    /// Every player tied for the lowest value of `metric` (`all_tied_least`).
    AllTiedLeast { metric: PlayerMetric },
    /// The single unique player with the lowest value of `metric` (`sole_least`).
    /// Returns empty on a tie.
    SoleLeast { metric: PlayerMetric },
    /// Every player satisfying `predicate` (`matching_players`).
    Matching {
        predicate: PlayerPredicate,
        #[serde(default)]
        exclude_owner: bool,
    },
}

/// Cross-player aggregation expression producing an integer quantity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CrossPlayerAggregate {
    /// Number of players selected by `selector`.
    CountMatching { selector: PlayerSelector },
    /// Sum of `metric` across players selected by `selector`.
    Sum {
        selector: PlayerSelector,
        metric: PlayerMetric,
    },
    /// Maximum of `metric` across players selected by `selector` (0 if empty).
    Max {
        selector: PlayerSelector,
        metric: PlayerMetric,
    },
    /// Minimum of `metric` across players selected by `selector` (0 if empty).
    Min {
        selector: PlayerSelector,
        metric: PlayerMetric,
    },
    /// Total number of players in the game.
    PlayerCount,
}

/// Context passed when resolving [`PlayerSelector`] or [`CrossPlayerAggregate`].
#[derive(Clone, Copy, Debug)]
pub struct PlayerTargetContext<'a> {
    pub owner: usize,
    pub actor: Option<usize>,
    pub active_player: usize,
    pub cards: Option<&'a CardSet>,
    /// Optional per-player override for the `unused` scoring category after
    /// penalty-negation effects (e.g. D132 Hide Farmer) have been applied.
    pub effective_unused_penalties: Option<&'a [i32]>,
}

impl<'a> PlayerTargetContext<'a> {
    pub fn for_scoring(owner: usize, cards: &'a CardSet) -> Self {
        Self {
            owner,
            actor: None,
            active_player: 0,
            cards: Some(cards),
            effective_unused_penalties: None,
        }
    }

    pub fn for_event(owner: usize, actor: usize, active_player: usize) -> Self {
        Self {
            owner,
            actor: Some(actor),
            active_player,
            cards: None,
            effective_unused_penalties: None,
        }
    }
}

/// Deterministic clockwise turn order starting at `start` for `player_count` players.
pub fn turn_order_from(start: usize, player_count: usize) -> Vec<usize> {
    if player_count == 0 {
        return Vec::new();
    }
    let s = start % player_count;
    (0..player_count)
        .map(|offset| (s + offset) % player_count)
        .collect()
}

/// Evaluate a [`PlayerMetric`] for a single player.
pub fn evaluate_metric(
    player: &Player,
    metric: PlayerMetric,
    cards: Option<&CardSet>,
    effective_unused_penalty: Option<i32>,
) -> i32 {
    match metric {
        PlayerMetric::Rooms => player.rooms() as i32,
        PlayerMetric::FamilySize => player.family as i32,
        PlayerMetric::Fields => player.fields() as i32,
        PlayerMetric::Pastures => player.pastures.len() as i32,
        PlayerMetric::FencedStables => player
            .farm
            .iter()
            .filter(|cell| cell.stable && matches!(cell.tile, Tile::Pasture { .. }))
            .count() as i32,
        PlayerMetric::UnfencedStables => player
            .farm
            .iter()
            .filter(|cell| cell.stable && !matches!(cell.tile, Tile::Pasture { .. }))
            .count() as i32,
        PlayerMetric::UnusedFarmSpaces => player
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Empty) && !cell.stable)
            .count() as i32,
        PlayerMetric::VegetablesOnFields => player
            .farm
            .iter()
            .map(|cell| match cell.tile {
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining,
                } => remaining as i32,
                _ => 0,
            })
            .sum(),
        PlayerMetric::TotalVegetables => player.total_crop(Crop::Vegetable) as i32,
        PlayerMetric::TotalGrain => player.total_crop(Crop::Grain) as i32,
        PlayerMetric::GrainVegetablePairs => {
            let grain = player.total_crop(Crop::Grain);
            let veg = player.total_crop(Crop::Vegetable);
            grain.min(veg) as i32
        }
        PlayerMetric::AnimalCount(animal) => player.animal_count(animal) as i32,
        PlayerMetric::TotalAnimals => {
            (player.animal_count(Animal::Sheep)
                + player.animal_count(Animal::Boar)
                + player.animal_count(Animal::Cattle)) as i32
        }
        PlayerMetric::MaxSinglePastureCapacity => player
            .pastures
            .iter()
            .map(|pasture| player.pasture_capacity(pasture))
            .max()
            .unwrap_or(0) as i32,
        PlayerMetric::TotalAnimalCapacity => player
            .pastures
            .iter()
            .map(|pasture| player.pasture_capacity(pasture))
            .sum::<u32>() as i32,
        PlayerMetric::SupplyGood(good) => player.supply.get(good) as i32,
        PlayerMetric::FarmSpacesWithCattle => count_farm_spaces_with_cattle(player) as i32,
        PlayerMetric::MaxScoringCategoriesCount => {
            let categories = &score(player).categories;
            [
                "fields",
                "pastures",
                "grain",
                "vegetables",
                "sheep",
                "boar",
                "cattle",
                "fenced_stables",
            ]
            .iter()
            .filter(|name| categories.get(**name).copied().unwrap_or(0) >= 4)
            .count() as i32
        }
        PlayerMetric::HasStoneHouse => i32::from(player.house == House::Stone),
        PlayerMetric::ZeroNegativePoints => i32::from(has_zero_negative_points(
            player,
            cards,
            effective_unused_penalty,
        )),
    }
}

/// Count how many of the 15 farmyard cells (including rooms, pastures, and unfenced stables)
/// currently hold at least 1 cattle (C134 Cow Prince).
///
/// Each pasture holds `quantity` cattle across `cells.len()` farmyard cells; by the
/// Agricola rule that cattle can be distributed across cells of their pasture (max 1 point
/// per space), a pasture with `q` cattle covers `min(q, cells.len())` distinct farmyard spaces.
/// Additionally, a pet cattle in the house covers 1 room space, and a cattle in an unfenced
/// stable covers 1 cell.
pub fn count_farm_spaces_with_cattle(player: &Player) -> usize {
    let mut covered = 0usize;
    for pasture in &player.pastures {
        if pasture.animal == Some(Animal::Cattle) && pasture.quantity > 0 {
            covered += (pasture.quantity as usize).min(pasture.cells.len());
        }
    }
    if player.pet == Some(Animal::Cattle) && player.rooms() > 0 {
        covered += 1;
    }
    for cell in &player.farm {
        if cell.stable
            && !matches!(cell.tile, Tile::Pasture { .. })
            && cell.stable_animal == Some(Animal::Cattle)
        {
            covered += 1;
        }
    }
    covered.min(player.farm.len())
}

/// Check whether `player` has zero negative points across all scoring categories
/// (fields, pastures, grain, vegetables, sheep, boar, cattle, unused spaces, begging cards,
/// and any negative printed card points).
pub fn has_zero_negative_points(
    player: &Player,
    cards: Option<&CardSet>,
    effective_unused_penalty: Option<i32>,
) -> bool {
    let base = score(player);
    for (cat, &pts) in &base.categories {
        let effective = if cat == "unused" {
            effective_unused_penalty.unwrap_or(pts)
        } else {
            pts
        };
        if effective < 0 {
            return false;
        }
    }
    if let Some(set) = cards {
        let has_negative_printed = player
            .played_cards
            .iter()
            .any(|cid| set.definition(cid).is_some_and(|def| def.points < 0));
        if has_negative_printed {
            return false;
        }
    }
    true
}

/// Evaluate a [`PlayerPredicate`] against a single player.
pub fn evaluate_predicate(
    player: &Player,
    predicate: &PlayerPredicate,
    cards: Option<&CardSet>,
    effective_unused_penalty: Option<i32>,
) -> bool {
    match predicate {
        PlayerPredicate::MetricAtLeast { metric, min } => {
            evaluate_metric(player, *metric, cards, effective_unused_penalty) >= *min
        }
        PlayerPredicate::MetricAtMost { metric, max } => {
            evaluate_metric(player, *metric, cards, effective_unused_penalty) <= *max
        }
        PlayerPredicate::MetricEquals { metric, value } => {
            evaluate_metric(player, *metric, cards, effective_unused_penalty) == *value
        }
        PlayerPredicate::HouseIs { house } => player.house == *house,
        PlayerPredicate::ZeroNegativePoints => {
            has_zero_negative_points(player, cards, effective_unused_penalty)
        }
        PlayerPredicate::HasPlayedCard { card_id } => player.played_cards.contains(card_id),
    }
}

/// Resolve a [`PlayerSelector`] to a deterministic list of player indices.
pub fn resolve_players(
    players: &[Player],
    ctx: PlayerTargetContext<'_>,
    selector: &PlayerSelector,
) -> Vec<usize> {
    let n = players.len();
    if n == 0 {
        return Vec::new();
    }
    let unused_for = |pid: usize| {
        ctx.effective_unused_penalties
            .and_then(|s| s.get(pid).copied())
    };
    match selector {
        PlayerSelector::Owner => {
            if ctx.owner < n {
                vec![ctx.owner]
            } else {
                Vec::new()
            }
        }
        PlayerSelector::ActingPlayer => match ctx.actor {
            Some(a) if a < n => vec![a],
            _ => Vec::new(),
        },
        PlayerSelector::LeftNeighbor => {
            if n <= 1 || ctx.owner >= n {
                Vec::new()
            } else {
                vec![(ctx.owner + 1) % n]
            }
        }
        PlayerSelector::RightNeighbor => {
            if n <= 1 || ctx.owner >= n {
                Vec::new()
            } else {
                vec![(ctx.owner + n - 1) % n]
            }
        }
        PlayerSelector::AllOtherPlayers => {
            if ctx.owner >= n {
                return Vec::new();
            }
            turn_order_from(ctx.owner, n)
                .into_iter()
                .filter(|&pid| pid != ctx.owner)
                .collect()
        }
        PlayerSelector::AllPlayers => turn_order_from(ctx.active_player, n),
        PlayerSelector::AllTiedMost {
            metric,
            require_positive,
        } => {
            let values: Vec<i32> = (0..n)
                .map(|pid| evaluate_metric(&players[pid], *metric, ctx.cards, unused_for(pid)))
                .collect();
            let Some(&max_val) = values.iter().max() else {
                return Vec::new();
            };
            if *require_positive && max_val <= 0 {
                return Vec::new();
            }
            (0..n).filter(|&pid| values[pid] == max_val).collect()
        }
        PlayerSelector::SoleMost {
            metric,
            require_positive,
        } => {
            let tied = resolve_players(
                players,
                ctx,
                &PlayerSelector::AllTiedMost {
                    metric: *metric,
                    require_positive: *require_positive,
                },
            );
            if tied.len() == 1 {
                tied
            } else {
                Vec::new()
            }
        }
        PlayerSelector::AllTiedLeast { metric } => {
            let values: Vec<i32> = (0..n)
                .map(|pid| evaluate_metric(&players[pid], *metric, ctx.cards, unused_for(pid)))
                .collect();
            let Some(&min_val) = values.iter().min() else {
                return Vec::new();
            };
            (0..n).filter(|&pid| values[pid] == min_val).collect()
        }
        PlayerSelector::SoleLeast { metric } => {
            let tied = resolve_players(
                players,
                ctx,
                &PlayerSelector::AllTiedLeast { metric: *metric },
            );
            if tied.len() == 1 {
                tied
            } else {
                Vec::new()
            }
        }
        PlayerSelector::Matching {
            predicate,
            exclude_owner,
        } => turn_order_from(ctx.active_player, n)
            .into_iter()
            .filter(|&pid| !(*exclude_owner && pid == ctx.owner))
            .filter(|&pid| evaluate_predicate(&players[pid], predicate, ctx.cards, unused_for(pid)))
            .collect(),
    }
}

/// Evaluate a [`CrossPlayerAggregate`] across `players`.
pub fn evaluate_aggregate(
    players: &[Player],
    ctx: PlayerTargetContext<'_>,
    aggregate: &CrossPlayerAggregate,
) -> i32 {
    let unused_for = |pid: usize| {
        ctx.effective_unused_penalties
            .and_then(|s| s.get(pid).copied())
    };
    match aggregate {
        CrossPlayerAggregate::CountMatching { selector } => {
            resolve_players(players, ctx, selector).len() as i32
        }
        CrossPlayerAggregate::Sum { selector, metric } => resolve_players(players, ctx, selector)
            .into_iter()
            .map(|pid| evaluate_metric(&players[pid], *metric, ctx.cards, unused_for(pid)))
            .sum(),
        CrossPlayerAggregate::Max { selector, metric } => resolve_players(players, ctx, selector)
            .into_iter()
            .map(|pid| evaluate_metric(&players[pid], *metric, ctx.cards, unused_for(pid)))
            .max()
            .unwrap_or(0),
        CrossPlayerAggregate::Min { selector, metric } => resolve_players(players, ctx, selector)
            .into_iter()
            .map(|pid| evaluate_metric(&players[pid], *metric, ctx.cards, unused_for(pid)))
            .min()
            .unwrap_or(0),
        CrossPlayerAggregate::PlayerCount => players.len() as i32,
    }
}

// ---------------------------------------------------------------------------
// V12: Resource transfer, targeted grants, space-use taxes, and affected-player choices
// ---------------------------------------------------------------------------

/// Atomically transfer `amount` of `good` from `from` player to `to` player.
pub fn transfer_resource(
    players: &mut [Player],
    from: usize,
    to: usize,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if from >= players.len() || to >= players.len() {
        return Err("player index out of range".into());
    }
    if amount == 0 || from == to {
        return Ok(());
    }
    let current = players[from].supply.get(good);
    if current < amount {
        return Err(format!("insufficient {good:?} to transfer"));
    }
    let dest_next = players[to]
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    players[from].supply.set(good, current - amount);
    players[to].supply.set(good, dest_next);
    Ok(())
}

/// A targeted resource grant attached to a cross-player trigger (V12).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetedGoodGrant {
    pub target: PlayerSelector,
    pub good: Good,
    pub amount: u32,
}

/// An option presented to each affected player in an `OnPlayAffectedPlayerChoice` effect (V12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerChoiceOption {
    GainGood { good: Good, amount: u32 },
    GainAnimal { animal: Animal, amount: u32 },
}

/// A single space-use tax obligation owed by the acting player to a card owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceUseTaxObligation {
    pub card_id: String,
    pub recipient: usize,
    pub cost: Vec<(Good, u32)>,
    pub if_cannot_pay_illegal: bool,
}

/// Collect all space-use taxes triggered when `actor` uses `space`.
pub fn required_space_use_taxes(
    players: &[Player],
    actor: usize,
    space: Space,
    cards: &CardSet,
) -> Vec<SpaceUseTaxObligation> {
    let mut out = Vec::new();
    for (owner_id, owner) in players.iter().enumerate() {
        for card_id in &owner.played_cards {
            let Some(def) = cards.definition(card_id) else {
                continue;
            };
            for effect in &def.effects {
                if let CardEffect::SpaceUseTax {
                    space: tax_space,
                    actor_scope,
                    cost,
                    if_cannot_pay_illegal,
                } = effect
                {
                    if *tax_space == space && actor_scope.matches(owner_id, actor) {
                        out.push(SpaceUseTaxObligation {
                            card_id: card_id.clone(),
                            recipient: owner_id,
                            cost: cost.clone(),
                            if_cannot_pay_illegal: *if_cannot_pay_illegal,
                        });
                    }
                }
            }
        }
    }
    out
}

/// Check whether `actor` can afford every mandatory space-use tax on `space`.
pub fn can_pay_space_use_taxes(
    players: &[Player],
    actor: usize,
    space: Space,
    cards: &CardSet,
) -> bool {
    let taxes = required_space_use_taxes(players, actor, space, cards);
    if taxes.is_empty() {
        return true;
    }
    let mut required: BTreeMap<Good, u32> = BTreeMap::new();
    for tax in &taxes {
        if tax.if_cannot_pay_illegal && tax.recipient != actor {
            for &(good, amount) in &tax.cost {
                *required.entry(good).or_insert(0) += amount;
            }
        }
    }
    required
        .into_iter()
        .all(|(good, amount)| players[actor].supply.get(good) >= amount)
}

/// Execute all space-use taxes when `actor` enters `space`.
pub fn pay_space_use_taxes(
    players: &mut [Player],
    actor: usize,
    space: Space,
    cards: &CardSet,
) -> Result<(), String> {
    let taxes = required_space_use_taxes(players, actor, space, cards);
    if taxes.is_empty() {
        return Ok(());
    }
    if !can_pay_space_use_taxes(players, actor, space, cards) {
        return Err(format!(
            "cannot afford mandatory space-use tax on {space:?}"
        ));
    }
    for tax in taxes {
        if tax.recipient == actor {
            continue;
        }
        let affordable = tax
            .cost
            .iter()
            .all(|&(g, amt)| players[actor].supply.get(g) >= amt);
        if !affordable {
            if tax.if_cannot_pay_illegal {
                return Err(format!(
                    "cannot afford mandatory space-use tax on {space:?}"
                ));
            }
            continue;
        }
        for &(good, amount) in &tax.cost {
            transfer_resource(players, actor, tax.recipient, good, amount)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// V06: Extended end-game scoring formulas & unified cross-player scoring
// ---------------------------------------------------------------------------

/// Division rounding mode for fractional scoring formulas (e.g. D031 Storeroom 0.5pt ceil).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundingMode {
    Floor,
    Ceil,
}

/// Divide `numerator` by `divisor` using `rounding` (for non-negative numerators; negative
/// numerators fall back to standard integer division).
pub fn apply_div_rounding(numerator: i32, divisor: u32, rounding: RoundingMode) -> i32 {
    if divisor == 0 {
        return 0;
    }
    let d = divisor as i32;
    if numerator <= 0 {
        return numerator / d;
    }
    match rounding {
        RoundingMode::Floor => numerator / d,
        RoundingMode::Ceil => (numerator + d - 1) / d,
    }
}

/// Entity collection scored per-element by [`ScoringFormula::PerEntityThresholdSum`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FarmEntityCollection {
    /// Each planted/unplanted field tile on the farm.
    Fields,
    /// Each enclosed pasture on the farm.
    Pastures,
    /// Each unfenced stable on the farm.
    UnfencedStables,
}

/// Composable scoring bonus formula (V06).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoringFormula {
    /// Fixed points awarded to every targeted player.
    Flat { points: i32 },
    /// `(metric * multiplier) / divisor` with `Floor` or `Ceil` rounding and optional cap.
    PerMetric {
        metric: PlayerMetric,
        multiplier: i32,
        divisor: u32,
        rounding: RoundingMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cap: Option<i32>,
    },
    /// Award `points` if `metric >= thresholds_1_to_6[player_count - 1]` (B035 Hook Knife).
    PlayerCountThresholdBonus {
        metric: PlayerMetric,
        thresholds_1_to_6: [u32; 6],
        points: i32,
    },
    /// Pay `food_per_space` food per unused farm space to negate its -1 VP penalty (D132 Hide Farmer).
    /// Never produces positive points; reduces the `unused` penalty toward 0 so it also
    /// interacts accurately with zero-negative-point checks (C135 Constable).
    NegateUnusedSpacePenaltyWithFood { food_per_space: u32 },
    /// Points proportional to a cross-player aggregate (e.g. D154 Chimney Sweep:
    /// +1 per other player with a stone house).
    PerAggregate {
        aggregate: CrossPlayerAggregate,
        points_per_unit: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cap: Option<i32>,
    },
    /// Evaluate a threshold table per farm entity and sum the results (C099 / D029).
    /// Threshold entries are `(min_value, points)` sorted ascending; the highest met threshold applies.
    PerEntityThresholdSum {
        collection: FarmEntityCollection,
        thresholds: Vec<(u32, i32)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cap: Option<i32>,
    },
    /// Override standard family member scoring (3 pts/person -> `points_per_person`) (E159).
    OverrideFamilyPoints { points_per_person: i32 },
}

/// Complete cross-player end-game scoring bonus specification (V06 + V12).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossPlayerScoringBonus {
    pub target: PlayerSelector,
    pub formula: ScoringFormula,
}

/// Compute the unused-space penalty reduction (a non-negative integer `<= unused_spaces`)
/// granted by any `NegateUnusedSpacePenaltyWithFood` card owned by `player`.
fn compute_unused_penalty_negation(player: &Player, cards: &CardSet) -> i32 {
    let unused = evaluate_metric(player, PlayerMetric::UnusedFarmSpaces, Some(cards), None);
    if unused <= 0 {
        return 0;
    }
    let mut best_cost_per_space: Option<u32> = None;
    for cid in &player.played_cards {
        let Some(def) = cards.definition(cid) else {
            continue;
        };
        for eff in &def.effects {
            if let CardEffect::EndGameBonus {
                rule:
                    ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
                        formula: ScoringFormula::NegateUnusedSpacePenaltyWithFood { food_per_space },
                        ..
                    }),
            } = eff
            {
                if *food_per_space > 0 {
                    best_cost_per_space = Some(match best_cost_per_space {
                        Some(prev) => prev.min(*food_per_space),
                        None => *food_per_space,
                    });
                }
            }
        }
    }
    let Some(cost) = best_cost_per_space else {
        return 0;
    };
    let affordable = (player.supply.food / cost) as i32;
    unused.min(affordable)
}

fn evaluate_entity_threshold_sum(
    player: &Player,
    collection: FarmEntityCollection,
    thresholds: &[(u32, i32)],
    cap: Option<i32>,
) -> i32 {
    let entity_values: Vec<u32> = match collection {
        FarmEntityCollection::Fields => player
            .farm
            .iter()
            .filter_map(|cell| match cell.tile {
                Tile::Field { remaining, .. } => Some(remaining as u32),
                _ => None,
            })
            .collect(),
        FarmEntityCollection::Pastures => player.pastures.iter().map(|p| p.quantity).collect(),
        FarmEntityCollection::UnfencedStables => player
            .farm
            .iter()
            .filter(|cell| cell.stable && !matches!(cell.tile, Tile::Pasture { .. }))
            .map(|cell| u32::from(cell.stable_animal.is_some()))
            .collect(),
    };
    let mut sum = 0i32;
    for val in entity_values {
        let pts = thresholds
            .iter()
            .filter(|&&(min_v, _)| val >= min_v)
            .map(|&(_, p)| p)
            .next_back()
            .unwrap_or(0);
        sum += pts;
    }
    if let Some(c) = cap {
        sum.min(c)
    } else {
        sum
    }
}

/// Evaluate a single [`ScoringFormula`] for a specific `recipient` player in `players`.
pub fn evaluate_scoring_formula(
    players: &[Player],
    recipient: usize,
    ctx: PlayerTargetContext<'_>,
    formula: &ScoringFormula,
) -> i32 {
    let player = &players[recipient];
    let unused_override = ctx
        .effective_unused_penalties
        .and_then(|s| s.get(recipient).copied());
    match formula {
        ScoringFormula::Flat { points } => *points,
        ScoringFormula::PerMetric {
            metric,
            multiplier,
            divisor,
            rounding,
            cap,
        } => {
            let m = evaluate_metric(player, *metric, ctx.cards, unused_override);
            let raw = apply_div_rounding(m.saturating_mul(*multiplier), *divisor, *rounding);
            if let Some(c) = cap {
                raw.min(*c)
            } else {
                raw
            }
        }
        ScoringFormula::PlayerCountThresholdBonus {
            metric,
            thresholds_1_to_6,
            points,
        } => {
            let idx = players.len().clamp(1, 6) - 1;
            let threshold = thresholds_1_to_6[idx] as i32;
            let val = evaluate_metric(player, *metric, ctx.cards, unused_override);
            if val >= threshold {
                *points
            } else {
                0
            }
        }
        // Applied in phase 1 (unused-penalty adjustment) so it is not double-counted.
        ScoringFormula::NegateUnusedSpacePenaltyWithFood { .. } => 0,
        ScoringFormula::PerAggregate {
            aggregate,
            points_per_unit,
            cap,
        } => {
            let agg = evaluate_aggregate(players, ctx, aggregate);
            let raw = agg.saturating_mul(*points_per_unit);
            if let Some(c) = cap {
                raw.min(*c)
            } else {
                raw
            }
        }
        ScoringFormula::PerEntityThresholdSum {
            collection,
            thresholds,
            cap,
        } => evaluate_entity_threshold_sum(player, *collection, thresholds, *cap),
        ScoringFormula::OverrideFamilyPoints { points_per_person } => {
            let standard = player.family as i32 * 3;
            let overridden = player.family as i32 * *points_per_person;
            overridden - standard
        }
    }
}

/// Evaluate single-player fallback for `CrossPlayerScoringBonus` when only one `&Player` is
/// available (e.g. `score_with_cards` without a `&[Player]` slice).
///
/// Cross-player selectors (`AllTiedMost`, `SoleMost`, etc.) and player-count-dependent formulas
/// return 0 here and are evaluated accurately by [`score_player_with_cross_player_bonuses`].
pub fn evaluate_single_player_fallback(
    player: &Player,
    cards: &CardSet,
    spec: &CrossPlayerScoringBonus,
) -> i32 {
    if !matches!(spec.target, PlayerSelector::Owner) {
        return 0;
    }
    match &spec.formula {
        ScoringFormula::Flat { points } => *points,
        ScoringFormula::PerMetric {
            metric,
            multiplier,
            divisor,
            rounding,
            cap,
        } => {
            let m = evaluate_metric(player, *metric, Some(cards), None);
            let raw = apply_div_rounding(m.saturating_mul(*multiplier), *divisor, *rounding);
            if let Some(c) = cap {
                raw.min(*c)
            } else {
                raw
            }
        }
        ScoringFormula::NegateUnusedSpacePenaltyWithFood { food_per_space } => {
            if *food_per_space == 0 {
                return 0;
            }
            let unused = evaluate_metric(player, PlayerMetric::UnusedFarmSpaces, Some(cards), None);
            let affordable = (player.supply.food / *food_per_space) as i32;
            unused.min(affordable)
        }
        ScoringFormula::PerEntityThresholdSum {
            collection,
            thresholds,
            cap,
        } => evaluate_entity_threshold_sum(player, *collection, thresholds, *cap),
        ScoringFormula::OverrideFamilyPoints { points_per_person } => {
            let standard = player.family as i32 * 3;
            let overridden = player.family as i32 * *points_per_person;
            overridden - standard
        }
        ScoringFormula::PlayerCountThresholdBonus { .. } | ScoringFormula::PerAggregate { .. } => 0,
    }
}

/// Compute the full public [`Score`] for `player_id` across all `players`, including:
/// 1. Standard 2016 Revised Edition categories (`score.rs`)
/// 2. Unused-space penalty negations (e.g. D132 Hide Farmer) applied to the effective `unused`
///    category so downstream zero-negative checks (e.g. C135 Constable) see the negated penalty
/// 3. Legacy single-player `ScoreBonusRule` bonuses (`crate::cards::end_game_bonus`)
/// 4. Cross-player `CrossPlayerScoringBonus` effects from EVERY player's played cards
///    (e.g. B136 House Steward, C136 Ranch Provost, D135, D136, E135, B035, D031, C134).
pub fn score_player_with_cross_player_bonuses(
    players: &[Player],
    player_id: usize,
    cards: &CardSet,
) -> Score {
    let player = &players[player_id];
    let mut result = score(player);

    // Phase 1: compute effective unused-space penalties for every player (D132 Hide Farmer).
    let effective_unused: Vec<i32> = players
        .iter()
        .map(|p| {
            let base_unused =
                -(evaluate_metric(p, PlayerMetric::UnusedFarmSpaces, Some(cards), None));
            let negated = compute_unused_penalty_negation(p, cards);
            (base_unused + negated).min(0)
        })
        .collect();

    let own_negated = compute_unused_penalty_negation(player, cards);
    if own_negated > 0 {
        let new_unused = effective_unused[player_id];
        let old_unused = result.categories.get("unused").copied().unwrap_or(0);
        result.categories.insert("unused".to_owned(), new_unused);
        result.total += new_unused - old_unused;
    }

    // Phase 2: standard single-player card bonuses (excluding CrossPlayerBonus, handled in Phase 3).
    let legacy_bonus = legacy_end_game_bonus_only(cards, player);

    // Phase 3: cross-player bonuses from ALL players' played cards that target `player_id`.
    let mut cross_bonus = 0i32;
    for (owner_id, owner) in players.iter().enumerate() {
        for cid in &owner.played_cards {
            let Some(def) = cards.definition(cid) else {
                continue;
            };
            for effect in &def.effects {
                if let CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CrossPlayerBonus(spec),
                } = effect
                {
                    let ctx = PlayerTargetContext {
                        owner: owner_id,
                        actor: None,
                        active_player: 0,
                        cards: Some(cards),
                        effective_unused_penalties: Some(&effective_unused),
                    };
                    let recipients = resolve_players(players, ctx, &spec.target);
                    if recipients.contains(&player_id) {
                        cross_bonus +=
                            evaluate_scoring_formula(players, player_id, ctx, &spec.formula);
                    }
                }
            }
        }
    }

    let total_card_bonus = legacy_bonus + cross_bonus;
    result
        .categories
        .insert("card_bonus".to_owned(), total_card_bonus);
    result.total += total_card_bonus;
    result
}

/// Evaluate only legacy (non-`CrossPlayerBonus`) `EndGameBonus` rules for `player`.
fn legacy_end_game_bonus_only(cards: &CardSet, player: &Player) -> i32 {
    let mut filtered = cards.clone();
    for def in &mut filtered.definitions {
        def.effects.retain(|e| {
            !matches!(
                e,
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CrossPlayerBonus(_)
                }
            )
        });
    }
    crate::cards::end_game_bonus(&filtered, player)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_floor_and_ceil() {
        assert_eq!(apply_div_rounding(0, 2, RoundingMode::Ceil), 0);
        assert_eq!(apply_div_rounding(1, 2, RoundingMode::Ceil), 1);
        assert_eq!(apply_div_rounding(2, 2, RoundingMode::Ceil), 1);
        assert_eq!(apply_div_rounding(3, 2, RoundingMode::Ceil), 2);
        assert_eq!(apply_div_rounding(4, 2, RoundingMode::Ceil), 2);
        assert_eq!(apply_div_rounding(3, 2, RoundingMode::Floor), 1);
    }

    #[test]
    fn selectors_cover_neighbors_all_ties_sole_and_empty() {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        // Default rooms = 2 for all players; give player 1 and 2 a 3rd room.
        players[1].farm[2].tile = Tile::Room;
        players[2].farm[2].tile = Tile::Room;

        let ctx = PlayerTargetContext::for_event(0, 2, 1);
        assert_eq!(
            resolve_players(&players, ctx, &PlayerSelector::Owner),
            vec![0]
        );
        assert_eq!(
            resolve_players(&players, ctx, &PlayerSelector::ActingPlayer),
            vec![2]
        );
        assert_eq!(
            resolve_players(&players, ctx, &PlayerSelector::LeftNeighbor),
            vec![1]
        );
        assert_eq!(
            resolve_players(&players, ctx, &PlayerSelector::RightNeighbor),
            vec![2]
        );
        assert_eq!(
            resolve_players(&players, ctx, &PlayerSelector::AllOtherPlayers),
            vec![1, 2]
        );
        assert_eq!(
            resolve_players(&players, ctx, &PlayerSelector::AllPlayers),
            vec![1, 2, 0]
        );
        // Tie for most rooms between players 1 and 2
        assert_eq!(
            resolve_players(
                &players,
                ctx,
                &PlayerSelector::AllTiedMost {
                    metric: PlayerMetric::Rooms,
                    require_positive: true,
                }
            ),
            vec![1, 2]
        );
        assert_eq!(
            resolve_players(
                &players,
                ctx,
                &PlayerSelector::SoleMost {
                    metric: PlayerMetric::Rooms,
                    require_positive: true,
                }
            ),
            Vec::<usize>::new()
        );
        // Sole least rooms is player 0
        assert_eq!(
            resolve_players(
                &players,
                ctx,
                &PlayerSelector::SoleLeast {
                    metric: PlayerMetric::Rooms,
                }
            ),
            vec![0]
        );
        // Nobody has any vegetables -> require_positive yields empty
        assert_eq!(
            resolve_players(
                &players,
                ctx,
                &PlayerSelector::AllTiedMost {
                    metric: PlayerMetric::VegetablesOnFields,
                    require_positive: true,
                }
            ),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn transfer_resource_is_atomic() {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].supply.food = 2;
        players[1].supply.food = 1;
        transfer_resource(&mut players, 0, 1, Good::Food, 2).unwrap();
        assert_eq!(players[0].supply.food, 0);
        assert_eq!(players[1].supply.food, 3);
        assert!(transfer_resource(&mut players, 0, 1, Good::Food, 1).is_err());
        assert_eq!(players[0].supply.food, 0);
        assert_eq!(players[1].supply.food, 3);
    }

    #[test]
    fn aggregate_counts_and_sums_across_players() {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[0].house = House::Wood;
        players[1].house = House::Stone;
        players[2].house = House::Stone;
        let ctx = PlayerTargetContext::for_event(0, 0, 0);
        let stone_others = CrossPlayerAggregate::CountMatching {
            selector: PlayerSelector::Matching {
                predicate: PlayerPredicate::HouseIs {
                    house: House::Stone,
                },
                exclude_owner: true,
            },
        };
        assert_eq!(evaluate_aggregate(&players, ctx, &stone_others), 2);
        let total_rooms = CrossPlayerAggregate::Sum {
            selector: PlayerSelector::AllPlayers,
            metric: PlayerMetric::Rooms,
        };
        assert_eq!(evaluate_aggregate(&players, ctx, &total_rooms), 6);
    }
}

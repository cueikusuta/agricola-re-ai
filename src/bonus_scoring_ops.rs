//! Shared Rust foundation for the remaining 4 bonus-point cards in Issue #345:
//! - `C098` Cube Cutter (サイコロ彫り): optional harvest field-phase exchange
//!   (exactly 1 wood + 1 food -> 1 bonus point, at most once per harvest).
//! - `C099` Garden Designer (ガーデンデザイナー): start-of-scoring decision to
//!   place food onto empty fields; each field holding exactly 1/4/7 food scores
//!   1/2/3 bonus points (other counts score 0).
//! - `D099` Earthenware Potter (土器作り): if played in round 4 or earlier, after
//!   the final harvest the owner may pay 1 clay per person (up to family size)
//!   for 1 bonus point each.
//! - `A100` Curator (後見人): in each round's returning-home phase, if at least
//!   3 of the owner's persons return from accumulation spaces, the owner may
//!   pay 1 food for 1 bonus point (at most once per round).
//!
//! All state additions follow the `LOG_VERSION=5` compatibility contract:
//! `Player::played_card_rounds` uses `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`
//! and is excluded from `PlayerHashMaterialV5`, keeping legacy saves,
//! `state_hash`, `verified_basic_card_set`, and MCTS digests byte-identical.

use crate::cards::CardSet;
use crate::model::{Good, Improvement, Player, PublicState, Space, Tile};
use crate::score::{score_with_cards, Score};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// 1. Card Play-Round Ledger (Issue #345 Item 4 — D099)
// ---------------------------------------------------------------------------

/// Record the round (`1..=14`) in which `card_id` entered play for `player`.
///
/// If `card_id` already has a recorded play round, the earliest recorded round
/// is preserved so idempotent re-calls never overwrite the original play round.
pub fn record_card_play_round(player: &mut Player, card_id: impl Into<String>, round: u8) {
    player
        .played_card_rounds
        .entry(card_id.into())
        .or_insert(round);
}

/// Return the round in which `card_id` was played by `player`, if recorded.
pub fn card_play_round(player: &Player, card_id: &str) -> Option<u8> {
    player.played_card_rounds.get(card_id).copied()
}

/// Return `true` if `card_id` was played by `player` in round `max_round` or earlier.
pub fn was_card_played_by_round(player: &Player, card_id: &str, max_round: u8) -> bool {
    match card_play_round(player, card_id) {
        Some(round) => round <= max_round,
        None => false,
    }
}

/// Record a play round when a scoring rule needs the historical play round.
///
/// C100 uses the same ledger as D099 and E140. Keeping this check in one
/// helper lets both the boardless play projection and the full dispatcher
/// record the round without making the legacy on-play projection handle an
/// `EndGameBonus` effect as though it were an immediate on-play effect.
pub fn record_play_round_for_scoring(
    card: &crate::cards::CardDefinition,
    player: &mut Player,
    card_id: &str,
    round: u8,
) {
    if !(1..=14).contains(&round) {
        return;
    }
    let needs_play_round = card.effects.iter().any(|effect| {
        matches!(
            effect,
            crate::cards::CardEffect::EndGameBonus {
                rule: crate::cards::ScoreBonusRule::RoomsExceedPeoplePlayedByRound11
            }
        )
    });
    if needs_play_round {
        record_card_play_round(player, card_id, round);
    }
}

// ---------------------------------------------------------------------------
// 2. Harvest-Phase & Post-Final-Harvest Bonus Exchanges (Issue #345 Item 1 — C098, D099)
// ---------------------------------------------------------------------------

/// Harvest sub-phase where an optional bonus-point exchange may occur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestBonusPhase {
    /// Field phase of each harvest (e.g. C098 Cube Cutter).
    FieldPhase,
    /// Feeding phase of a harvest.
    FeedingPhase,
    /// Breeding phase of a harvest.
    BreedingPhase,
    /// Immediately after the final harvest (round 14; e.g. D099 Earthenware Potter).
    AfterFinalHarvest,
}

/// Upper bound on how many times a harvest bonus exchange rule may be applied
/// in a single trigger window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestExchangeCap {
    /// Fixed maximum number of exchanges per trigger (e.g. `1` for C098).
    Fixed(u32),
    /// Up to the owner's current family member count (`player.family`; e.g. D099).
    UpToFamilySize,
}

/// Rule describing an optional resource-to-bonus-point exchange during or
/// immediately after a harvest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestBonusExchangeRule {
    pub card_id: String,
    pub phase: HarvestBonusPhase,
    pub cost_per_exchange: Vec<(Good, u32)>,
    pub points_per_exchange: i32,
    pub cap: HarvestExchangeCap,
    /// Optional inclusive round ceiling for when the card must have been played
    /// (e.g. `Some(4)` for D099 Earthenware Potter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_play_round: Option<u8>,
    /// Optional good granted to every OTHER player when the exchange is accepted
    /// (e.g. `Some((Good::Food, 1))` for C029 Beer Table).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_players_gain: Option<(Good, u32)>,
    /// If set, the exchange is offered only when at least one player (any seat)
    /// has the named improvement in play (e.g. B101 requires any player's
    /// Joinery / 家具製作所). `None` means no cross-player precondition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_any_player_improvement: Option<Improvement>,
}

impl HarvestBonusExchangeRule {
    /// Preset for `C098` Cube Cutter (サイコロ彫り): in each harvest's field
    /// phase, optionally pay exactly 1 wood + 1 food for 1 bonus point (once).
    pub fn c098_cube_cutter() -> Self {
        Self {
            card_id: "C098".to_owned(),
            phase: HarvestBonusPhase::FieldPhase,
            cost_per_exchange: vec![(Good::Wood, 1), (Good::Food, 1)],
            points_per_exchange: 1,
            cap: HarvestExchangeCap::Fixed(1),
            max_play_round: None,
            other_players_gain: None,
            require_any_player_improvement: None,
        }
    }

    /// Preset for `D099` Earthenware Potter (土器作り): if played in round 4 or
    /// earlier, after the final harvest optionally pay 1 clay per person (up to
    /// family size) for 1 bonus point each.
    pub fn d099_earthenware_potter() -> Self {
        Self {
            card_id: "D099".to_owned(),
            phase: HarvestBonusPhase::AfterFinalHarvest,
            cost_per_exchange: vec![(Good::Clay, 1)],
            points_per_exchange: 1,
            cap: HarvestExchangeCap::UpToFamilySize,
            max_play_round: Some(4),
            other_players_gain: None,
            require_any_player_improvement: None,
        }
    }

    /// Preset for `C029` Beer Table (ビアテーブル): at the end of each harvest's
    /// field phase, optionally pay 1 grain for 2 bonus points, and every other
    /// player gains 1 food.
    pub fn c029_beer_table() -> Self {
        Self {
            card_id: "C029".to_owned(),
            phase: HarvestBonusPhase::FieldPhase,
            cost_per_exchange: vec![(Good::Grain, 1)],
            points_per_exchange: 2,
            cap: HarvestExchangeCap::Fixed(1),
            max_play_round: None,
            other_players_gain: Some((Good::Food, 1)),
            require_any_player_improvement: None,
        }
    }
}

/// Serializable pause/resume cursor for harvest-phase decisions so the engine
/// can pause mid-harvest and resume cleanly without discarding `Paused` states.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestPausePoint {
    pub round: u8,
    pub phase: HarvestBonusPhase,
    pub active_player: usize,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub resolved_card_ids: BTreeSet<String>,
}

impl HarvestPausePoint {
    /// Create a new pause cursor at the start of `phase` for `active_player`.
    pub fn new(round: u8, phase: HarvestBonusPhase, active_player: usize) -> Self {
        Self {
            round,
            phase,
            active_player,
            resolved_card_ids: BTreeSet::new(),
        }
    }

    /// Mark `card_id` as resolved for the current player in this harvest sub-phase.
    pub fn mark_resolved(&mut self, card_id: impl Into<String>) {
        self.resolved_card_ids.insert(card_id.into());
    }

    /// Return `true` if `card_id` has already been resolved for the current player.
    pub fn is_resolved(&self, card_id: &str) -> bool {
        self.resolved_card_ids.contains(card_id)
    }

    /// Advance to the next player in `0..player_count`, clearing per-player
    /// resolved cards. Returns `None` once all players have been processed.
    pub fn advance_player(&mut self, player_count: usize) -> Option<usize> {
        let next = self.active_player + 1;
        if next >= player_count {
            return None;
        }
        self.active_player = next;
        self.resolved_card_ids.clear();
        Some(next)
    }
}

fn aggregate_costs(cost_items: &[(Good, u32)]) -> Result<BTreeMap<Good, u32>, String> {
    let mut totals = BTreeMap::<Good, u32>::new();
    for &(good, amount) in cost_items {
        if amount == 0 {
            continue;
        }
        let entry = totals.entry(good).or_insert(0);
        *entry = entry
            .checked_add(amount)
            .ok_or_else(|| "exchange cost overflow".to_owned())?;
    }
    Ok(totals)
}

/// Compute the maximum number of exchanges `player` can legally and affordably
/// execute for `rule` right now.
pub fn max_affordable_harvest_exchanges(player: &Player, rule: &HarvestBonusExchangeRule) -> u32 {
    if let Some(max_round) = rule.max_play_round {
        if !was_card_played_by_round(player, &rule.card_id, max_round) {
            return 0;
        }
    }
    let cap_limit = match rule.cap {
        HarvestExchangeCap::Fixed(limit) => limit,
        HarvestExchangeCap::UpToFamilySize => u32::from(player.family),
    };
    if cap_limit == 0 {
        return 0;
    }
    let unit_costs = match aggregate_costs(&rule.cost_per_exchange) {
        Ok(costs) => costs,
        Err(_) => return 0,
    };
    if unit_costs.is_empty() {
        return cap_limit;
    }
    let mut supply_limit = cap_limit;
    for (good, unit_cost) in unit_costs {
        let affordable = player.supply.get(good) / unit_cost;
        supply_limit = supply_limit.min(affordable);
    }
    supply_limit
}

/// Apply `exchanges` executions of `rule` for `player`, deducting goods from
/// `player.supply` and adding earned points to `player.bonus_points`.
///
/// Passing `exchanges == 0` represents declining the optional exchange and
/// succeeds with `Ok(0)` without mutating `player`.
pub fn apply_harvest_bonus_exchange(
    player: &mut Player,
    rule: &HarvestBonusExchangeRule,
    exchanges: u32,
) -> Result<i32, String> {
    if exchanges == 0 {
        return Ok(0);
    }
    if let Some(max_round) = rule.max_play_round {
        if !was_card_played_by_round(player, &rule.card_id, max_round) {
            return Err(format!(
                "card {} was not played by round {}",
                rule.card_id, max_round
            ));
        }
    }
    let max_allowed = max_affordable_harvest_exchanges(player, rule);
    if exchanges > max_allowed {
        return Err(format!(
            "requested {} exchanges for {}, max allowed is {}",
            exchanges, rule.card_id, max_allowed
        ));
    }
    let unit_costs = aggregate_costs(&rule.cost_per_exchange)?;
    let mut total_payments = Vec::with_capacity(unit_costs.len());
    for (good, unit_cost) in unit_costs {
        let total = unit_cost
            .checked_mul(exchanges)
            .ok_or_else(|| "exchange payment overflow".to_owned())?;
        if player.supply.get(good) < total {
            return Err(format!("insufficient {:?}", good));
        }
        total_payments.push((good, total));
    }
    let exchanges_i32 =
        i32::try_from(exchanges).map_err(|_| "exchange count overflow".to_owned())?;
    let points = rule
        .points_per_exchange
        .checked_mul(exchanges_i32)
        .ok_or_else(|| "bonus points overflow".to_owned())?;
    let next_bonus = player
        .bonus_points
        .checked_add(points)
        .ok_or_else(|| "bonus points overflow".to_owned())?;

    for (good, total) in total_payments {
        player.supply.pay(good, total)?;
    }
    player.bonus_points = next_bonus;
    Ok(points)
}

// ---------------------------------------------------------------------------
// 3. Returning-Home Phase Accumulation Returns & Exchange (Issue #345 Item 2 — A100)
// ---------------------------------------------------------------------------

/// Return `true` if `space` is an accumulation action space in Agricola:
/// Revised Edition (2016) — covering both resource accumulation spaces and
/// animal accumulation spaces (`SheepMarket`, `PigMarket`, `CattleMarket`).
///
/// Non-accumulating spaces such as `MeetingPlace`, `DayLaborer`, `Farmland`,
/// and `Lessons` return `false`.
pub fn is_accumulation_space(space: Space) -> bool {
    matches!(
        space,
        Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers
            | Space::SheepMarket
            | Space::PigMarket
            | Space::CattleMarket
    )
}

/// Count how many spaces in a player's per-round `used_spaces` set are
/// accumulation spaces (used by `A100` Curator at the returning-home phase).
pub fn count_returned_from_accumulation(used_spaces: &BTreeSet<Space>) -> usize {
    used_spaces
        .iter()
        .filter(|&&space| is_accumulation_space(space))
        .count()
}

/// Count how many persons `player_id` returns from accumulation spaces based on
/// `PublicState::used_by_player`.
pub fn count_player_returned_from_accumulation(public: &PublicState, player_id: usize) -> usize {
    match public.used_by_player.get(player_id) {
        Some(used_spaces) => count_returned_from_accumulation(used_spaces),
        None => 0,
    }
}

/// Rule describing an optional returning-home phase bonus-point exchange gated
/// on how many of the owner's persons return from accumulation spaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningHomeExchangeRule {
    pub card_id: String,
    pub min_accumulation_returns: usize,
    pub cost: Vec<(Good, u32)>,
    pub points: i32,
    pub max_per_round: u32,
}

impl ReturningHomeExchangeRule {
    /// Preset for `A100` Curator (後見人): if at least 3 own persons return
    /// from accumulation spaces in the returning-home phase, optionally pay
    /// 1 food for 1 bonus point (at most once per round).
    pub fn a100_curator() -> Self {
        Self {
            card_id: "A100".to_owned(),
            min_accumulation_returns: 3,
            cost: vec![(Good::Food, 1)],
            points: 1,
            max_per_round: 1,
        }
    }
}

/// Return `true` if `player` can execute `rule` in the current returning-home
/// phase given their `used_spaces` and `uses_this_round`.
pub fn can_execute_returning_home_exchange(
    player: &Player,
    used_spaces: &BTreeSet<Space>,
    rule: &ReturningHomeExchangeRule,
    uses_this_round: u32,
) -> bool {
    if uses_this_round >= rule.max_per_round {
        return false;
    }
    if count_returned_from_accumulation(used_spaces) < rule.min_accumulation_returns {
        return false;
    }
    let unit_costs = match aggregate_costs(&rule.cost) {
        Ok(costs) => costs,
        Err(_) => return false,
    };
    unit_costs
        .iter()
        .all(|(&good, &amount)| player.supply.get(good) >= amount)
}

/// Execute (or decline) a returning-home phase exchange for `player`.
///
/// Passing `accept == false` declines the optional exchange and returns `Ok(0)`.
/// On acceptance, validates threshold, per-round frequency, and supply, then
/// deducts goods from `player.supply` and adds `rule.points` to
/// `player.bonus_points`.
pub fn apply_returning_home_exchange(
    player: &mut Player,
    used_spaces: &BTreeSet<Space>,
    rule: &ReturningHomeExchangeRule,
    uses_this_round: u32,
    accept: bool,
) -> Result<i32, String> {
    if !accept {
        return Ok(0);
    }
    if uses_this_round >= rule.max_per_round {
        return Err(format!(
            "card {} already reached per-round limit {}",
            rule.card_id, rule.max_per_round
        ));
    }
    let returned = count_returned_from_accumulation(used_spaces);
    if returned < rule.min_accumulation_returns {
        return Err(format!(
            "card {} requires at least {} accumulation returns, got {}",
            rule.card_id, rule.min_accumulation_returns, returned
        ));
    }
    let unit_costs = aggregate_costs(&rule.cost)?;
    for (&good, &amount) in &unit_costs {
        if player.supply.get(good) < amount {
            return Err(format!("insufficient {:?}", good));
        }
    }
    let next_bonus = player
        .bonus_points
        .checked_add(rule.points)
        .ok_or_else(|| "bonus points overflow".to_owned())?;

    for (good, amount) in unit_costs {
        player.supply.pay(good, amount)?;
    }
    player.bonus_points = next_bonus;
    Ok(rule.points)
}

// ---------------------------------------------------------------------------
// 4. Start-of-Scoring Empty-Field Food Placement (Issue #345 Item 3 — C099)
// ---------------------------------------------------------------------------

/// Exact-match per-field threshold table (e.g. `1 -> 1`, `4 -> 2`, `7 -> 3`
/// for `C099` Garden Designer; intermediate counts such as 2, 3, 5, 6 yield 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerFieldThresholdTable {
    pub entries: Vec<(u32, i32)>,
}

impl PerFieldThresholdTable {
    /// Preset for `C099` Garden Designer (ガーデンデザイナー):
    /// each empty field ending up with exactly 1 / 4 / 7 food yields 1 / 2 / 3
    /// bonus points; any other food count yields 0.
    pub fn c099_garden_designer() -> Self {
        Self {
            entries: vec![(1, 1), (4, 2), (7, 3)],
        }
    }

    /// Return the bonus points awarded for a single field holding `amount`
    /// tokens, using exact-match lookup.
    pub fn points_for_amount(&self, amount: u32) -> i32 {
        for &(exact, pts) in &self.entries {
            if exact == amount {
                return pts;
            }
        }
        0
    }
}

/// Player decision at the start of scoring: map of `farm_cell_index -> food`
/// tokens placed onto empty fields.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmptyFieldFoodPlacement {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placements: BTreeMap<usize, u32>,
}

impl EmptyFieldFoodPlacement {
    /// Return the total food spent across all targeted farm cells.
    pub fn total_food(&self) -> Result<u32, String> {
        let mut total = 0u32;
        for &amount in self.placements.values() {
            total = total
                .checked_add(amount)
                .ok_or_else(|| "empty-field food placement overflow".to_owned())?;
        }
        Ok(total)
    }
}

/// Return the sorted farm cell indices that are currently empty fields
/// (`Tile::Field { crop: None, remaining: 0 }`).
///
/// A field already holding C099 ガーデンデザイナー food is not empty any
/// more: the Lookout erratum for C099 ("This food is considered planted")
/// makes the placed fields count as planted, so consumers of this shared
/// helper (notably C033 緑化計画's tiered empty-field scoring) stop counting
/// them once the round-14 placement has been committed.
pub fn empty_field_indices(player: &Player) -> Vec<usize> {
    player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| {
            let holds_garden_food = player
                .garden_designer_food_on_fields
                .get(&idx)
                .is_some_and(|&amount| amount > 0);
            if !holds_garden_food
                && matches!(
                    cell.tile,
                    Tile::Field {
                        crop: None,
                        remaining: 0
                    }
                )
            {
                Some(idx)
            } else {
                None
            }
        })
        .collect()
}

/// Validate that `placement` targets only in-bounds empty fields on `player`
/// and spends at most `player.supply.food`. Returns the total food required.
pub fn validate_empty_field_food_placement(
    player: &Player,
    placement: &EmptyFieldFoodPlacement,
) -> Result<u32, String> {
    for (&cell_idx, &amount) in &placement.placements {
        if amount == 0 {
            continue;
        }
        let cell = player
            .farm
            .get(cell_idx)
            .ok_or_else(|| format!("farm cell index {} out of bounds", cell_idx))?;
        if !matches!(
            cell.tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ) {
            return Err(format!("farm cell {} is not an empty field", cell_idx));
        }
        // The start-of-scoring placement commits exactly once: a field that
        // already holds placed food is planted (Lookout erratum), so it can
        // never receive a second placement through a stale answer.
        if player
            .garden_designer_food_on_fields
            .get(&cell_idx)
            .is_some_and(|&placed| placed > 0)
        {
            return Err(format!("farm cell {} already holds placed food", cell_idx));
        }
    }
    let total_food = placement.total_food()?;
    if total_food > player.supply.food {
        return Err(format!(
            "insufficient Food: need {}, have {}",
            total_food, player.supply.food
        ));
    }
    Ok(total_food)
}

/// Compute the total bonus points scored by `placement` under `table`.
pub fn score_empty_field_food_placement(
    placement: &EmptyFieldFoodPlacement,
    table: &PerFieldThresholdTable,
) -> i32 {
    placement
        .placements
        .values()
        .map(|&amount| table.points_for_amount(amount))
        .sum()
}

/// Validate and apply a start-of-scoring empty-field food placement to
/// `player`, deducting food from `player.supply` and adding earned points to
/// `player.bonus_points`.
///
/// The placed amounts (positive entries only) are recorded on
/// `Player::garden_designer_food_on_fields`: the food is considered planted
/// (Lookout erratum for C099), so the targeted fields leave
/// [`empty_field_indices`] and cannot be placed on again.
pub fn apply_empty_field_food_placement(
    player: &mut Player,
    placement: &EmptyFieldFoodPlacement,
    table: &PerFieldThresholdTable,
) -> Result<i32, String> {
    let total_food = validate_empty_field_food_placement(player, placement)?;
    let points = score_empty_field_food_placement(placement, table);
    let next_bonus = player
        .bonus_points
        .checked_add(points)
        .ok_or_else(|| "bonus points overflow".to_owned())?;
    if total_food > 0 {
        player.supply.pay(Good::Food, total_food)?;
    }
    player.bonus_points = next_bonus;
    for (&cell_idx, &amount) in &placement.placements {
        if amount > 0 {
            player
                .garden_designer_food_on_fields
                .insert(cell_idx, amount);
        }
    }
    Ok(points)
}

/// Compute a globally optimal empty-field food allocation for `player` under
/// `table` (maximizing bonus points while breaking ties by spending less food).
pub fn optimal_empty_field_food_placement(
    player: &Player,
    table: &PerFieldThresholdTable,
) -> (EmptyFieldFoodPlacement, i32) {
    let fields = empty_field_indices(player);
    let available = player.supply.food;
    if fields.is_empty() || available == 0 {
        return (EmptyFieldFoodPlacement::default(), 0);
    }

    // Deduplicate positive threshold entries while preserving first-match semantics.
    let mut seen_costs = BTreeSet::new();
    let mut options = Vec::new();
    for &(cost, pts) in &table.entries {
        if cost > 0 && pts > 0 && cost <= available && seen_costs.insert(cost) {
            options.push((cost, pts));
        }
    }
    if options.is_empty() {
        return (EmptyFieldFoodPlacement::default(), 0);
    }

    let max_single_cost = options.iter().map(|&(c, _)| c).max().unwrap_or(0);
    let budget = (available as usize).min(fields.len().saturating_mul(max_single_cost as usize));
    let n = fields.len();

    let mut dp = vec![vec![0i32; budget + 1]; n + 1];
    let mut choice = vec![vec![0u32; budget + 1]; n + 1];

    for i in 0..n {
        for f in 0..=budget {
            let mut best_pts = dp[i][f];
            let mut best_food = 0u32;
            for &(cost, pts) in &options {
                let cost_usize = cost as usize;
                if cost_usize <= f {
                    let candidate = dp[i][f - cost_usize].saturating_add(pts);
                    if candidate > best_pts {
                        best_pts = candidate;
                        best_food = cost;
                    }
                }
            }
            dp[i + 1][f] = best_pts;
            choice[i + 1][f] = best_food;
        }
    }

    let max_pts = dp[n][budget];
    if max_pts <= 0 {
        return (EmptyFieldFoodPlacement::default(), 0);
    }
    let best_budget = dp[n]
        .iter()
        .position(|&pts| pts == max_pts)
        .unwrap_or(budget);

    let mut placements = BTreeMap::new();
    let mut rem = best_budget;
    for i in (1..=n).rev() {
        let used = choice[i][rem];
        if used > 0 {
            placements.insert(fields[i - 1], used);
            rem -= used as usize;
        }
    }

    (EmptyFieldFoodPlacement { placements }, max_pts)
}

/// Pure scoring preview that clones `player`, applies `placement` under
/// `table`, and computes `score_with_cards` without mutating the original
/// player state.
pub fn preview_score_with_empty_field_food(
    input: crate::score::ScoringInput<'_>,
    cards: &CardSet,
    placement: &EmptyFieldFoodPlacement,
    table: &PerFieldThresholdTable,
) -> Result<Score, String> {
    let mut cloned = input.player().clone();
    apply_empty_field_food_placement(&mut cloned, placement, table)?;
    Ok(score_with_cards(
        crate::score::ScoringInput::new(&cloned, input.hand_len()),
        cards,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Crop, Game};

    // -----------------------------------------------------------------------
    // 1. Card Play-Round Ledger (D099)
    // -----------------------------------------------------------------------

    #[test]
    fn play_round_ledger_records_and_checks_round_ceiling() {
        let mut player = Player::new(0, 2);
        assert_eq!(card_play_round(&player, "D099"), None);
        assert!(!was_card_played_by_round(&player, "D099", 4));

        record_card_play_round(&mut player, "D099", 4);
        // Re-recording a later round keeps the original play round.
        record_card_play_round(&mut player, "D099", 10);
        assert_eq!(card_play_round(&player, "D099"), Some(4));
        assert!(was_card_played_by_round(&player, "D099", 4));
        assert!(!was_card_played_by_round(&player, "D099", 3));

        record_card_play_round(&mut player, "C098", 5);
        assert!(!was_card_played_by_round(&player, "C098", 4));
        assert!(was_card_played_by_round(&player, "C098", 5));
    }

    // -----------------------------------------------------------------------
    // 2. Harvest-Phase Bonus Exchanges (C098 & D099) + Pause/Resume Cursor
    // -----------------------------------------------------------------------

    #[test]
    fn c098_field_phase_exchange_accept_decline_and_bounds() {
        let rule = HarvestBonusExchangeRule::c098_cube_cutter();
        let mut player = Player::new(0, 1);
        player.supply.gain(Good::Wood, 2);

        assert_eq!(max_affordable_harvest_exchanges(&player, &rule), 1);

        // Decline: no mutation.
        assert_eq!(apply_harvest_bonus_exchange(&mut player, &rule, 0), Ok(0));
        assert_eq!(player.supply.wood, 2);
        assert_eq!(player.supply.food, 1);
        assert_eq!(player.bonus_points, 0);

        // Requesting 2 exchanges violates Fixed(1) cap.
        assert!(apply_harvest_bonus_exchange(&mut player, &rule, 2).is_err());

        // Accept 1 exchange: -1 wood, -1 food, +1 bonus point.
        assert_eq!(apply_harvest_bonus_exchange(&mut player, &rule, 1), Ok(1));
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.bonus_points, 1);

        // Insufficient food now.
        assert_eq!(max_affordable_harvest_exchanges(&player, &rule), 0);
        assert!(apply_harvest_bonus_exchange(&mut player, &rule, 1).is_err());
    }

    #[test]
    fn d099_after_final_harvest_respects_round_4_and_family_cap() {
        let rule = HarvestBonusExchangeRule::d099_earthenware_potter();

        // Played in round 5 -> ineligible even with plenty of clay.
        let mut late_player = Player::new(0, 0);
        late_player.family = 4;
        late_player.supply.gain(Good::Clay, 6);
        record_card_play_round(&mut late_player, "D099", 5);
        assert_eq!(max_affordable_harvest_exchanges(&late_player, &rule), 0);
        assert!(apply_harvest_bonus_exchange(&mut late_player, &rule, 1).is_err());

        // Played in round 4 with family=3 and clay=5 -> capped at 3.
        let mut early_player = Player::new(1, 0);
        early_player.family = 3;
        early_player.supply.gain(Good::Clay, 5);
        record_card_play_round(&mut early_player, "D099", 4);
        assert_eq!(max_affordable_harvest_exchanges(&early_player, &rule), 3);
        assert!(apply_harvest_bonus_exchange(&mut early_player, &rule, 4).is_err());

        assert_eq!(
            apply_harvest_bonus_exchange(&mut early_player, &rule, 3),
            Ok(3)
        );
        assert_eq!(early_player.supply.clay, 2);
        assert_eq!(early_player.bonus_points, 3);
    }

    #[test]
    fn harvest_pause_point_tracks_resolved_cards_and_advances_players() {
        let mut pause = HarvestPausePoint::new(4, HarvestBonusPhase::FieldPhase, 0);
        assert!(!pause.is_resolved("C098"));
        pause.mark_resolved("C098");
        assert!(pause.is_resolved("C098"));

        assert_eq!(pause.advance_player(2), Some(1));
        assert!(!pause.is_resolved("C098"));
        assert_eq!(pause.advance_player(2), None);
    }

    // -----------------------------------------------------------------------
    // 3. Returning-Home Phase Accumulation Returns & Exchange (A100)
    // -----------------------------------------------------------------------

    #[test]
    fn accumulation_space_classification_matches_revised_edition() {
        // Resource & animal accumulation spaces.
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::WesternQuarry,
            Space::EasternQuarry,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
            Space::TravelingPlayers,
            Space::SheepMarket,
            Space::PigMarket,
            Space::CattleMarket,
        ] {
            assert!(
                is_accumulation_space(space),
                "{:?} should be an accumulation space",
                space
            );
        }
        // Non-accumulation spaces.
        for space in [
            Space::MeetingPlace,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Farmland,
            Space::FarmExpansion,
            Space::Lessons,
            Space::MajorImprovement,
            Space::Fencing,
        ] {
            assert!(
                !is_accumulation_space(space),
                "{:?} should NOT be an accumulation space",
                space
            );
        }
    }

    #[test]
    fn a100_returning_home_exchange_threshold_frequency_and_payment() {
        let rule = ReturningHomeExchangeRule::a100_curator();
        let mut player = Player::new(0, 2);

        // Only 2 accumulation spaces + 1 non-accumulation space -> not triggered.
        let mut used = BTreeSet::new();
        used.insert(Space::Forest);
        used.insert(Space::SheepMarket);
        used.insert(Space::MeetingPlace);
        assert_eq!(count_returned_from_accumulation(&used), 2);
        assert!(!can_execute_returning_home_exchange(
            &player, &used, &rule, 0
        ));
        assert!(apply_returning_home_exchange(&mut player, &used, &rule, 0, true).is_err());

        // Add a 3rd accumulation space -> eligible!
        used.insert(Space::ClayPit);
        assert_eq!(count_returned_from_accumulation(&used), 3);
        assert!(can_execute_returning_home_exchange(
            &player, &used, &rule, 0
        ));

        // Decline -> no cost, no points.
        assert_eq!(
            apply_returning_home_exchange(&mut player, &used, &rule, 0, false),
            Ok(0)
        );
        assert_eq!(player.supply.food, 2);
        assert_eq!(player.bonus_points, 0);

        // Accept -> -1 food, +1 bonus point.
        assert_eq!(
            apply_returning_home_exchange(&mut player, &used, &rule, 0, true),
            Ok(1)
        );
        assert_eq!(player.supply.food, 1);
        assert_eq!(player.bonus_points, 1);

        // Once per round: second attempt in the same round is rejected.
        assert!(!can_execute_returning_home_exchange(
            &player, &used, &rule, 1
        ));
        assert!(apply_returning_home_exchange(&mut player, &used, &rule, 1, true).is_err());
    }

    #[test]
    fn count_player_returned_from_accumulation_reads_public_state() {
        let mut game = Game::new(Config::default());
        assert_eq!(count_player_returned_from_accumulation(&game.public, 0), 0);

        let mut p0_spaces = BTreeSet::new();
        p0_spaces.insert(Space::Forest);
        p0_spaces.insert(Space::PigMarket);
        p0_spaces.insert(Space::WesternQuarry);
        p0_spaces.insert(Space::DayLaborer);
        game.public.used_by_player = vec![p0_spaces];

        assert_eq!(count_player_returned_from_accumulation(&game.public, 0), 3);
        assert_eq!(count_player_returned_from_accumulation(&game.public, 1), 0);
    }

    // -----------------------------------------------------------------------
    // 4. Start-of-Scoring Empty-Field Food Placement (C099)
    // -----------------------------------------------------------------------

    #[test]
    fn c099_exact_threshold_scoring_and_validation() {
        let table = PerFieldThresholdTable::c099_garden_designer();
        assert_eq!(table.points_for_amount(0), 0);
        assert_eq!(table.points_for_amount(1), 1);
        assert_eq!(table.points_for_amount(2), 0);
        assert_eq!(table.points_for_amount(3), 0);
        assert_eq!(table.points_for_amount(4), 2);
        assert_eq!(table.points_for_amount(5), 0);
        assert_eq!(table.points_for_amount(6), 0);
        assert_eq!(table.points_for_amount(7), 3);
        assert_eq!(table.points_for_amount(8), 0);

        let mut player = Player::new(0, 12);
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };

        assert_eq!(empty_field_indices(&player), vec![1, 2]);

        // Targeting a sown field (index 3) or room (index 0) is rejected.
        let mut bad_sown = EmptyFieldFoodPlacement::default();
        bad_sown.placements.insert(3, 1);
        assert!(validate_empty_field_food_placement(&player, &bad_sown).is_err());

        let mut bad_room = EmptyFieldFoodPlacement::default();
        bad_room.placements.insert(0, 1);
        assert!(validate_empty_field_food_placement(&player, &bad_room).is_err());

        // Valid placement: 4 food on field 1 (+2 pts), 7 food on field 2 (+3 pts).
        let mut good = EmptyFieldFoodPlacement::default();
        good.placements.insert(1, 4);
        good.placements.insert(2, 7);

        let game = Game::new(Config::default());
        let base_score =
            score_with_cards(crate::score::ScoringInput::new(&player, 0), &game.card_set);
        let preview = preview_score_with_empty_field_food(
            crate::score::ScoringInput::new(&player, 0),
            &game.card_set,
            &good,
            &table,
        )
        .unwrap();
        assert_eq!(preview.total, base_score.total + 5);
        assert_eq!(preview.categories.get("bonus_points"), Some(&5));
        // Original player untouched by preview.
        assert_eq!(player.supply.food, 12);
        assert_eq!(player.bonus_points, 0);

        // Apply mutates supply and bonus_points.
        assert_eq!(
            apply_empty_field_food_placement(&mut player, &good, &table),
            Ok(5)
        );
        assert_eq!(player.supply.food, 1);
        assert_eq!(player.bonus_points, 5);
    }

    #[test]
    fn c099_optimal_food_allocation_maximizes_points_with_min_food() {
        let table = PerFieldThresholdTable::c099_garden_designer();
        let mut player = Player::new(0, 6);
        // 3 empty fields and 6 food:
        // Putting 1 on each of 3 fields = 3 pts (3 food), then upgrading one
        // field from 1 -> 4 (+3 food) = 4 pts total (6 food spent).
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };

        let (plan, pts) = optimal_empty_field_food_placement(&player, &table);
        assert_eq!(pts, 4);
        assert_eq!(plan.total_food(), Ok(6));
        assert_eq!(score_empty_field_food_placement(&plan, &table), 4);

        // With 10 food and 2 empty fields: 4 + 4 = 8 food -> 4 pts, or 7 + 1 = 8 food -> 4 pts
        // (max is 4 pts using 8 food, leaving 2 food unspent rather than wasting it).
        player.farm[3].tile = Tile::Empty;
        player.supply.food = 10;
        let (plan2, pts2) = optimal_empty_field_food_placement(&player, &table);
        assert_eq!(pts2, 4);
        assert_eq!(plan2.total_food(), Ok(8));
    }

    // -----------------------------------------------------------------------
    // 5. Serde Round-Trip & LOG_VERSION=5 state_hash Stability
    // -----------------------------------------------------------------------

    #[test]
    fn serde_round_trip_and_v5_state_hash_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();
        let baseline_player_json = serde_json::to_string(&game.public.players[0]).unwrap();
        assert!(!baseline_player_json.contains("played_card_rounds"));

        record_card_play_round(&mut game.public.players[0], "D099", 3);
        record_card_play_round(&mut game.public.players[0], "C098", 1);

        // LOG_VERSION=5 state_hash must stay identical (excluded from PlayerHashMaterialV5).
        assert_eq!(game.state_hash(), baseline_hash);

        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: Game = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.public.players[0].played_card_rounds,
            game.public.players[0].played_card_rounds
        );
        assert_eq!(decoded.state_hash(), baseline_hash);
    }
}

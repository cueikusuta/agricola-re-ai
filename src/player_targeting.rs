//! Common cross-player targeting, resource tax/transfer, and end-scoring
//! extension infrastructure (`B6`: `V06_END_SCORING` + `V12_PLAYER_TARGET`).
//!
//! Covers the canonical V06 (34 cards, 4 solo blockers: `B035`, `D031`, `D100`,
//! `D132`) and V12 (10 cards: `B042`, `B138`, `C051`, `C162`, `D128`, `D139`,
//! `D159`, `E081`, `E160`, `E167`) vocabularies in
//! `docs/bga-card-effect-vocabulary.md`:
//! - Unified [`PlayerSelector`] (`Owner`, `ActingPlayer`, `OwnerAndActingPlayer`,
//!   `AllOtherPlayers`, `AllPlayers`, `AffectedPlayersTurnOrder`, `AllTiedMost`,
//!   `SoleMost`) and deterministic `turn_order_from` ordering.
//! - Atomic cross-player [`transfer_resource`] and [`SpaceUseTax`] enforcement
//!   (`if_cannot_pay: Illegal` per BGA rules).
//! - End-scoring helpers: [`ceil_div`] (0.5pt rounded up),
//!   [`grain_vegetable_pairs`] / [`storeroom_grain_vegetable_pair_bonus`]
//!   (`D031` 貯蔵部屋), [`per_entity_threshold_sum`], [`max_scoring_categories_count`] (4-pt max
//!   categories for `D100`/`E127`), [`meets_player_count_threshold`] (`B035`),
//!   [`negate_unused_space_penalty`] (`D132`), and
//!   [`override_family_scoring_delta`] (`E159`).
//!
//! Operates directly on existing [`PublicState`], [`Player`], and [`Score`]
//! types with zero serialized schema changes, preserving `LOG_VERSION=5`
//! `state_hash()`.

use crate::model::{Animal, Crop, Good, Player, PublicState, Tile};
use crate::score::Score;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The 8 standard Agricola scoring categories whose maximum score is 4 points.
/// Mirrors `ScoreBonusRule::CategoriesAtMaxFour` (src/cards/mod.rs) for `D100`
/// 君主 / `E127`; `fenced_stables` is the 8th category (capped at 4 points per
/// the D100 spec, `docs/bga-card-effect-vocabulary.md`, `data/bga-card-specs/D100.json`).
pub const MAX_4_POINT_CATEGORIES: [&str; 8] = [
    "fields",
    "pastures",
    "grain",
    "vegetables",
    "sheep",
    "boar",
    "cattle",
    "fenced_stables",
];

/// Metric used by `AllTiedMost` and `SoleMost` cross-player scoring selectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MostMetric {
    Rooms,
    VegetablesOnFields,
    TotalVegetables,
    FencedStables,
    Pastures,
    AnimalCapacity,
    FamilySize,
    TotalLivestock,
}

impl MostMetric {
    /// Evaluate this metric for `player`.
    pub fn eval(self, player: &Player) -> u32 {
        match self {
            Self::Rooms => player.rooms() as u32,
            Self::VegetablesOnFields => player
                .farm
                .iter()
                .map(|c| match c.tile {
                    Tile::Field {
                        crop: Some(Crop::Vegetable),
                        remaining,
                    } => u32::from(remaining),
                    _ => 0,
                })
                .sum(),
            Self::TotalVegetables => player.total_crop(Crop::Vegetable),
            Self::FencedStables => {
                let fenced: BTreeSet<usize> = player
                    .pastures
                    .iter()
                    .flat_map(|p| p.cells.iter().copied())
                    .collect();
                player
                    .farm
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| c.stable && fenced.contains(i))
                    .count() as u32
            }
            Self::Pastures => player.pastures.len() as u32,
            Self::AnimalCapacity => total_animal_capacity(player),
            Self::FamilySize => u32::from(player.family),
            Self::TotalLivestock => {
                player.animal_count(Animal::Sheep)
                    + player.animal_count(Animal::Boar)
                    + player.animal_count(Animal::Cattle)
            }
        }
    }
}

/// Compute a player's total livestock housing capacity across pastures,
/// unfenced stables, and the house pet slot (for `C136` 牧場長).
///
/// The per-pasture and per-stable amounts come from the engine helpers
/// [`Player::pasture_capacity`] and [`Player::unfenced_stable_capacity`] so
/// card bonuses (`pasture_capacity_bonus`, `unfenced_stable_bonus`, stable
/// doubling) can never disagree with the placement rules.
pub fn total_animal_capacity(player: &Player) -> u32 {
    let fenced: BTreeSet<usize> = player
        .pastures
        .iter()
        .flat_map(|p| p.cells.iter().copied())
        .collect();
    let pasture_cap: u32 = player
        .pastures
        .iter()
        .map(|pasture| player.pasture_capacity(pasture))
        .sum();
    let unfenced: Vec<usize> = player
        .farm
        .iter()
        .enumerate()
        .filter(|(i, c)| c.stable && !fenced.contains(i))
        .map(|(i, _)| i)
        .collect();
    // C089 厩の親方 raises exactly one unfenced stable to 3, so the total is
    // the base capacity per unfenced stable plus that single raise.
    let base = player.unfenced_stable_capacity();
    let raise = unfenced
        .iter()
        .map(|&cell| {
            player
                .unfenced_stable_cell_capacity(cell)
                .saturating_sub(base)
        })
        .max()
        .unwrap_or(0);
    let unfenced_stable_cap = base
        .saturating_mul(unfenced.len() as u32)
        .saturating_add(raise);
    // +1 for the house pet slot
    pasture_cap
        .saturating_add(unfenced_stable_cap)
        .saturating_add(1)
}

/// Contextual player references for resolving a [`PlayerSelector`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerTargetContext {
    pub owner: usize,
    pub acting_player: Option<usize>,
    pub affected_players: Vec<usize>,
}

/// Unified player selector for V06 & V12 effects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerSelector {
    Owner,
    ActingPlayer,
    /// Both `owner` and `acting_player`, deduplicated when identical (`D139`, `E160`).
    OwnerAndActingPlayer,
    AllOtherPlayers,
    AllPlayers,
    /// Affected players ordered in turn order starting from `acting_player` (or `owner`).
    AffectedPlayersTurnOrder,
    /// Every player tied for the maximum value of `metric` (at least `min_value`).
    AllTiedMost {
        metric: MostMetric,
        min_value: u32,
    },
    /// The unique player strictly ahead of all others on `metric` (at least `min_value`);
    /// returns empty if tied or below `min_value`.
    SoleMost {
        metric: MostMetric,
        min_value: u32,
    },
}

/// Return player indices `[start, start+1, ..., start-1] (mod player_count)`.
pub fn turn_order_from(player_count: usize, start_player: usize) -> Vec<usize> {
    if player_count == 0 {
        return Vec::new();
    }
    let start = start_player % player_count;
    (0..player_count)
        .map(|offset| (start + offset) % player_count)
        .collect()
}

/// Resolve `selector` into a deterministic list of valid player indices.
pub fn resolve_players(
    public: &PublicState,
    selector: &PlayerSelector,
    ctx: &PlayerTargetContext,
) -> Vec<usize> {
    let n = public.players.len();
    if n == 0 {
        return Vec::new();
    }
    match *selector {
        PlayerSelector::Owner => {
            if ctx.owner < n {
                vec![ctx.owner]
            } else {
                Vec::new()
            }
        }
        PlayerSelector::ActingPlayer => ctx.acting_player.filter(|&p| p < n).into_iter().collect(),
        PlayerSelector::OwnerAndActingPlayer => {
            let mut out = Vec::new();
            if ctx.owner < n {
                out.push(ctx.owner);
            }
            if let Some(actor) = ctx.acting_player.filter(|&p| p < n) {
                if !out.contains(&actor) {
                    out.push(actor);
                }
            }
            out
        }
        PlayerSelector::AllOtherPlayers => (0..n).filter(|&p| p != ctx.owner).collect(),
        PlayerSelector::AllPlayers => (0..n).collect(),
        PlayerSelector::AffectedPlayersTurnOrder => {
            let affected: BTreeSet<usize> = ctx
                .affected_players
                .iter()
                .copied()
                .filter(|&p| p < n)
                .collect();
            let anchor = ctx.acting_player.unwrap_or(ctx.owner);
            turn_order_from(n, anchor)
                .into_iter()
                .filter(|p| affected.contains(p))
                .collect()
        }
        PlayerSelector::AllTiedMost { metric, min_value } => {
            let values: Vec<u32> = public.players.iter().map(|p| metric.eval(p)).collect();
            let max_val = values.iter().copied().max().unwrap_or(0);
            if max_val < min_value {
                return Vec::new();
            }
            values
                .into_iter()
                .enumerate()
                .filter(|&(_, v)| v == max_val)
                .map(|(idx, _)| idx)
                .collect()
        }
        PlayerSelector::SoleMost { metric, min_value } => {
            let winners = resolve_players(
                public,
                &PlayerSelector::AllTiedMost { metric, min_value },
                ctx,
            );
            if winners.len() == 1 {
                winners
            } else {
                Vec::new()
            }
        }
    }
}

/// Policy when `acting_player` cannot afford a [`SpaceUseTax`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaxFailurePolicy {
    /// BGA rule (`B042`, `B138`, `C051`, `E081`): action space is illegal to use.
    Illegal,
    /// Optional or non-blocking tax: skip payment without failing the action.
    Skip,
}

/// Tax imposed on another player using a guarded action space (`tax_space_use`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceUseTax {
    pub owner: usize,
    pub cost: Vec<(Good, u32)>,
    pub if_cannot_pay: TaxFailurePolicy,
}

/// Returns `true` iff `acting_player` is allowed to use the taxed space.
/// The card's `owner` is never taxed by their own card.
pub fn can_pay_space_use_tax(
    public: &PublicState,
    acting_player: usize,
    tax: &SpaceUseTax,
) -> bool {
    if acting_player == tax.owner {
        return true;
    }
    let Some(payer) = public.players.get(acting_player) else {
        return false;
    };
    let mut totals = std::collections::BTreeMap::<Good, u32>::new();
    for &(good, amount) in &tax.cost {
        let entry = totals.entry(good).or_insert(0);
        *entry = entry.saturating_add(amount);
    }
    totals
        .into_iter()
        .all(|(good, needed)| payer.supply.get(good) >= needed)
}

/// Apply `tax` from `acting_player` to `tax.owner` atomically.
/// Returns `Ok(true)` if the tax was paid, `Ok(false)` if waived (self-use or
/// `Skip` when unaffordable), or `Err(...)` if `Illegal` and unaffordable.
pub fn apply_space_use_tax(
    public: &mut PublicState,
    acting_player: usize,
    tax: &SpaceUseTax,
) -> Result<bool, String> {
    if acting_player == tax.owner {
        return Ok(false);
    }
    if acting_player >= public.players.len() || tax.owner >= public.players.len() {
        return Err("invalid player index for space-use tax".into());
    }
    if !can_pay_space_use_tax(public, acting_player, tax) {
        return match tax.if_cannot_pay {
            TaxFailurePolicy::Illegal => {
                Err("acting player cannot pay required space-use tax".into())
            }
            TaxFailurePolicy::Skip => Ok(false),
        };
    }
    for &(good, amount) in &tax.cost {
        if amount > 0 {
            transfer_resource(public, acting_player, tax.owner, good, amount)?;
        }
    }
    Ok(true)
}

/// Atomically transfer `amount` of `good` from `from_player` to `to_player`
/// (`transfer_resource`, e.g. `D128` 建設の獅子, `C162` 森林所有者).
pub fn transfer_resource(
    public: &mut PublicState,
    from_player: usize,
    to_player: usize,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if from_player >= public.players.len() || to_player >= public.players.len() {
        return Err("invalid player index for resource transfer".into());
    }
    if amount == 0 {
        return Ok(());
    }
    if public.players[from_player].supply.get(good) < amount {
        return Err("insufficient supply for resource transfer".into());
    }
    if from_player == to_player {
        return Ok(());
    }
    public.players[from_player].supply.pay(good, amount)?;
    public.players[to_player].supply.gain(good, amount);
    Ok(())
}

/// Ceiling division (`ceil_div`, e.g. `0.5pt` rounded up = `ceil_div(n, 2)` for
/// `D031` 貯蔵部屋 and `E133` チャンピオンブリーダー). Returns `0` if `divisor == 0`.
pub const fn ceil_div(numerator: u32, divisor: u32) -> u32 {
    if divisor == 0 {
        return 0;
    }
    numerator.div_ceil(divisor)
}

/// Count the owner's complete grain+vegetable pairs across stock and fields
/// (`grain_vegetable_pairs` for `D031` 貯蔵部屋). Both totals reuse
/// [`Player::total_crop`] — the same supply + planted-field + card-field crop
/// total the ordinary grain/vegetable scoring categories read in
/// `score::score` — so the pair count can never disagree with standard crop
/// scoring about what counts as a crop (「ストックと畑の上にある全ての農作物を
/// 数える」, BGA wiki ?p=2890).
///
/// `scoring_vegetables` are the vegetables `B133` 村の農婦 grants at the start
/// of scoring (`0` without it). They are derived at read time and never stored
/// in `player.supply`, so the caller passes them in; `score_with_cards` adds
/// the same amount to the ordinary vegetable category.
pub fn grain_vegetable_pairs(player: &Player, scoring_vegetables: u32) -> u32 {
    let vegetables = player
        .total_crop(Crop::Vegetable)
        .saturating_add(scoring_vegetables);
    player.total_crop(Crop::Grain).min(vegetables)
}

/// `D031` 貯蔵部屋 (Storeroom) end-game bonus: 0.5 bonus point (rounded up)
/// per complete grain+vegetable pair, so `pairs * 0.5` is rounded up as one
/// total (`ceil_div(pairs, 2)`; BGA wiki ?p=2890: 4 grain + 4 vegetable -> +2
/// points, and odd pair counts gain from the rounding). No crops -> 0.
/// `scoring_vegetables` is described on [`grain_vegetable_pairs`].
pub fn storeroom_grain_vegetable_pair_bonus(player: &Player, scoring_vegetables: u32) -> i32 {
    ceil_div(grain_vegetable_pairs(player, scoring_vegetables), 2) as i32
}

/// Evaluate a per-entity threshold table across `values` and sum the resulting
/// points, optionally capped at `cap` (`per_entity_threshold_sum`, e.g. `C099`
/// ガーデンデザイナー). D029 instead checks exact counts per species.
///
/// `thresholds` contains `(min_value, points)` pairs; for each entity value,
/// the highest `points` whose `min_value <= value` is awarded (or `0` if none).
pub fn per_entity_threshold_sum(
    values: &[u32],
    thresholds: &[(u32, i32)],
    cap: Option<i32>,
) -> i32 {
    let raw: i32 = values
        .iter()
        .map(|&v| {
            thresholds
                .iter()
                .filter(|&&(min_v, _)| v >= min_v)
                .map(|&(_, pts)| pts)
                .max()
                .unwrap_or(0)
        })
        .sum();
    match cap {
        Some(max_pts) => raw.min(max_pts),
        None => raw,
    }
}

/// Count how many of the 8 standard 4-point-max Agricola scoring categories
/// reached 4 points (`max_scoring_categories_count` for `D100` 君主 / `E127`).
pub fn max_scoring_categories_count(score: &Score) -> usize {
    MAX_4_POINT_CATEGORIES
        .iter()
        .filter(|&&cat| score.categories.get(cat).copied().unwrap_or(0) >= 4)
        .count()
}

/// Look up a player-count-dependent threshold (`B035` 装蹄刀).
pub fn player_count_threshold(
    thresholds_by_player_count: &[(usize, u32)],
    player_count: usize,
) -> Option<u32> {
    thresholds_by_player_count
        .iter()
        .find(|&&(pc, _)| pc == player_count)
        .map(|&(_, threshold)| threshold)
}

/// Returns `true` iff `actual` meets or exceeds the threshold for `player_count`.
pub fn meets_player_count_threshold(
    actual: u32,
    thresholds_by_player_count: &[(usize, u32)],
    player_count: usize,
) -> bool {
    player_count_threshold(thresholds_by_player_count, player_count)
        .is_some_and(|req| actual >= req)
}

/// Compute how many unused farm spaces can have their `-1` penalty negated
/// (`negate_unused_space_penalty` for `D132` 隠れ農夫), returning
/// `(negated_spaces, goods_spent)`. Never exceeds `unused_spaces`.
pub fn negate_unused_space_penalty(
    unused_spaces: usize,
    available_good: u32,
    cost_per_space: u32,
    max_spaces: Option<usize>,
) -> (usize, u32) {
    let limit = max_spaces.map_or(unused_spaces, |m| unused_spaces.min(m));
    if cost_per_space == 0 {
        return (limit, 0);
    }
    let affordable = (available_good / cost_per_space) as usize;
    let negated = limit.min(affordable);
    let spent = (negated as u32).saturating_mul(cost_per_space);
    (negated, spent)
}

/// Commit `D132` 隠れ農夫's scoring-time exemption: the owner pays 1 food per
/// requested unused farm space (「好きな数だけ、農場スペース1につき食料1を
/// 支払ってよい。それらのスペースはマイナス点にならない」) and the paid
/// spaces stop counting in the scoring `unused` category.
///
/// `sites` names the owner's own farm cells to exempt. Every site must be one
/// of the owner's currently unused SCORING spaces — the exact set the -1
/// penalty reads (`Tile::Empty`, no stable, no B038 future-site exemption) —
/// so a used space or another player's space can never be bought off.
/// Duplicates collapse. The commitment is capped by the food actually held,
/// so an over-generous request pays for the affordable prefix (partial
/// payment) instead of failing. The exemption count is recorded ONCE on
/// [`Player::unused_space_food_exemptions`]; scoring then reads the record,
/// which keeps re-aggregated or re-viewed scores from charging again.
/// Returns the number of spaces actually exempted (and food actually paid).
pub fn commit_unused_space_food_exemption(
    player: &mut Player,
    sites: &[usize],
) -> Result<usize, String> {
    if !player.played_cards.iter().any(|id| id == "D132") {
        return Err("unused-space exemption requires the printed card D132".into());
    }
    let requested: BTreeSet<usize> = sites.iter().copied().collect();
    let unused = crate::cards::unused_scoring_space_indices(player);
    for site in &requested {
        if !unused.contains(site) {
            return Err(
                "exemption target must be one of the owner's own unused farm spaces".into(),
            );
        }
    }
    let (negated, spent) = negate_unused_space_penalty(
        unused.len(),
        player.supply.get(Good::Food),
        1,
        Some(requested.len()),
    );
    player.supply.pay(Good::Food, spent)?;
    player.unused_space_food_exemptions = player
        .unused_space_food_exemptions
        .saturating_add(negated as u32);
    Ok(negated)
}

/// Point adjustment relative to Agricola's standard 3 points per family member
/// (`override_family_scoring` for `E159` 老いた守銭奴).
pub const fn override_family_scoring_delta(family_size: u8, new_points_per_person: i32) -> i32 {
    (new_points_per_person - 3) * (family_size as i32)
}

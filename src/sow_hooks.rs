//! Sow hooks (`before_sow` / `after_sow`) and rich sow payload foundation (Issue #757).
//!
//! Unifies pre-sow optional sub-actions (such as D017 Drill Harrow's optional
//! pay-to-plow before sowing) and post-sow rich payload computation / hook
//! dispatch (covering A079 Garden Hoe, C073 Seaweed Fertilizer, E071 Cow Patty,
//! and E079 Field Spade) without duplicating existing field-tile or
//! `PendingDecision` infrastructure.

use crate::cards::{CardEffect, CardSet, PlowFieldTrigger};
use crate::engine::{Action, Detail, Plant};
use crate::model::{neighbors, Crop, Good, Player, Space, Tile, FARM_CELLS};
use crate::pending::{PendingDecision, PendingKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Number of columns on the 3×5 Agricola farmyard grid.
pub const FARM_COLS: usize = 5;

/// Convert a flat farmyard cell index (`0..FARM_CELLS`) into `(row, col)`.
pub fn cell_to_coord(cell: usize) -> (usize, usize) {
    (cell / FARM_COLS, cell % FARM_COLS)
}

/// Convert a `(row, col)` farmyard coordinate into a flat cell index, or `None` if out of bounds.
pub fn coord_to_cell(row: usize, col: usize) -> Option<usize> {
    if col >= FARM_COLS {
        return None;
    }
    let idx = row * FARM_COLS + col;
    (idx < FARM_CELLS).then_some(idx)
}

/// Returns `true` when `cell` is orthogonally adjacent to at least one pasture cell on `player`'s farm.
pub fn is_cell_adjacent_to_pasture(player: &Player, cell: usize) -> bool {
    if cell >= FARM_CELLS {
        return false;
    }
    neighbors(cell).into_iter().any(|adj| {
        matches!(
            player.farm.get(adj).map(|c| c.tile),
            Some(Tile::Pasture { .. })
        ) || player.pastures.iter().any(|p| p.cells.contains(&adj))
    })
}

/// All farm indices where `player` may legally plow a field (empty, no stable,
/// and orthogonally adjacent to an existing field if the player already owns one).
pub fn valid_plow_sites_for_player(player: &Player) -> Vec<usize> {
    let mut valid_sites = Vec::new();
    let has_fields = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, Tile::Field { .. }));
    for i in 0..FARM_CELLS {
        if matches!(player.farm[i].tile, Tile::Empty)
            && !player.farm[i].stable
            && (!has_fields
                || neighbors(i)
                    .iter()
                    .any(|&j| matches!(player.farm[j].tile, Tile::Field { .. })))
        {
            valid_sites.push(i);
        }
    }
    valid_sites
}

/// True when `action` performs an unconditional Sow action (`GrainUtilization`
/// with at least one planting, or `Cultivation` with at least one planting).
pub fn is_unconditional_sow_action(action: &Action) -> bool {
    match (action.space, &action.detail) {
        (Space::GrainUtilization, Detail::Sow { plantings, .. }) => !plantings.is_empty(),
        (Space::GrainUtilization, Detail::SowDetailed { plantings, .. }) => !plantings.is_empty(),
        (
            Space::Cultivation,
            Detail::CultivateWithWood {
                plantings,
                wood_slots,
                ..
            },
        )
        | (
            Space::GrainUtilization,
            Detail::SowWithWood {
                plantings,
                wood_slots,
                ..
            },
        ) => !plantings.is_empty() || !wood_slots.is_empty(),
        (
            Space::Cultivation,
            Detail::Cultivate { plantings, .. } | Detail::CultivateTwo { plantings, .. },
        ) => !plantings.is_empty(),
        _ => false,
    }
}

/// Apply mandatory grain gains printed to occur before an unconditional sow.
///
/// A065 Seed Pellets uses the legacy `AfterSowGain` data shape, but its printed
/// text explicitly grants the grain *before* the sow. Keep this at the sow
/// payment boundary so that grain can be spent by the same action and is not
/// accidentally awarded only after sowing has already resolved.
pub fn apply_before_sow_gains(
    card_set: &crate::cards::CardSet,
    player: &mut crate::model::Player,
    action: &Action,
) -> Result<(), String> {
    if !is_unconditional_sow_action(action) {
        return Ok(());
    }

    let gains: Vec<(Good, u32)> = player
        .played_cards
        .iter()
        .filter_map(|card_id| card_set.definition(card_id))
        .flat_map(|card| card.effects.iter())
        .filter_map(|effect| match effect {
            CardEffect::AfterSowGain { good, amount } => Some((*good, *amount)),
            _ => None,
        })
        .collect();

    for (good, amount) in gains {
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or_else(|| "before_sow resource overflow".to_string())?;
        player.supply.set(good, next);
    }
    Ok(())
}

/// Per-field metadata captured for each field sown during a Sow action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SownFieldRecord {
    /// Flat farmyard cell index (`0..FARM_CELLS`).
    pub cell: usize,
    /// Zero-indexed `(row, col)` coordinate on the 3×5 farmyard grid.
    pub coord: (usize, usize),
    /// Crop planted into this field.
    pub crop: Crop,
    /// Whether this field is orthogonally adjacent to a pasture (E071 Cow Patty).
    pub adjacent_to_pasture: bool,
    /// Whether this field is a card-provided field (e.g., `Player::vegetable_only_fields`).
    pub is_card_field: bool,
    /// Whether this field was plowed during the same action (e.g., Cultivation or `before_sow` plow).
    pub newly_plowed: bool,
    /// Whether an extra crop was planted on this field (`Plant::extra`).
    pub extra_crop: bool,
}

/// Rich payload describing a resolved Sow action for `after_sow` hooks and observers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SowPayload {
    /// Action space on which the sow occurred (e.g., `GrainUtilization` or `Cultivation`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_space: Option<Space>,
    /// True when the action is an unconditional Sow (BGA predicate `sow_unconditional`).
    pub is_unconditional: bool,
    /// Total number of fields sown in this action.
    pub sown_field_count: usize,
    /// Number of fields planted with grain.
    pub sown_grain_fields: usize,
    /// Number of fields planted with vegetables.
    pub sown_vegetable_fields: usize,
    /// Number of distinct crop types sown (0, 1, or 2).
    pub distinct_crop_types: usize,
    /// True when at least one vegetable was planted (A079 Garden Hoe).
    pub planted_vegetable: bool,
    /// True when at least one sown field is orthogonally adjacent to a pasture (E071 Cow Patty).
    pub sown_adjacent_to_pasture: bool,
    /// Count of sown fields orthogonally adjacent to a pasture (E071 Cow Patty).
    pub pasture_adjacent_sown_count: usize,
    /// Coordinates `(row, col)` of every sown field, in planting order.
    pub sown_coords: Vec<(usize, usize)>,
    /// True when at least one sown field is a card-provided field (e.g., B068 Beanfield).
    pub any_card_field_sown: bool,
    /// True when at least one sown field was newly plowed in the same action.
    pub any_newly_plowed_sown: bool,
    /// Detailed per-field records for per-field hooks (e.g., E071 placing +1 of planted type).
    pub sown_fields: Vec<SownFieldRecord>,
}

impl SowPayload {
    /// Build a rich [`SowPayload`] from the player's farm state and resolved plantings.
    pub fn from_plantings(
        player: &Player,
        action_space: Option<Space>,
        is_unconditional: bool,
        plantings: &[Plant],
        newly_plowed_cells: &[usize],
    ) -> Self {
        let newly_plowed_set: BTreeSet<usize> = newly_plowed_cells.iter().copied().collect();
        let mut sown_grain_fields = 0usize;
        let mut sown_vegetable_fields = 0usize;
        let mut pasture_adjacent_sown_count = 0usize;
        let mut any_card_field_sown = false;
        let mut any_newly_plowed_sown = false;
        let mut sown_coords = Vec::with_capacity(plantings.len());
        let mut sown_fields = Vec::with_capacity(plantings.len());

        for plant in plantings {
            match plant.crop {
                Crop::Grain => sown_grain_fields += 1,
                Crop::Vegetable => sown_vegetable_fields += 1,
            }
            let coord = cell_to_coord(plant.cell);
            let adjacent_to_pasture = is_cell_adjacent_to_pasture(player, plant.cell);
            if adjacent_to_pasture {
                pasture_adjacent_sown_count += 1;
            }
            let is_card_field = player.vegetable_only_fields.contains(&plant.cell);
            if is_card_field {
                any_card_field_sown = true;
            }
            let newly_plowed = newly_plowed_set.contains(&plant.cell);
            if newly_plowed {
                any_newly_plowed_sown = true;
            }
            sown_coords.push(coord);
            sown_fields.push(SownFieldRecord {
                cell: plant.cell,
                coord,
                crop: plant.crop,
                adjacent_to_pasture,
                is_card_field,
                newly_plowed,
                extra_crop: plant.extra,
            });
        }

        let distinct_crop_types =
            usize::from(sown_grain_fields > 0) + usize::from(sown_vegetable_fields > 0);

        Self {
            action_space,
            is_unconditional,
            sown_field_count: plantings.len(),
            sown_grain_fields,
            sown_vegetable_fields,
            distinct_crop_types,
            planted_vegetable: sown_vegetable_fields > 0,
            sown_adjacent_to_pasture: pasture_adjacent_sown_count > 0,
            pasture_adjacent_sown_count,
            sown_coords,
            any_card_field_sown,
            any_newly_plowed_sown,
            sown_fields,
        }
    }

    /// Build a [`SowPayload`] directly from an [`Action`], returning `None` if the action
    /// does not sow at least one field.
    pub fn from_action(
        player: &Player,
        action: &Action,
        extra_newly_plowed: &[usize],
    ) -> Option<Self> {
        let is_unconditional = is_unconditional_sow_action(action);
        match (action.space, &action.detail) {
            (
                Space::Cultivation,
                Detail::CultivateWithWood {
                    plantings,
                    wood_slots,
                    ..
                },
            )
            | (
                Space::GrainUtilization,
                Detail::SowWithWood {
                    plantings,
                    wood_slots,
                    ..
                },
            ) => {
                if !is_unconditional {
                    return None;
                }
                let mut newly_plowed = extra_newly_plowed.to_vec();
                if let Detail::CultivateWithWood { plow, .. } = &action.detail {
                    for cell in plow {
                        if !newly_plowed.contains(cell) {
                            newly_plowed.push(*cell);
                        }
                    }
                }
                let mut payload = Self::from_plantings(
                    player,
                    Some(action.space),
                    true,
                    plantings,
                    &newly_plowed,
                );
                payload.sown_field_count += wood_slots.len();
                payload.any_card_field_sown |= !wood_slots.is_empty();
                Some(payload)
            }
            (Space::GrainUtilization, Detail::Sow { plantings, .. })
            | (Space::GrainUtilization, Detail::SowDetailed { plantings, .. }) => {
                if plantings.is_empty() {
                    return None;
                }
                Some(Self::from_plantings(
                    player,
                    Some(action.space),
                    is_unconditional,
                    plantings,
                    extra_newly_plowed,
                ))
            }
            (Space::Cultivation, Detail::CultivateTwo { cells, plantings }) => {
                if plantings.is_empty() {
                    return None;
                }
                let mut newly_plowed = extra_newly_plowed.to_vec();
                for cell in cells {
                    if !newly_plowed.contains(cell) {
                        newly_plowed.push(*cell);
                    }
                }
                Some(Self::from_plantings(
                    player,
                    Some(action.space),
                    is_unconditional,
                    plantings,
                    &newly_plowed,
                ))
            }
            (Space::Cultivation, Detail::Cultivate { plow, plantings }) => {
                if plantings.is_empty() {
                    return None;
                }
                let mut newly_plowed = extra_newly_plowed.to_vec();
                if let Some(cell) = plow {
                    if !newly_plowed.contains(cell) {
                        newly_plowed.push(*cell);
                    }
                }
                Some(Self::from_plantings(
                    player,
                    Some(action.space),
                    is_unconditional,
                    plantings,
                    &newly_plowed,
                ))
            }
            _ => None,
        }
    }

    /// Predicate helper: at least `min_fields` fields were sown (E079 Field Spade).
    pub fn matches_sown_at_least(&self, min_fields: usize) -> bool {
        self.sown_field_count >= min_fields
    }

    /// Predicate helper: unconditional sow that planted at least `min_vegetables` vegetables (A079 Garden Hoe).
    pub fn matches_unconditional_vegetables(&self, min_vegetables: usize) -> bool {
        self.is_unconditional && self.sown_vegetable_fields >= min_vegetables
    }

    /// Iterator over every sown field orthogonally adjacent to a pasture (E071 Cow Patty).
    pub fn pasture_adjacent_fields(&self) -> impl Iterator<Item = &SownFieldRecord> {
        self.sown_fields.iter().filter(|f| f.adjacent_to_pasture)
    }
}

/// Full context passed to `after_sow` hooks when a Sow action resolves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterSowContext {
    pub player: usize,
    pub round: u8,
    pub payload: SowPayload,
}

impl AfterSowContext {
    pub fn new(player: usize, round: u8, payload: SowPayload) -> Self {
        Self {
            player,
            round,
            payload,
        }
    }

    /// True when the current round is at least `min_round` (e.g., C073 round 11+ vegetable option).
    pub fn is_round_at_least(&self, min_round: u8) -> bool {
        self.round >= min_round
    }

    /// True when the current round lies within `[min_round, max_round]` inclusive.
    pub fn is_round_in(&self, min_round: u8, max_round: u8) -> bool {
        self.round >= min_round && self.round <= max_round
    }
}

/// Optional sub-action that a `before_sow` hook may insert right before sowing resolves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeforeSowSubAction {
    /// Plow `amount` fields before sowing, optionally paying `(good, cost_amount)` (e.g., D017 Drill Harrow).
    PlowField {
        amount: u32,
        cost: Option<(Good, u32)>,
        once_per_game: bool,
    },
    /// Pay an optional resource cost to gain a resource right before sowing.
    PayForGain {
        cost: Option<(Good, u32)>,
        gain: (Good, u32),
    },
}

/// Declarative `before_sow` hook descriptor evaluated before sowing resolves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeforeSowHook {
    pub card_id: String,
    /// When `true`, fires only on unconditional Sow actions (BGA `sow_unconditional`).
    pub require_unconditional: bool,
    /// When `true`, the owner may decline the inserted sub-action.
    pub optional: bool,
    /// Sub-action inserted right before sowing resolves.
    pub sub_action: BeforeSowSubAction,
}

/// Result of evaluating a single [`BeforeSowHook`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BeforeSowOutcome {
    /// Hook conditions were not satisfied (wrong action, unaffordable cost, no valid sites, or already used).
    NotApplicable,
    /// Non-interactive sub-action resolved immediately without suspending.
    Resolved,
    /// Interactive sub-action requires suspending via [`PendingDecision`] before sowing resolves.
    Suspended(PendingDecision),
}

/// Collect all [`BeforeSowHook`]s from `player.played_cards` in deterministic play order.
pub fn collect_before_sow_hooks(card_set: &CardSet, player: &Player) -> Vec<BeforeSowHook> {
    let mut hooks = Vec::new();
    for card_id in &player.played_cards {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::PlowField {
                trigger: PlowFieldTrigger::BeforeUnconditionalSow,
                amount,
                optional,
                once_per_game,
                cost,
            } = effect
            {
                hooks.push(BeforeSowHook {
                    card_id: card_id.clone(),
                    require_unconditional: true,
                    optional: *optional,
                    sub_action: BeforeSowSubAction::PlowField {
                        amount: *amount,
                        cost: *cost,
                        once_per_game: *once_per_game,
                    },
                });
            }
        }
    }
    hooks
}

/// Evaluate a [`BeforeSowHook`] against the acting player and impending sow `action`.
///
/// For `BeforeSowSubAction::PlowField`, this excludes sites that would make the
/// submitted Cultivation plow or sow fail and returns
/// [`BeforeSowOutcome::Suspended`] with a `PendingKind::PlowFields` decision ready for
/// the engine's `Continuation::BeforeWork` suspend/resume pipeline.
pub fn evaluate_before_sow_hook(
    hook: &BeforeSowHook,
    actor: usize,
    action: &Action,
    player: &mut Player,
    card_uses_game: &BTreeMap<String, u32>,
) -> Result<BeforeSowOutcome, String> {
    if hook.require_unconditional && !is_unconditional_sow_action(action) {
        return Ok(BeforeSowOutcome::NotApplicable);
    }

    match &hook.sub_action {
        BeforeSowSubAction::PlowField {
            amount,
            cost,
            once_per_game,
        } => {
            if *amount == 0 {
                return Ok(BeforeSowOutcome::NotApplicable);
            }
            if *once_per_game && card_uses_game.get(&hook.card_id).copied().unwrap_or(0) >= 1 {
                return Ok(BeforeSowOutcome::NotApplicable);
            }
            if let Some((good, cost_amt)) = cost {
                if player.supply.get(*good) < *cost_amt {
                    return Ok(BeforeSowOutcome::NotApplicable);
                }
            }
            let mut valid_sites = valid_plow_sites_for_player(player);
            if valid_sites.len() < *amount as usize {
                return Ok(BeforeSowOutcome::NotApplicable);
            }
            let cultivation = match &action.detail {
                Detail::Cultivate { plow, plantings } => {
                    Some((plow.as_slice(), plantings.as_slice()))
                }
                Detail::CultivateTwo { cells, plantings } => {
                    Some((cells.as_slice(), plantings.as_slice()))
                }
                Detail::CultivateWithWood {
                    plow, plantings, ..
                } => Some((plow.as_slice(), plantings.as_slice())),
                _ => None,
            };
            if let Some((cells, plantings)) = cultivation {
                // A before-sow extra field cannot occupy a selected cell or
                // make the planned plowing illegal. On an empty farm, an
                // unrelated first field could otherwise block the planned cells.
                valid_sites.retain(|site| {
                    if cells.contains(site) {
                        return false;
                    }
                    let mut next = player.clone();
                    // The offered placement must permit the submitted sow as
                    // well. It may create the field the owner intends to sow.
                    cost.is_none_or(|(good, amount)| next.supply.pay(good, amount).is_ok())
                        && crate::engine::plow_at(&mut next, *site, true).is_ok()
                        && cells
                            .iter()
                            .all(|&cell| crate::engine::plow_at(&mut next, cell, true).is_ok())
                        && crate::engine::sow(&mut next, plantings).is_ok()
                });
                if valid_sites.len() < *amount as usize {
                    return Ok(BeforeSowOutcome::NotApplicable);
                }
            }
            let decision = PendingDecision::new(
                0,
                actor,
                PendingKind::PlowFields {
                    source_card: hook.card_id.clone(),
                    valid_sites,
                    amount: *amount,
                    trigger_space: action.space,
                    once_per_game: *once_per_game,
                    cost: *cost,
                },
                String::new(),
                serde_json::json!({
                    "card": hook.card_id,
                    "stage": "actor",
                    "space": action.space,
                    "amount": amount,
                }),
            );
            Ok(BeforeSowOutcome::Suspended(decision))
        }
        BeforeSowSubAction::PayForGain { cost, gain } => {
            if let Some((good, cost_amt)) = cost {
                if player.supply.get(*good) < *cost_amt {
                    return Ok(BeforeSowOutcome::NotApplicable);
                }
                player.supply.pay(*good, *cost_amt)?;
            }
            let (gain_good, gain_amt) = *gain;
            let next = player
                .supply
                .get(gain_good)
                .checked_add(gain_amt)
                .ok_or_else(|| "before_sow resource overflow".to_string())?;
            player.supply.set(gain_good, next);
            Ok(BeforeSowOutcome::Resolved)
        }
    }
}

/// Condition evaluated against [`AfterSowContext`] for an [`AfterSowHook`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterSowCondition {
    /// At least `min_fields` fields were sown (e.g., E079 Field Spade: `min_fields = 1`).
    SownAtLeastFields { min_fields: usize },
    /// Unconditional sow that planted vegetables in at least `min_vegetables` fields (e.g., A079 Garden Hoe).
    UnconditionalWithVegetables { min_vegetables: usize },
    /// Unconditional sow during rounds `[min_round, max_round]` inclusive (e.g., C073 Seaweed Fertilizer).
    UnconditionalInRoundRange { min_round: u8, max_round: u8 },
    /// At least one sown field is orthogonally adjacent to a pasture (e.g., E071 Cow Patty).
    AdjacentToPasture,
}

/// Effect applied by an [`AfterSowHook`] when its condition holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterSowEffect {
    /// Gain fixed resources from the general supply.
    GainResources(Vec<(Good, u32)>),
    /// Gain `primary`, or from `alt_from_round` onward optionally take `alternate` instead (C073).
    GainWithRoundAlternative {
        primary: (Good, u32),
        alt_from_round: u8,
        alternate: (Good, u32),
    },
    /// Place `extra_per_field` additional crop of the planted type on each pasture-adjacent sown field (E071).
    ExtraCropOnPastureAdjacentFields { extra_per_field: u8 },
}

/// Declarative `after_sow` hook descriptor evaluated deterministically after sowing resolves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterSowHook {
    pub card_id: String,
    pub condition: AfterSowCondition,
    pub effect: AfterSowEffect,
    pub optional: bool,
}

/// Summary of deterministic [`dispatch_after_sow_hooks`] execution.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterSowDispatchResult {
    /// Card IDs whose hooks fired, in deterministic resolution order.
    pub fired_cards: Vec<String>,
    /// Total supply resources granted across all fired hooks.
    pub resources_gained: BTreeMap<Good, u32>,
    /// Extra crops placed onto sown fields: `(cell, crop, added_amount)`.
    pub extra_crops_placed: Vec<(usize, Crop, u8)>,
    /// Optional hooks that were eligible but declined (`accept_optional == false`).
    pub declined_optional_cards: Vec<String>,
}

/// Evaluate whether `condition` holds for `ctx`.
pub fn evaluate_after_sow_condition(condition: &AfterSowCondition, ctx: &AfterSowContext) -> bool {
    match condition {
        AfterSowCondition::SownAtLeastFields { min_fields } => {
            ctx.payload.matches_sown_at_least(*min_fields)
        }
        AfterSowCondition::UnconditionalWithVegetables { min_vegetables } => ctx
            .payload
            .matches_unconditional_vegetables(*min_vegetables),
        AfterSowCondition::UnconditionalInRoundRange {
            min_round,
            max_round,
        } => ctx.payload.is_unconditional && ctx.is_round_in(*min_round, *max_round),
        AfterSowCondition::AdjacentToPasture => ctx.payload.sown_adjacent_to_pasture,
    }
}

/// Deterministically evaluate and apply a slice of [`AfterSowHook`]s in order.
///
/// For optional hooks (and `GainWithRoundAlternative` when `round >= alt_from_round`),
/// `accept_optional` controls whether the optional action/alternative is taken.
pub fn dispatch_after_sow_hooks(
    hooks: &[AfterSowHook],
    ctx: &AfterSowContext,
    player: &mut Player,
    accept_optional: bool,
) -> Result<AfterSowDispatchResult, String> {
    let mut result = AfterSowDispatchResult::default();
    for hook in hooks {
        if !evaluate_after_sow_condition(&hook.condition, ctx) {
            continue;
        }
        if hook.optional && !accept_optional {
            result.declined_optional_cards.push(hook.card_id.clone());
            continue;
        }
        match &hook.effect {
            AfterSowEffect::GainResources(grants) => {
                for &(good, amount) in grants {
                    let next = player
                        .supply
                        .get(good)
                        .checked_add(amount)
                        .ok_or_else(|| "after_sow resource overflow".to_string())?;
                    player.supply.set(good, next);
                    *result.resources_gained.entry(good).or_insert(0) += amount;
                }
                result.fired_cards.push(hook.card_id.clone());
            }
            AfterSowEffect::GainWithRoundAlternative {
                primary,
                alt_from_round,
                alternate,
            } => {
                let (good, amount) = if ctx.is_round_at_least(*alt_from_round) && accept_optional {
                    *alternate
                } else {
                    *primary
                };
                let next = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or_else(|| "after_sow resource overflow".to_string())?;
                player.supply.set(good, next);
                *result.resources_gained.entry(good).or_insert(0) += amount;
                result.fired_cards.push(hook.card_id.clone());
            }
            AfterSowEffect::ExtraCropOnPastureAdjacentFields { extra_per_field } => {
                let mut placed_any = false;
                for field in ctx.payload.pasture_adjacent_fields() {
                    if let Some(cell) = player.farm.get_mut(field.cell) {
                        if let Tile::Field {
                            crop: Some(planted_crop),
                            remaining,
                        } = &mut cell.tile
                        {
                            *remaining = remaining
                                .checked_add(*extra_per_field)
                                .ok_or_else(|| "after_sow field crop overflow".to_string())?;
                            result.extra_crops_placed.push((
                                field.cell,
                                *planted_crop,
                                *extra_per_field,
                            ));
                            placed_any = true;
                        }
                    }
                }
                if placed_any {
                    result.fired_cards.push(hook.card_id.clone());
                }
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::model::{Config, Game, Pasture};
    use crate::pending::{PendingResolution, Transition};

    fn make_field(player: &mut Player, cell: usize) {
        player.farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }

    fn make_pasture(player: &mut Player, id: u8, cells: Vec<usize>) {
        for &c in &cells {
            player.farm[c].tile = Tile::Pasture { id };
        }
        player.pastures.push(Pasture {
            id,
            cells,
            animal: None,
            quantity: 0,
        });
    }

    #[test]
    fn payload_computation_grain_vs_vegetable_and_multiple_fields() {
        let mut player = Player::new(0, 0);
        make_field(&mut player, 2); // (0, 2)
        make_field(&mut player, 3); // (0, 3)
        make_field(&mut player, 7); // (1, 2)
        player.vegetable_only_fields.insert(7);

        let plantings = vec![
            Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            },
            Plant {
                cell: 3,
                crop: Crop::Grain,
                extra: true,
            },
            Plant {
                cell: 7,
                crop: Crop::Vegetable,
                extra: false,
            },
        ];

        let payload = SowPayload::from_plantings(
            &player,
            Some(Space::GrainUtilization),
            true,
            &plantings,
            &[3],
        );

        assert_eq!(payload.action_space, Some(Space::GrainUtilization));
        assert!(payload.is_unconditional);
        assert_eq!(payload.sown_field_count, 3);
        assert_eq!(payload.sown_grain_fields, 2);
        assert_eq!(payload.sown_vegetable_fields, 1);
        assert_eq!(payload.distinct_crop_types, 2);
        assert!(payload.planted_vegetable);
        assert!(!payload.sown_adjacent_to_pasture);
        assert_eq!(payload.pasture_adjacent_sown_count, 0);
        assert_eq!(payload.sown_coords, vec![(0, 2), (0, 3), (1, 2)]);
        assert!(payload.any_card_field_sown);
        assert!(payload.any_newly_plowed_sown);
        assert!(payload.sown_fields[1].newly_plowed);
        assert!(payload.sown_fields[1].extra_crop);
        assert!(payload.sown_fields[2].is_card_field);
        assert!(payload.matches_sown_at_least(1));
        assert!(payload.matches_unconditional_vegetables(1));
    }

    #[test]
    fn payload_computation_pasture_adjacency_orthogonal_only() {
        let mut player = Player::new(0, 0);
        // Pasture at cell 6 = (1, 1)
        make_pasture(&mut player, 1, vec![6]);
        // Cell 1 = (0, 1) is orthogonally adjacent (up)
        // Cell 7 = (1, 2) is orthogonally adjacent (right)
        // Cell 2 = (0, 2) is DIAGONAL to (1, 1) -> NOT orthogonally adjacent
        // Cell 14 = (2, 4) is far away -> NOT adjacent
        for &c in &[1, 2, 7, 14] {
            make_field(&mut player, c);
        }

        let plantings = vec![
            Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            },
            Plant {
                cell: 2,
                crop: Crop::Vegetable,
                extra: false,
            },
            Plant {
                cell: 7,
                crop: Crop::Vegetable,
                extra: false,
            },
            Plant {
                cell: 14,
                crop: Crop::Grain,
                extra: false,
            },
        ];

        let payload =
            SowPayload::from_plantings(&player, Some(Space::Cultivation), true, &plantings, &[]);

        assert!(payload.sown_adjacent_to_pasture);
        assert_eq!(payload.pasture_adjacent_sown_count, 2);
        let adj_cells: Vec<usize> = payload.pasture_adjacent_fields().map(|f| f.cell).collect();
        assert_eq!(adj_cells, vec![1, 7]);
        assert!(!payload.sown_fields[1].adjacent_to_pasture); // diagonal (0, 2)
        assert!(!payload.sown_fields[3].adjacent_to_pasture); // far (2, 4)
    }

    #[test]
    fn unconditional_sow_action_classification() {
        let grain_sow = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        };
        assert!(is_unconditional_sow_action(&grain_sow));

        let bake_only = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        };
        assert!(!is_unconditional_sow_action(&bake_only));

        let sow_detailed = Action {
            space: Space::GrainUtilization,
            detail: Detail::SowDetailed {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Vegetable,
                    extra: false,
                }],
                baking: vec![],
            },
        };
        assert!(is_unconditional_sow_action(&sow_detailed));

        let cultivate_plow_only = Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(2),
                plantings: vec![],
            },
        };
        assert!(!is_unconditional_sow_action(&cultivate_plow_only));

        let cultivate_sow = Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(2),
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
            },
        };
        assert!(is_unconditional_sow_action(&cultivate_sow));
    }

    #[test]
    fn before_sow_plow_sub_action_suspends_and_checks_cost() {
        let mut player = Player::new(0, 0);
        make_field(&mut player, 2);
        player.supply.set(Good::Food, 2); // Not enough for 3-food cost

        let hook = BeforeSowHook {
            card_id: "D017".to_string(),
            require_unconditional: true,
            optional: true,
            sub_action: BeforeSowSubAction::PlowField {
                amount: 1,
                cost: Some((Good::Food, 3)),
                once_per_game: false,
            },
        };

        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        };

        let uses_game = BTreeMap::new();
        let outcome = evaluate_before_sow_hook(&hook, 0, &action, &mut player, &uses_game).unwrap();
        assert_eq!(outcome, BeforeSowOutcome::NotApplicable);

        // With 3 food, the hook suspends with PendingKind::PlowFields
        player.supply.set(Good::Food, 3);
        let outcome = evaluate_before_sow_hook(&hook, 0, &action, &mut player, &uses_game).unwrap();
        match outcome {
            BeforeSowOutcome::Suspended(decision) => {
                assert_eq!(decision.player, 0);
                match decision.kind {
                    PendingKind::PlowFields {
                        source_card,
                        valid_sites,
                        amount,
                        trigger_space,
                        once_per_game,
                        cost,
                    } => {
                        assert_eq!(source_card, "D017");
                        assert_eq!(amount, 1);
                        assert_eq!(trigger_space, Space::GrainUtilization);
                        assert!(!once_per_game);
                        assert_eq!(cost, Some((Good::Food, 3)));
                        assert!(!valid_sites.is_empty());
                        assert!(valid_sites.contains(&1) || valid_sites.contains(&3));
                    }
                    other => panic!("expected PlowFields, got {other:?}"),
                }
            }
            other => panic!("expected Suspended, got {other:?}"),
        }
    }

    #[test]
    fn drill_harrow_still_offers_plowing_when_sowing_and_baking_together() {
        let mut player = Player::new(0, 0);
        make_field(&mut player, 2);
        player.supply.food = 3;
        let hook = BeforeSowHook {
            card_id: "D017".into(),
            require_unconditional: true,
            optional: true,
            sub_action: BeforeSowSubAction::PlowField {
                amount: 1,
                cost: Some((Good::Food, 3)),
                once_per_game: false,
            },
        };
        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 1,
            },
        };

        let result = evaluate_before_sow_hook(&hook, 0, &action, &mut player, &BTreeMap::new())
            .expect("D017 should inspect the planting independently of baking");
        assert!(matches!(
            result,
            BeforeSowOutcome::Suspended(decision)
                if matches!(&decision.kind, PendingKind::PlowFields { source_card, .. }
                    if source_card == "D017")
        ));
    }

    #[test]
    fn drill_harrow_never_offers_the_planned_cultivation_cell() {
        let mut player = Player::new(0, 0);
        for site in 0..player.farm.len() {
            player.farm[site].stable = false;
            make_field(&mut player, site);
        }
        player.farm[4].tile = Tile::Empty;
        player.supply.grain = 1;
        let hook = BeforeSowHook {
            card_id: "D017".into(),
            require_unconditional: true,
            optional: true,
            sub_action: BeforeSowSubAction::PlowField {
                amount: 1,
                cost: None,
                once_per_game: false,
            },
        };
        let action = Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(4),
                plantings: vec![Plant {
                    cell: 4,
                    crop: Crop::Grain,
                    extra: false,
                }],
            },
        };
        let uses = BTreeMap::new();
        assert_eq!(
            evaluate_before_sow_hook(&hook, 0, &action, &mut player, &uses).unwrap(),
            BeforeSowOutcome::NotApplicable
        );
        player.farm[8].tile = Tile::Empty;
        let BeforeSowOutcome::Suspended(decision) =
            evaluate_before_sow_hook(&hook, 0, &action, &mut player, &uses).unwrap()
        else {
            panic!("the distinct site should be offered")
        };
        let PendingKind::PlowFields { valid_sites, .. } = decision.kind else {
            panic!("expected plow selection")
        };
        assert_eq!(valid_sites, vec![8]);
    }

    #[test]
    fn wood_cultivation_keeps_the_planned_cell_for_drill_harrow() {
        let mut player = Player::new(0, 0);
        for site in 0..player.farm.len() {
            player.farm[site].stable = false;
            make_field(&mut player, site);
        }
        player.farm[4].tile = Tile::Empty;
        player.supply.grain = 1;
        player.supply.wood = 1;
        player.supply.food = 3;
        crate::card_field::register_card_field(
            &mut player,
            crate::card_field::CardFieldSpec::wood_like_grain("D075", 1, 2),
        )
        .unwrap();
        let hook = BeforeSowHook {
            card_id: "D017".into(),
            require_unconditional: true,
            optional: true,
            sub_action: BeforeSowSubAction::PlowField {
                amount: 1,
                cost: Some((Good::Food, 3)),
                once_per_game: false,
            },
        };
        let action = Action {
            space: Space::Cultivation,
            detail: Detail::CultivateWithWood {
                plow: vec![4],
                plantings: vec![Plant {
                    cell: 4,
                    crop: Crop::Grain,
                    extra: false,
                }],
                wood_slots: vec![0],
            },
        };
        let uses = BTreeMap::new();
        assert_eq!(
            evaluate_before_sow_hook(&hook, 0, &action, &mut player, &uses).unwrap(),
            BeforeSowOutcome::NotApplicable
        );
        player.farm[8].tile = Tile::Empty;
        let BeforeSowOutcome::Suspended(decision) =
            evaluate_before_sow_hook(&hook, 0, &action, &mut player, &uses).unwrap()
        else {
            panic!("D017 should offer only the other site");
        };
        let PendingKind::PlowFields { valid_sites, .. } = decision.kind else {
            panic!("expected plow selection");
        };
        assert_eq!(valid_sites, vec![8]);
        let payload = SowPayload::from_action(&player, &action, &[]).unwrap();
        assert_eq!(payload.sown_field_count, 2);
        assert!(payload.any_card_field_sown);
        assert!(payload.any_newly_plowed_sown);
    }

    #[test]
    fn before_sow_engine_integration_plow_then_sow_populates_payload() {
        let card_set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "D017".to_string(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![CardEffect::PlowField {
                    trigger: PlowFieldTrigger::BeforeUnconditionalSow,
                    amount: 1,
                    optional: true,
                    once_per_game: false,
                    cost: Some((Good::Food, 3)),
                }],
                post_play: PostPlayDestination::PlayedArea,
            }],
        };

        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(card_set);
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::GrainUtilization)
        {
            game.public
                .revealed
                .push(crate::model::RoundCard::GrainUtilization);
        }
        let p = &mut game.public.players[0];
        p.played_cards.push("D017".to_string());
        p.supply.set(Good::Food, 5);
        p.supply.set(Good::Grain, 2);
        p.supply.set(Good::Vegetable, 1);
        make_field(p, 2); // (0, 2)

        // Attempt to sow cell 2 via GrainUtilization; D017 should suspend before_sow.
        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Vegetable,
                    extra: false,
                }],
                bake: 0,
            },
        };
        let transition = game
            .apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .unwrap();
        let pending = match transition {
            Transition::Paused(d) => d,
            Transition::Completed => panic!("expected before_sow pause for D017"),
        };
        let site = match &pending.kind {
            PendingKind::PlowFields {
                source_card,
                valid_sites,
                ..
            } => {
                assert_eq!(source_card, "D017");
                valid_sites[0]
            }
            other => panic!("expected PlowFields, got {other:?}"),
        };

        // Accept plow of `valid_sites[0]` (pays 3 food), then resume sowing cell 2.
        let resumed = game
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: vec![0],
            })
            .unwrap();
        assert!(matches!(resumed, Transition::Completed));

        let p_after = &game.public.players[0];
        assert_eq!(p_after.supply.get(Good::Food), 2);
        assert!(matches!(
            p_after.farm[site].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
        let payload = p_after
            .last_sow_payload
            .as_ref()
            .expect("last_sow_payload must be recorded after sow");
        assert_eq!(payload.sown_field_count, 1);
        assert_eq!(payload.sown_vegetable_fields, 1);
        assert!(payload.planted_vegetable);
        assert_eq!(payload.sown_coords, vec![(0, 2)]);
    }

    #[test]
    fn after_sow_hooks_cover_a079_c073_e071_e079() {
        let mut player = Player::new(0, 0);
        make_pasture(&mut player, 1, vec![6]); // (1, 1)
        make_field(&mut player, 1); // (0, 1) - adjacent to pasture
        make_field(&mut player, 4); // (0, 4) - not adjacent
        player.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        player.farm[4].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };

        let plantings = vec![
            Plant {
                cell: 1,
                crop: Crop::Vegetable,
                extra: false,
            },
            Plant {
                cell: 4,
                crop: Crop::Grain,
                extra: false,
            },
        ];
        let payload = SowPayload::from_plantings(
            &player,
            Some(Space::GrainUtilization),
            true,
            &plantings,
            &[],
        );

        let hooks = vec![
            // A079 Garden Hoe: unconditional sow with >=1 vegetable -> +1 clay, +1 stone
            AfterSowHook {
                card_id: "A079".to_string(),
                condition: AfterSowCondition::UnconditionalWithVegetables { min_vegetables: 1 },
                effect: AfterSowEffect::GainResources(vec![(Good::Clay, 1), (Good::Stone, 1)]),
                optional: false,
            },
            // C073 Seaweed Fertilizer: round 1-10 -> +1 grain; round 11+ -> optional +1 vegetable
            AfterSowHook {
                card_id: "C073".to_string(),
                condition: AfterSowCondition::UnconditionalInRoundRange {
                    min_round: 1,
                    max_round: 14,
                },
                effect: AfterSowEffect::GainWithRoundAlternative {
                    primary: (Good::Grain, 1),
                    alt_from_round: 11,
                    alternate: (Good::Vegetable, 1),
                },
                optional: false,
            },
            // E071 Cow Patty: pasture-adjacent sown field -> +1 of planted type on that field
            AfterSowHook {
                card_id: "E071".to_string(),
                condition: AfterSowCondition::AdjacentToPasture,
                effect: AfterSowEffect::ExtraCropOnPastureAdjacentFields { extra_per_field: 1 },
                optional: true,
            },
            // E079 Field Spade: >=1 field sown -> +1 stone
            AfterSowHook {
                card_id: "E079".to_string(),
                condition: AfterSowCondition::SownAtLeastFields { min_fields: 1 },
                effect: AfterSowEffect::GainResources(vec![(Good::Stone, 1)]),
                optional: false,
            },
        ];

        // Round 11 with accept_optional = true: C073 grants Vegetable, E071 adds +1 Veg on cell 1
        let ctx = AfterSowContext::new(0, 11, payload.clone());
        let res = dispatch_after_sow_hooks(&hooks, &ctx, &mut player, true).unwrap();
        assert_eq!(res.fired_cards, vec!["A079", "C073", "E071", "E079"]);
        assert_eq!(player.supply.get(Good::Clay), 1);
        assert_eq!(player.supply.get(Good::Stone), 2); // A079 + E079
        assert_eq!(player.supply.get(Good::Vegetable), 1); // C073 round 11+
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert_eq!(res.extra_crops_placed, vec![(1, Crop::Vegetable, 1)]);
        assert_eq!(
            player.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 3
            }
        );
        // Non-adjacent cell 4 remains untouched at 3
        assert_eq!(
            player.farm[4].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );

        // Round 5 with accept_optional = false: C073 grants Grain, E071 declined
        let mut p2 = Player::new(0, 0);
        let ctx_r5 = AfterSowContext::new(0, 5, payload);
        let res_r5 = dispatch_after_sow_hooks(&hooks, &ctx_r5, &mut p2, false).unwrap();
        assert_eq!(res_r5.fired_cards, vec!["A079", "C073", "E079"]);
        assert_eq!(res_r5.declined_optional_cards, vec!["E071"]);
        assert_eq!(p2.supply.get(Good::Grain), 1);
        assert_eq!(p2.supply.get(Good::Vegetable), 0);
    }

    #[test]
    fn serde_round_trip_and_state_hash_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();

        // Player with last_sow_payload == None omits the field from JSON
        let player_json_before = serde_json::to_string(&game.public.players[0]).unwrap();
        assert!(!player_json_before.contains("last_sow_payload"));

        let payload = SowPayload {
            action_space: Some(Space::GrainUtilization),
            is_unconditional: true,
            sown_field_count: 1,
            sown_grain_fields: 0,
            sown_vegetable_fields: 1,
            distinct_crop_types: 1,
            planted_vegetable: true,
            sown_adjacent_to_pasture: true,
            pasture_adjacent_sown_count: 1,
            sown_coords: vec![(0, 1)],
            any_card_field_sown: false,
            any_newly_plowed_sown: false,
            sown_fields: vec![SownFieldRecord {
                cell: 1,
                coord: (0, 1),
                crop: Crop::Vegetable,
                adjacent_to_pasture: true,
                is_card_field: false,
                newly_plowed: false,
                extra_crop: false,
            }],
        };

        // Round-trip SowPayload, AfterSowContext, BeforeSowHook, AfterSowHook
        let payload_rt: SowPayload =
            serde_json::from_str(&serde_json::to_string(&payload).unwrap()).unwrap();
        assert_eq!(payload_rt, payload);

        let ctx = AfterSowContext::new(0, 11, payload.clone());
        let ctx_rt: AfterSowContext =
            serde_json::from_str(&serde_json::to_string(&ctx).unwrap()).unwrap();
        assert_eq!(ctx_rt, ctx);

        let before_hook = BeforeSowHook {
            card_id: "D017".to_string(),
            require_unconditional: true,
            optional: true,
            sub_action: BeforeSowSubAction::PlowField {
                amount: 1,
                cost: Some((Good::Food, 3)),
                once_per_game: false,
            },
        };
        let before_rt: BeforeSowHook =
            serde_json::from_str(&serde_json::to_string(&before_hook).unwrap()).unwrap();
        assert_eq!(before_rt, before_hook);

        let after_hook = AfterSowHook {
            card_id: "E071".to_string(),
            condition: AfterSowCondition::AdjacentToPasture,
            effect: AfterSowEffect::ExtraCropOnPastureAdjacentFields { extra_per_field: 1 },
            optional: true,
        };
        let after_rt: AfterSowHook =
            serde_json::from_str(&serde_json::to_string(&after_hook).unwrap()).unwrap();
        assert_eq!(after_rt, after_hook);

        // Setting last_sow_payload on Player must NOT perturb LOG_VERSION=5 state_hash
        game.public.players[0].last_sow_payload = Some(payload);
        assert_eq!(game.state_hash(), baseline_hash);

        // Full Player round-trip preserves last_sow_payload
        let player_rt: Player =
            serde_json::from_str(&serde_json::to_string(&game.public.players[0]).unwrap()).unwrap();
        assert_eq!(
            player_rt.last_sow_payload,
            game.public.players[0].last_sow_payload
        );
    }
}

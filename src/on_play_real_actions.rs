//! `on_play` immediate real game actions for A139 / D002 / D003 (Issue #499).
//!
//! Provides rule-validated query and execution primitives for cards whose
//! `on_play` effect immediately grants a real game action rather than a
//! synthetic shortcut:
//! - **A139 窪地のみはり / Hollow Warden**: immediate Major Improvement action
//!   restricted to a Fireplace (`Fireplace2` or `Fireplace3`).
//! - **D002 住居計画 / Dwelling Plan**: immediate Renovation action following
//!   standard upgrade order (`Wood -> Clay -> Stone`), discounts, and card
//!   modifiers.
//! - **D003 あぜの溝 / Furrows**: immediate Sow action restricted to at most
//!   1 empty field, respecting crop supply, vegetable-only fields, and B115
//!   extra-crop rules.
//!
//! All execution paths delegate to the real engine helpers (`buy_improvement`,
//! `renovate_with_cost`, `sow`) and return structured [`OnPlayActionTrigger`]
//! records so callers can fire downstream card event triggers cleanly.

use serde::{Deserialize, Serialize};

use crate::card_zones::CardMoveCtx;
use crate::cards::{CardDefinition, CardEffect, PostPlayDestination, RenovateCost};
use crate::engine::{
    affordable, buy_major_for_on_play, can_buy_major_item, can_renovate_player_with_cost,
    renovate_player_with_cost, sow, Plant, PurchaseMode,
};
use crate::model::{Crop, Game, House, Improvement, Player, Tile, FARM_CELLS};
use crate::pending::{ChainStep, Continuation, PendingKind, PendingResolution};

/// Filter restricting which Major Improvements may be built by an `on_play`
/// Major Improvement grant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MajorImprovementFilter {
    /// Any Major Improvement currently in the market.
    Any,
    /// Only Fireplaces (`Fireplace2` or `Fireplace3`), used by A139.
    FireplaceOnly,
    /// Explicit allow-list of Major Improvements.
    Specific { allowed: Vec<Improvement> },
}

impl MajorImprovementFilter {
    /// Returns `true` if `improvement` satisfies this filter.
    pub fn matches(&self, improvement: Improvement) -> bool {
        match self {
            Self::Any => true,
            Self::FireplaceOnly => {
                matches!(
                    improvement,
                    Improvement::Fireplace2 | Improvement::Fireplace3
                )
            }
            Self::Specific { allowed } => allowed.contains(&improvement),
        }
    }
}

/// Specification for an immediate `on_play` Major Improvement action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayMajorGrant {
    pub source_card_id: String,
    pub filter: MajorImprovementFilter,
    pub optional: bool,
    pub allow_hearth_exchange: bool,
}

impl OnPlayMajorGrant {
    /// Canonical grant for A139 窪地のみはり (Hollow Warden):
    /// immediately take a Major Improvement action restricted to a Fireplace.
    pub fn hollow_warden_a139() -> Self {
        Self {
            source_card_id: "A139".to_string(),
            filter: MajorImprovementFilter::FireplaceOnly,
            optional: false,
            allow_hearth_exchange: false,
        }
    }
}

/// Specification for an immediate `on_play` Renovation action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayRenovationGrant {
    pub source_card_id: String,
    pub cost: RenovateCost,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_house: Option<House>,
    pub optional: bool,
}

impl OnPlayRenovationGrant {
    /// Canonical grant for D002 住居計画 (Dwelling Plan):
    /// immediately take a normal Renovation action.
    pub fn dwelling_plan_d002() -> Self {
        Self {
            source_card_id: "D002".to_string(),
            cost: RenovateCost::Normal,
            target_house: None,
            optional: true,
        }
    }
}

/// One source of a worker-free fencing choice, after an actual card play.
pub(crate) fn granted_fence_after_play(
    player: usize,
    source_card: &str,
    pricing: crate::engine::GrantedFencePricing,
    position: crate::pending::ChainPosition,
) -> crate::pending::PendingDecision {
    crate::pending::PendingDecision::new(
        0,
        player,
        PendingKind::GrantedFence {
            source_card: source_card.to_owned(),
            pricing,
        },
        String::new(),
        serde_json::json!({
            "phase": "After",
            "card_index": position.card_index,
            "effect_index": position.effect_index,
        }),
    )
}

/// Confirm that an answer belongs to the specific new card and effect that
/// created the offer before mutating its owner's farm.
pub(crate) fn settle_granted_fence_after_play(
    game: &mut Game,
    pending: &crate::pending::PendingDecision,
    source_card: &str,
    pricing: crate::engine::GrantedFencePricing,
    plan: Option<&crate::engine::GrantedFencePlan>,
) -> Result<(), String> {
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return Err("fencing requires the real card-play continuation".into());
    };
    if *player != pending.player
        || game.public.active_player != pending.player
        || resume.step != ChainStep::AfterCardPlay
        || resume.phase != crate::card_events::TriggerPhase::After
        || completion
            .previous_player
            .played_cards
            .iter()
            .any(|id| id == source_card)
    {
        return Err("fencing requires the new card played by the active owner".into());
    }
    let owner = game
        .public
        .players
        .get_mut(*player)
        .ok_or("invalid fence owner")?;
    if owner
        .played_cards
        .get(resume.after.card_index)
        .map(String::as_str)
        != Some(source_card)
        || !matches!(
            game.card_set.definition(source_card)
                .and_then(|card| card.effects.get(resume.after.effect_index)),
            Some(CardEffect::OnPlayOptionalFence { pricing: expected }) if *expected == pricing
        )
    {
        return Err("fencing no longer matches the offered card effect".into());
    }
    pricing.settle(owner, plan).map(|_| ())
}

/// An improvement bought as the answer to A095 is played in AfterWorker,
/// after the outer action finished its ordinary AfterCardPlay scan. Preserve
/// that outer continuation while an immediate effect of the bought card runs.
fn angler_work_cursor(game: &Game, pending: &crate::pending::PendingDecision) -> Option<usize> {
    if !matches!(
        &pending.kind,
        PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "A095"
    ) && !matches!(pending.kind, PendingKind::NestedGrantedFence { .. })
    {
        return None;
    }
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return None;
    };
    if *player != pending.player
        || game.public.active_player != *player
        || resume.step != ChainStep::AfterWorker
        || completion.action.space != crate::model::Space::Fishing
    {
        return None;
    }
    let angler_at = completion
        .previous_player
        .played_cards
        .iter()
        .position(|id| id == "A095")?;
    let card = game.card_set.definition("A095")?;
    let angler_effect = |effect: &CardEffect| {
        matches!(
            effect,
            CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. }
        )
    };
    if resume.after.card_index == angler_at
        && card
            .effects
            .get(resume.after.effect_index)
            .is_some_and(angler_effect)
    {
        return Some(*player);
    }
    // The normal resume of a chosen effect group points after its last
    // effect, even if A095 is the child that paused the middle of it.
    let tail = pending.context.get("ordered_effects")?;
    let actor = tail.get("card_owner").and_then(serde_json::Value::as_u64)?;
    let trigger: crate::card_events::PhaseTriggerData =
        serde_json::from_value(tail.get("trigger_data")?.clone()).ok()?;
    (actor == *player as u64
        && trigger.space == Some(crate::model::Space::Fishing)
        && trigger.site == crate::registry::EventKind::WorkerPlaced
        && card.effects.iter().any(angler_effect))
    .then_some(*player)
}

pub(crate) fn next_nested_fence(
    game: &Game,
    answered: &crate::pending::PendingDecision,
    resolution: &PendingResolution,
    before: &Game,
) -> Result<Option<crate::pending::PendingDecision>, String> {
    let Some(player) = angler_work_cursor(game, answered) else {
        return Ok(None);
    };
    let played = &game.public.players[player].played_cards;
    let (id, card_index, start) = match (&answered.kind, resolution) {
        (
            PendingKind::MajorOrMinorImprovementAction {
                source_card,
                options,
                ..
            },
            PendingResolution::MajorOrMinorImprovementAction {
                option: Some(option),
            },
        ) if source_card == "A095" => {
            let Some(crate::pending::MajorOrMinorOption::Minor { card_id, .. }) =
                options.get(*option)
            else {
                return Ok(None);
            };
            let previous = &before.public.players[player].played_cards;
            if previous.iter().any(|id| id == card_id) || !played.starts_with(previous) {
                return Ok(None);
            }
            let Some(offset) = played[previous.len()..].iter().position(|id| id == card_id) else {
                return Ok(None);
            };
            (card_id, previous.len() + offset, 0)
        }
        (
            PendingKind::NestedGrantedFence {
                source_card,
                position,
                ..
            },
            PendingResolution::GrantedFence { .. },
        ) => (
            source_card,
            position.card_index,
            position
                .effect_index
                .checked_add(1)
                .ok_or("fence effect index overflow")?,
        ),
        _ => return Ok(None),
    };
    let Some(card) = game.card_set.definition(id) else {
        return Ok(None);
    };
    let Some((effect_index, pricing)) =
        card.effects
            .iter()
            .enumerate()
            .skip(start)
            .find_map(|(index, effect)| match effect {
                CardEffect::OnPlayOptionalFence { pricing } => Some((index, *pricing)),
                _ => None,
            })
    else {
        return Ok(None);
    };
    let mut child = crate::pending::PendingDecision::new(
        0,
        player,
        PendingKind::NestedGrantedFence {
            source_card: id.clone(),
            pricing,
            position: crate::pending::ChainPosition {
                card_index,
                effect_index,
            },
        },
        String::new(),
        // Carry just the already-chosen effect suffix. A child must finish
        // before those effects resume; other parent's input is not reused.
        answered.context.get("ordered_effects").map_or_else(
            || serde_json::json!({}),
            |tail| serde_json::json!({"ordered_effects":tail}),
        ),
    );
    child.continuation = answered.continuation.clone();
    Ok(Some(child))
}

pub(crate) fn settle_nested_fence(
    game: &mut Game,
    pending: &crate::pending::PendingDecision,
    source_card: &str,
    pricing: crate::engine::GrantedFencePricing,
    position: crate::pending::ChainPosition,
    plan: Option<&crate::engine::GrantedFencePlan>,
) -> Result<(), String> {
    let player = angler_work_cursor(game, pending).ok_or("invalid outer improvement action")?;
    let Continuation::PostWork { completion, .. } = &pending.continuation else {
        return Err("missing nested fence continuation".into());
    };
    let owner = &mut game.public.players[player];
    if position.card_index < completion.previous_player.played_cards.len()
        || owner
            .played_cards
            .get(position.card_index)
            .map(String::as_str)
            != Some(source_card)
        || !matches!(
            game.card_set.definition(source_card)
                .and_then(|card| card.effects.get(position.effect_index)),
            Some(CardEffect::OnPlayOptionalFence { pricing: expected }) if *expected == pricing
        )
    {
        return Err("fencing does not match the newly purchased card".into());
    }
    pricing.settle(owner, plan).map(|_| ())
}

/// This is the pass-left variant of the existing optional renovation effect.
pub(crate) fn is_dwelling_plan(card: &CardDefinition) -> bool {
    card.id == "D002"
        && card.post_play == PostPlayDestination::LeftNeighborHand
        && matches!(
            card.effects.as_slice(),
            [CardEffect::OnPlayRenovate {
                cost: RenovateCost::Normal,
                optional: true,
                target_house: None,
            }]
        )
}

pub(crate) fn can_defer_dwelling_plan(
    card: &CardDefinition,
    player: &Player,
    set: &crate::cards::CardSet,
) -> bool {
    is_dwelling_plan(card)
        && crate::engine::renovation_offer(player, set, &card.id, RenovateCost::Normal, None)
            .is_some()
}

/// Finish the optional effect, then use the shared zone move for traveling cards.
/// Callers run this on a transactional game or a discarded preview clone.
pub(crate) fn finish_dwelling_plan(
    game: &mut Game,
    player: usize,
    choice: &PendingResolution,
) -> Result<(), String> {
    crate::engine::settle_renovation_decision(
        &mut game.public.players[player],
        &game.card_set,
        RenovateCost::Normal,
        None,
        choice,
    )?;
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "D002",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

pub(crate) fn is_dwelling_plan_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    pending.player == player
        && game.public.active_player == player
        && matches!(&pending.kind, PendingKind::Renovate {
            source_card, cost: RenovateCost::Normal, target_house: None,
        }|PendingKind::RenovationPayment{
            source_card, cost: RenovateCost::Normal, target_house: None,..
        } if source_card == "D002")
        && matches!(&pending.continuation, Continuation::PostWork { player: owner, resume, .. }
            if *owner == player && resume.step == ChainStep::AfterCardPlay)
        && game
            .card_set
            .definition("D002")
            .is_some_and(is_dwelling_plan)
}

fn has_dwelling_plan_grant(game: &Game, player: usize, grant: &OnPlayRealActionGrant) -> bool {
    matches!(grant, OnPlayRealActionGrant::Renovation(g)
        if *g == OnPlayRenovationGrant::dwelling_plan_d002())
        && game
            .pending()
            .is_some_and(|pending| is_dwelling_plan_pending(game, pending, player))
}

fn hollow_warden_pending_options<'a>(
    game: &'a Game,
    player: usize,
    grant: &OnPlayRealActionGrant,
) -> Option<&'a [crate::pending::ImprovementOption]> {
    if !matches!(grant, OnPlayRealActionGrant::MajorImprovement(g)
        if *g == OnPlayMajorGrant::hollow_warden_a139())
    {
        return None;
    }
    hollow_warden_work_options(game, player)
}

pub(crate) fn hollow_warden_work_options(
    game: &Game,
    player: usize,
) -> Option<&[crate::pending::ImprovementOption]> {
    let pending = game.pending()?;
    if pending.player != player
        || game.public.active_player != player
        || !matches!(&pending.continuation, Continuation::PostWork { player: owner, resume, .. }
            if *owner == player && resume.step == ChainStep::AfterCardPlay)
    {
        return None;
    }
    match &pending.kind {
        PendingKind::ImprovementAction {
            source_card,
            available_improvements,
            ..
        } if source_card == "A139" => Some(available_improvements),
        _ => None,
    }
}

/// Specification for an immediate `on_play` Sow action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlaySowGrant {
    pub source_card_id: String,
    /// Maximum number of fields that may be sown (`Some(1)` for D003; `None` for unlimited).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fields: Option<usize>,
    pub optional: bool,
}

impl OnPlaySowGrant {
    /// Canonical grant for D003 あぜの溝 (Furrows):
    /// immediately sow at most 1 empty field.
    pub fn furrows_d003() -> Self {
        Self {
            source_card_id: "D003".to_string(),
            max_fields: Some(1),
            optional: true,
        }
    }
}

pub(crate) fn is_furrows(card: &CardDefinition) -> bool {
    card.id == "D003"
        && card.post_play == PostPlayDestination::LeftNeighborHand
        && matches!(card.effects.as_slice(), [CardEffect::OnPlayFurrows])
}

pub(crate) fn can_defer_furrows(card: &CardDefinition, player: &Player) -> bool {
    is_furrows(card) && !legal_sow_targets(player).is_empty()
}

pub(crate) fn furrows_sow_options(player: &Player) -> Vec<Plant> {
    let mut options = Vec::new();
    for cell in legal_sow_targets(player) {
        for crop in [Crop::Grain, Crop::Vegetable] {
            for extra in [false, true] {
                if extra && player.extra_sow_crop_per_field == 0 {
                    continue;
                }
                let planting = Plant { cell, crop, extra };
                if sow(&mut player.clone(), std::slice::from_ref(&planting)).is_ok() {
                    options.push(planting);
                }
            }
        }
    }
    options
}

pub(crate) fn is_furrows_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    pending.player == player
        && game.public.active_player == player
        && matches!(pending.kind, PendingKind::FurrowsSow { .. })
        && matches!(&pending.continuation, Continuation::PostWork { player: owner, resume, .. }
            if *owner == player && resume.step == ChainStep::AfterCardPlay)
        && game
            .public
            .players
            .get(player)
            .is_some_and(|p| p.played_cards.iter().any(|id| id == "D003"))
        && game.card_set.definition("D003").is_some_and(is_furrows)
}

/// Use the normal crop payment, yield, and after-sow chain, then pass left.
/// An explicitly one-field action is never an unconditional sow.
pub(crate) fn finish_furrows(
    game: &mut Game,
    player: usize,
    planting: Option<&Plant>,
) -> Result<(), String> {
    if let Some(planting) = planting {
        let p = &mut game.public.players[player];
        let plantings = std::slice::from_ref(planting);
        sow(p, plantings)?;
        let payload = crate::sow_hooks::SowPayload::from_plantings(p, None, false, plantings, &[]);
        game.dispatch_after_sow_with_payload(player, payload)?;
    }
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "D003",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

fn furrows_pending_options<'a>(
    game: &'a Game,
    player: usize,
    grant: &OnPlayRealActionGrant,
) -> Option<&'a [Plant]> {
    let pending = game.pending()?;
    if !matches!(grant, OnPlayRealActionGrant::Sow(g) if *g == OnPlaySowGrant::furrows_d003())
        || !is_furrows_pending(game, pending, player)
    {
        return None;
    }
    match &pending.kind {
        PendingKind::FurrowsSow { options } => Some(options),
        _ => None,
    }
}

/// Unified specification for immediate `on_play` real game actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OnPlayRealActionGrant {
    MajorImprovement(OnPlayMajorGrant),
    Renovation(OnPlayRenovationGrant),
    Sow(OnPlaySowGrant),
}

impl OnPlayRealActionGrant {
    /// Look up the canonical `on_play` real-action grant for a card ID.
    pub fn for_card(card_id: &str) -> Option<Self> {
        match card_id {
            "A139" => Some(Self::MajorImprovement(
                OnPlayMajorGrant::hollow_warden_a139(),
            )),
            "D002" => Some(Self::Renovation(OnPlayRenovationGrant::dwelling_plan_d002())),
            "D003" => Some(Self::Sow(OnPlaySowGrant::furrows_d003())),
            _ => None,
        }
    }

    /// Card ID that granted this action.
    pub fn source_card_id(&self) -> &str {
        match self {
            Self::MajorImprovement(g) => &g.source_card_id,
            Self::Renovation(g) => &g.source_card_id,
            Self::Sow(g) => &g.source_card_id,
        }
    }

    /// Returns `true` if the player may decline this grant even when executable.
    pub fn is_optional(&self) -> bool {
        match self {
            Self::MajorImprovement(g) => g.optional,
            Self::Renovation(g) => g.optional,
            Self::Sow(g) => g.optional,
        }
    }
}

/// Player decision for resolving an [`OnPlayRealActionGrant`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OnPlayRealActionChoice {
    /// Decline (or skip when no legal move exists) the granted action.
    Decline,
    /// Build a Major Improvement matching the grant's filter.
    BuildMajor {
        improvement: Improvement,
        mode: PurchaseMode,
    },
    /// Execute the granted Renovation action.
    Renovate,
    /// Execute the granted Sow action on the specified empty fields.
    Sow { plantings: Vec<Plant> },
}

/// Domain event emitted when an immediate `on_play` real action executes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OnPlayActionTrigger {
    MajorImprovementBuilt {
        player: usize,
        source_card_id: String,
        improvement: Improvement,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exchanged_fireplace: Option<Improvement>,
    },
    HouseRenovated {
        player: usize,
        source_card_id: String,
        from: House,
        to: House,
    },
    FieldsSown {
        player: usize,
        source_card_id: String,
        plantings: Vec<Plant>,
    },
}

/// Result of resolving an [`OnPlayRealActionGrant`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayRealActionOutcome {
    pub source_card_id: String,
    pub executed: bool,
    pub triggers: Vec<OnPlayActionTrigger>,
}

/// Return all Major Improvements in `market` that `player` can legally build
/// under `grant`, preserving market order.
pub fn legal_major_improvements(
    player: &Player,
    market: &[Improvement],
    grant: &OnPlayMajorGrant,
) -> Vec<Improvement> {
    market
        .iter()
        .copied()
        .filter(|&imp| {
            if !grant.filter.matches(imp) {
                return false;
            }
            if grant.allow_hearth_exchange {
                can_buy_major_item(player, imp, market)
            } else {
                affordable(player, imp)
            }
        })
        .collect()
}

/// Check the house tier and payment only; authorization requires the game and pending grant.
pub fn can_execute_on_play_renovation(player: &Player, grant: &OnPlayRenovationGrant) -> bool {
    can_renovate_player_with_cost(player, grant.cost, grant.target_house)
}

/// Return all farm cell indices that are empty fields and can accept at least
/// one crop currently in `player.supply` (respecting B068 `vegetable_only_fields`).
pub fn legal_sow_targets(player: &Player) -> Vec<usize> {
    let has_grain = player.supply.grain > 0;
    let has_vegetable = player.supply.vegetable > 0;
    if !has_grain && !has_vegetable {
        return Vec::new();
    }
    player
        .farm
        .iter()
        .enumerate()
        .take(FARM_CELLS)
        .filter_map(|(cell, c)| {
            let is_empty_field = matches!(
                c.tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            );
            if !is_empty_field {
                return None;
            }
            let can_plant_grain = has_grain && !player.vegetable_only_fields.contains(&cell);
            let can_plant_veg = has_vegetable;
            if can_plant_grain || can_plant_veg {
                Some(cell)
            } else {
                None
            }
        })
        .collect()
}

/// Returns `true` if `player` can legally sow at least one field under `grant`.
pub fn can_execute_on_play_sow(player: &Player, grant: &OnPlaySowGrant) -> bool {
    if grant.max_fields == Some(0) {
        return false;
    }
    !legal_sow_targets(player).is_empty()
}

/// Returns `true` if `player_id` has at least one legal execution for `grant`.
pub fn can_execute_on_play_grant(
    game: &Game,
    player_id: usize,
    grant: &OnPlayRealActionGrant,
) -> bool {
    let player = match game.public.players.get(player_id) {
        Some(p) => p,
        None => return false,
    };
    if grant.source_card_id() == "A139" {
        return hollow_warden_pending_options(game, player_id, grant)
            .is_some_and(|options| !options.is_empty());
    }
    if grant.source_card_id() == "D003" {
        return furrows_pending_options(game, player_id, grant)
            .is_some_and(|options| !options.is_empty());
    }
    if grant.source_card_id() == "D002" && !has_dwelling_plan_grant(game, player_id, grant) {
        return false;
    }
    match grant {
        OnPlayRealActionGrant::MajorImprovement(g) => {
            !legal_major_improvements(player, &game.public.improvement_market, g).is_empty()
        }
        OnPlayRealActionGrant::Renovation(g) => can_execute_on_play_renovation(player, g),
        OnPlayRealActionGrant::Sow(g) => can_execute_on_play_sow(player, g),
    }
}

/// Validate and execute (or decline) an immediate `on_play` real game action on
/// `game` for `player_id`.
///
/// All mutations are transactional: if validation or payment fails, `game` is
/// left unchanged and an `Err(String)` is returned.
pub fn execute_on_play_real_action(
    game: &mut Game,
    player_id: usize,
    grant: &OnPlayRealActionGrant,
    choice: OnPlayRealActionChoice,
) -> Result<OnPlayRealActionOutcome, String> {
    if player_id >= game.public.players.len() {
        return Err(format!("invalid player id {player_id}"));
    }
    let source_card_id = grant.source_card_id().to_string();
    if source_card_id == "A139" {
        let options = hollow_warden_pending_options(game, player_id, grant)
            .ok_or("A139 requires a pending Fireplace purchase for the active player")?;
        let OnPlayRealActionChoice::BuildMajor { improvement, mode } = choice else {
            return Err("A139 requires choosing an offered Fireplace".into());
        };
        if matches!(mode, PurchaseMode::Exchange(_)) {
            return Err("A139 does not authorize an improvement exchange".into());
        }
        let improvement_index = options
            .iter()
            .position(|option| option.improvement_id == improvement.id())
            .ok_or("A139 only authorizes an offered Fireplace")?;
        game.resolve_pending_and_resume(PendingResolution::ImprovementAction {
            improvement_index,
        })?;
        return Ok(OnPlayRealActionOutcome {
            source_card_id: source_card_id.clone(),
            executed: true,
            triggers: vec![OnPlayActionTrigger::MajorImprovementBuilt {
                player: player_id,
                source_card_id,
                improvement,
                exchanged_fireplace: None,
            }],
        });
    }
    if source_card_id == "D003" {
        let options = furrows_pending_options(game, player_id, grant)
            .ok_or("D003 requires a pending sow choice for the active player")?;
        let planting = match choice {
            OnPlayRealActionChoice::Decline => None,
            OnPlayRealActionChoice::Sow { mut plantings } if plantings.len() == 1 => {
                let planting = plantings.pop().expect("exactly one planting");
                if !options.contains(&planting) {
                    return Err("planting was not offered by Furrows".into());
                }
                Some(planting)
            }
            _ => return Err("D003 offers exactly one planting or decline".into()),
        };
        game.resolve_pending_and_resume(PendingResolution::FurrowsSow {
            planting: planting.clone(),
        })?;
        let executed = planting.is_some();
        let triggers = planting
            .map(|planting| OnPlayActionTrigger::FieldsSown {
                player: player_id,
                source_card_id: source_card_id.clone(),
                plantings: vec![planting],
            })
            .into_iter()
            .collect();
        return Ok(OnPlayRealActionOutcome {
            source_card_id,
            executed,
            triggers,
        });
    }
    if source_card_id == "D002" {
        if !has_dwelling_plan_grant(game, player_id, grant) {
            return Err("D002 requires a pending renovation for the active player".into());
        }
        let confirmed = match choice {
            OnPlayRealActionChoice::Renovate => true,
            OnPlayRealActionChoice::Decline => false,
            _ => return Err("D002 offers only a renovation or decline".into()),
        };
        let from = game.public.players[player_id].house;
        // Always use the same engine resolution as normal play, including the
        // continued worker action, renovation triggers, and replay event.
        game.resolve_pending_and_resume(PendingResolution::Renovate { confirmed })?;
        let triggers = if confirmed {
            vec![OnPlayActionTrigger::HouseRenovated {
                player: player_id,
                source_card_id: source_card_id.clone(),
                from,
                to: game.public.players[player_id].house,
            }]
        } else {
            Vec::new()
        };
        return Ok(OnPlayRealActionOutcome {
            source_card_id,
            executed: confirmed,
            triggers,
        });
    }

    match choice {
        OnPlayRealActionChoice::Decline => {
            if !grant.is_optional() && can_execute_on_play_grant(game, player_id, grant) {
                return Err(format!(
                    "on_play action from {source_card_id} is mandatory while legal"
                ));
            }
            Ok(OnPlayRealActionOutcome {
                source_card_id,
                executed: false,
                triggers: Vec::new(),
            })
        }
        OnPlayRealActionChoice::BuildMajor { improvement, mode } => {
            let major_grant = match grant {
                OnPlayRealActionGrant::MajorImprovement(g) => g,
                _ => return Err("grant does not authorize a major improvement action".into()),
            };
            if !major_grant.filter.matches(improvement) {
                return Err(format!(
                    "improvement {improvement:?} is not permitted by {source_card_id}"
                ));
            }
            if !major_grant.allow_hearth_exchange && matches!(mode, PurchaseMode::Exchange(_)) {
                return Err(format!(
                    "fireplace exchange is not permitted by {source_card_id}"
                ));
            }
            let effective_mode = if !major_grant.allow_hearth_exchange && mode == PurchaseMode::Auto
            {
                PurchaseMode::Pay
            } else {
                mode
            };
            let exchanged_fireplace =
                buy_major_for_on_play(game, player_id, improvement, effective_mode)?;
            Ok(OnPlayRealActionOutcome {
                source_card_id: source_card_id.clone(),
                executed: true,
                triggers: vec![OnPlayActionTrigger::MajorImprovementBuilt {
                    player: player_id,
                    source_card_id,
                    improvement,
                    exchanged_fireplace,
                }],
            })
        }
        OnPlayRealActionChoice::Renovate => {
            let reno_grant = match grant {
                OnPlayRealActionGrant::Renovation(g) => g,
                _ => return Err("grant does not authorize a renovation action".into()),
            };
            let player = &mut game.public.players[player_id];
            let from = player.house;
            let mut trial = player.clone();
            renovate_player_with_cost(&mut trial, reno_grant.cost, reno_grant.target_house)?;
            let to = trial.house;
            *player = trial;
            Ok(OnPlayRealActionOutcome {
                source_card_id: source_card_id.clone(),
                executed: true,
                triggers: vec![OnPlayActionTrigger::HouseRenovated {
                    player: player_id,
                    source_card_id,
                    from,
                    to,
                }],
            })
        }
        OnPlayRealActionChoice::Sow { plantings } => {
            let sow_grant = match grant {
                OnPlayRealActionGrant::Sow(g) => g,
                _ => return Err("grant does not authorize a sow action".into()),
            };
            if plantings.is_empty() {
                return Err(
                    "sow choice must include at least one field; use Decline to skip".into(),
                );
            }
            if let Some(max_fields) = sow_grant.max_fields {
                if plantings.len() > max_fields {
                    return Err(format!(
                        "{source_card_id} allows sowing at most {max_fields} field(s), got {}",
                        plantings.len()
                    ));
                }
            }
            let player = &mut game.public.players[player_id];
            let mut trial = player.clone();
            sow(&mut trial, &plantings)?;
            *player = trial;
            Ok(OnPlayRealActionOutcome {
                source_card_id: source_card_id.clone(),
                executed: true,
                triggers: vec![OnPlayActionTrigger::FieldsSown {
                    player: player_id,
                    source_card_id,
                    plantings,
                }],
            })
        }
    }
}

/// Helper for callers constructing a single-field [`Plant`] without B115 extra crop.
pub fn single_field_plant(cell: usize, crop: Crop) -> Plant {
    Plant {
        cell,
        crop,
        extra: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Config;

    fn test_game() -> Game {
        Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 2,
        })
    }

    #[test]
    fn canonical_grants_lookup_for_a139_d002_d003() {
        assert_eq!(
            OnPlayRealActionGrant::for_card("A139"),
            Some(OnPlayRealActionGrant::MajorImprovement(
                OnPlayMajorGrant::hollow_warden_a139()
            ))
        );
        assert_eq!(
            OnPlayRealActionGrant::for_card("D002"),
            Some(OnPlayRealActionGrant::Renovation(
                OnPlayRenovationGrant::dwelling_plan_d002()
            ))
        );
        assert_eq!(
            OnPlayRealActionGrant::for_card("D003"),
            Some(OnPlayRealActionGrant::Sow(OnPlaySowGrant::furrows_d003()))
        );
        assert_eq!(OnPlayRealActionGrant::for_card("UNKNOWN"), None);
    }

    #[test]
    fn a139_affordability_does_not_authorize_a_purchase_before_play() {
        let mut game = test_game();
        game.public.players[0].supply.clay = 5;
        let grant = OnPlayRealActionGrant::for_card("A139").unwrap();
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        let before = game.state_hash();
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::BuildMajor {
                    improvement: Improvement::Fireplace2,
                    mode: PurchaseMode::Pay,
                },
            )
            .is_err());
        assert_eq!(game.state_hash(), before);
    }

    #[test]
    fn d002_affordability_does_not_authorize_a_renovation_without_card_play() {
        let mut game = test_game();
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        let grant = OnPlayRealActionGrant::for_card("D002").expect("D002 grant");
        assert!(grant.is_optional());
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        let before = game.save_json().unwrap();
        for choice in [
            OnPlayRealActionChoice::Renovate,
            OnPlayRealActionChoice::Decline,
        ] {
            assert!(game.execute_on_play_real_action(0, &grant, choice).is_err());
        }
        assert_eq!(game.save_json().unwrap(), before);
    }

    #[test]
    fn generic_sow_grant_sows_at_most_one_empty_field_and_enforces_rules() {
        let mut game = test_game();
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].supply.grain = 2;
        game.public.players[0].supply.vegetable = 1;

        let grant = OnPlayRealActionGrant::Sow(OnPlaySowGrant {
            source_card_id: "TEST_SOW".into(),
            max_fields: Some(1),
            optional: false,
        });
        assert!(game.can_execute_on_play_real_action(0, &grant));

        // Rejects sowing 2 fields under this grant (max_fields = 1), without mutating state.
        let err = game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![
                        single_field_plant(2, Crop::Grain),
                        single_field_plant(3, Crop::Vegetable),
                    ],
                },
            )
            .expect_err("the grant must reject 2 fields");
        assert!(err.contains("at most 1"));
        assert_eq!(game.public.players[0].supply.grain, 2);
        assert_eq!(game.public.players[0].supply.vegetable, 1);

        // Rejects empty plantings vector (must use Decline).
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow { plantings: vec![] }
            )
            .is_err());

        // Sows 1 field with Grain (yield 3).
        let outcome = game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![single_field_plant(2, Crop::Grain)],
                },
            )
            .expect("single-field sow should succeed");
        assert!(outcome.executed);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            outcome.triggers,
            vec![OnPlayActionTrigger::FieldsSown {
                player: 0,
                source_card_id: "TEST_SOW".to_string(),
                plantings: vec![single_field_plant(2, Crop::Grain)],
            }]
        );
    }

    #[test]
    fn generic_sow_grant_respects_vegetable_only_field_and_no_field_case() {
        let mut game = test_game();
        let grant = OnPlayRealActionGrant::Sow(OnPlaySowGrant {
            source_card_id: "TEST_SOW".into(),
            max_fields: Some(1),
            optional: false,
        });

        // No fields at all: unexecutable, decline succeeds.
        game.public.players[0].supply.grain = 1;
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        let skipped = game
            .execute_on_play_real_action(0, &grant, OnPlayRealActionChoice::Decline)
            .expect("decline with no fields should succeed");
        assert!(!skipped.executed);

        // B068 vegetable-only field: grain alone is not legal.
        game.public.players[0].farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].vegetable_only_fields.insert(4);
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![single_field_plant(4, Crop::Grain)],
                },
            )
            .is_err());

        // With a vegetable, sowing cell 4 succeeds (yield 2).
        game.public.players[0].supply.vegetable = 1;
        assert!(game.can_execute_on_play_real_action(0, &grant));
        let outcome = game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![single_field_plant(4, Crop::Vegetable)],
                },
            )
            .expect("vegetable on vegetable-only field should succeed");
        assert!(outcome.executed);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(
            game.public.players[0].farm[4].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
    }

    #[test]
    fn hearth_exchange_and_mandatory_decline_semantics() {
        let mut game = test_game();
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public
            .improvement_market
            .retain(|&i| i != Improvement::Fireplace2);

        let any_grant = OnPlayRealActionGrant::MajorImprovement(OnPlayMajorGrant {
            source_card_id: "TEST_MAJOR".to_string(),
            filter: MajorImprovementFilter::Any,
            optional: false,
            allow_hearth_exchange: true,
        });

        // Mandatory while executable -> Decline rejected.
        assert!(game
            .execute_on_play_real_action(0, &any_grant, OnPlayRealActionChoice::Decline)
            .is_err());

        // Exchange Fireplace2 -> Hearth4.
        let outcome = game
            .execute_on_play_real_action(
                0,
                &any_grant,
                OnPlayRealActionChoice::BuildMajor {
                    improvement: Improvement::Hearth4,
                    mode: PurchaseMode::Exchange(Improvement::Fireplace2),
                },
            )
            .expect("hearth exchange should succeed");
        assert!(outcome.executed);
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Hearth4));
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Fireplace2));
        assert_eq!(
            outcome.triggers,
            vec![OnPlayActionTrigger::MajorImprovementBuilt {
                player: 0,
                source_card_id: "TEST_MAJOR".to_string(),
                improvement: Improvement::Hearth4,
                exchanged_fireplace: Some(Improvement::Fireplace2),
            }]
        );
    }

    #[test]
    fn serde_round_trip_preserves_grant_choice_and_outcome() {
        let grant = OnPlayRealActionGrant::for_card("D003").expect("D003 grant");
        let choice = OnPlayRealActionChoice::Sow {
            plantings: vec![single_field_plant(2, Crop::Grain)],
        };
        let outcome = OnPlayRealActionOutcome {
            source_card_id: "D003".to_string(),
            executed: true,
            triggers: vec![OnPlayActionTrigger::FieldsSown {
                player: 0,
                source_card_id: "D003".to_string(),
                plantings: vec![single_field_plant(2, Crop::Grain)],
            }],
        };

        let g_json = serde_json::to_string(&grant).expect("serialize grant");
        let c_json = serde_json::to_string(&choice).expect("serialize choice");
        let o_json = serde_json::to_string(&outcome).expect("serialize outcome");

        assert_eq!(
            serde_json::from_str::<OnPlayRealActionGrant>(&g_json).expect("deserialize grant"),
            grant
        );
        assert_eq!(
            serde_json::from_str::<OnPlayRealActionChoice>(&c_json).expect("deserialize choice"),
            choice
        );
        assert_eq!(
            serde_json::from_str::<OnPlayRealActionOutcome>(&o_json).expect("deserialize outcome"),
            outcome
        );
    }
}

//! Unified Turn-Flow (V05) and Anytime Free-Action Window (V10) Foundation (B5).
//!
//! Provides declarative action windows (`ActionWindow`), frequency tracking
//! (`FreeActionFrequency`), free-action dispatch (`CardFreeActionOp`),
//! consecutive placement (`ActiveConsecutivePlacement`), action substitution
//! (`ActionKind`), granted follow-up actions (`GrantedActionKind`), phase
//! skipping (`SkippablePhase`), and action prohibitions (`ForbiddenActionKind`).

use crate::cards::{CardEffect, CardSet};
use crate::model::{Crop, Good, Player, Space, Tile, FARM_CELLS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Declarative timing window during which a card's free action may be invoked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionWindow {
    /// Only during the card owner's own work-phase turn.
    OwnTurn,
    /// Only during another player's work-phase turn.
    OtherPlayerTurn,
    /// During any player's turn in the work phase.
    WorkPhaseAnyTurn,
    /// Only during the harvest feeding phase.
    FeedingPhase,
    /// Only at a round boundary (start/end of round).
    RoundBoundary,
    /// At any time while the game is active and no `PendingDecision` is open.
    Anytime,
}

impl ActionWindow {
    /// Whether this window is currently open for `player` on the `apply_free` path.
    ///
    /// Whenever a `PendingDecision` is awaiting resolution (`has_pending == true`),
    /// ALL free-action windows are closed to preserve deterministic replay and
    /// state-hash integrity.
    pub fn is_open(
        self,
        player: usize,
        active_player: usize,
        in_work_phase: bool,
        has_pending: bool,
    ) -> bool {
        if has_pending {
            return false;
        }
        match self {
            Self::OwnTurn => in_work_phase && player == active_player,
            Self::OtherPlayerTurn => in_work_phase && player != active_player,
            Self::WorkPhaseAnyTurn => in_work_phase,
            Self::FeedingPhase | Self::RoundBoundary => false,
            Self::Anytime => true,
        }
    }
}

/// Frequency limit for a card's free action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreeActionFrequency {
    Unlimited,
    OncePerTurn,
    OncePerRound,
    OncePerGame,
}

/// Declarative specification of a card-backed anytime/windowed free action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CardFreeActionKind {
    /// A071 Clearing Spade: move 1 crop from a field with `>= min_source_crops`
    /// to an empty field.
    MoveCrop { min_source_crops: u8 },
    /// C018 Roll-Over Plow: with at least `min_cultivated_fields` cultivated
    /// fields, discard all goods from one cultivated field and plow 1 field.
    DiscardFieldAndPlow { min_cultivated_fields: usize },
    /// C057 Crudite: discard the top vegetable of a field stack with
    /// `>= min_stack` vegetables to gain `food` food.
    DiscardStackedVegetableForFood { min_stack: u8, food: u32 },
    /// C069 Land Consolidation: replace `grain_cost` grain in one field with
    /// `vegetable_gain` vegetable in that same field.
    ReplaceFieldGrainWithVegetable { grain_cost: u8, vegetable_gain: u8 },
    /// C094 Stable Cleaner: build stables without placing a person at
    /// `wood_per_stable` wood + `food_per_stable` food per stable.
    BuildStablesWithoutPerson {
        wood_per_stable: u32,
        food_per_stable: u32,
    },
}

/// Concrete player-supplied operation payload for `FreeAction::CardEffect`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum CardFreeActionOp {
    MoveCrop {
        from_field: usize,
        to_field: usize,
    },
    DiscardFieldAndPlow {
        clear_field: usize,
        plow_cell: usize,
    },
    DiscardStackedVegetableForFood {
        field: usize,
    },
    ReplaceFieldGrainWithVegetable {
        field: usize,
    },
    BuildStablesWithoutPerson {
        cells: Vec<usize>,
    },
}

/// Constraint attached to a consecutive-placement sequence (V05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsecutivePlacementConstraint {
    /// No space restriction across the consecutive placements.
    None,
    /// B024 Lasso: at least one of the consecutive placements must be on
    /// Sheep Market, Pig (Boar) Market, or Cattle Market.
    AtLeastOneLivestockMarket,
}

impl ConsecutivePlacementConstraint {
    pub fn is_livestock_market(space: Space) -> bool {
        matches!(
            space,
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket
        )
    }
}

/// Runtime state for an active consecutive-placement sequence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveConsecutivePlacement {
    pub player: usize,
    pub source_card: String,
    pub remaining_placements: u8,
    pub constraint: ConsecutivePlacementConstraint,
    pub constraint_satisfied: bool,
    /// True during the work turn that activated consecutive placement so
    /// `commit_worker_placement` does not decrement `remaining_placements`
    /// on the activating play itself.
    #[serde(default)]
    pub just_activated: bool,
}

/// Action kinds participating in V05 action substitution (`ReplaceAction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    MinorImprovement,
    BakeBread,
    Sow,
    BuildStables,
    Occupation,
    FamilyGrowth,
    Renovation,
    Fencing,
}

/// Additional action granted after using a matching action space (V05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantedActionKind {
    BakeBread,
    Sow,
}

/// Game phase that may be skipped by a card effect (V05 `OnPlaySkipPhase`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkippablePhase {
    /// C108 Layabout: skip the entire next harvest (field, feeding, breeding).
    NextHarvest,
}

/// Action category that may be forbidden by a card effect (V05 `ForbidAction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForbiddenActionKind {
    PlayOccupation,
    FamilyGrowth,
    DiscardResource,
    PlayMinorImprovement,
}

/// Public turn-flow and free-action ledger stored on `PublicState`.
///
/// Annotated with `#[serde(default, skip_serializing_if = "TurnFlowState::is_empty")]`
/// so games that never trigger V05/V10 effects serialize byte-identically to
/// pre-B5 states, and excluded from `PublicStateHashMaterialV5` to preserve
/// `LOG_VERSION=5` `state_hash` compatibility.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnFlowState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consecutive_placement: Option<ActiveConsecutivePlacement>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub skip_next_harvest: BTreeSet<usize>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub free_action_uses_turn: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub free_action_uses_round: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub free_action_uses_game: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forbidden_actions: BTreeMap<usize, BTreeSet<ForbiddenActionKind>>,
}

impl TurnFlowState {
    pub fn is_empty(&self) -> bool {
        self.consecutive_placement.is_none()
            && self.skip_next_harvest.is_empty()
            && self.free_action_uses_turn.is_empty()
            && self.free_action_uses_round.is_empty()
            && self.free_action_uses_game.is_empty()
            && self.forbidden_actions.is_empty()
    }

    pub fn on_turn_advance(&mut self) {
        self.free_action_uses_turn.clear();
    }

    pub fn on_round_start(&mut self) {
        self.consecutive_placement = None;
        self.free_action_uses_turn.clear();
        self.free_action_uses_round.clear();
    }

    pub fn mark_skip_next_harvest(&mut self, player: usize) {
        self.skip_next_harvest.insert(player);
    }

    pub fn is_harvest_skipped(&self, player: usize) -> bool {
        self.skip_next_harvest.contains(&player)
    }

    pub fn consume_skip_next_harvest(&mut self, player: usize) -> bool {
        self.skip_next_harvest.remove(&player)
    }

    pub fn forbid_action(&mut self, player: usize, action: ForbiddenActionKind) {
        self.forbidden_actions
            .entry(player)
            .or_default()
            .insert(action);
    }

    pub fn is_action_forbidden(&self, player: usize, action: ForbiddenActionKind) -> bool {
        self.forbidden_actions
            .get(&player)
            .is_some_and(|set| set.contains(&action))
    }

    fn usage_key(player: usize, card_id: &str) -> String {
        format!("{player}:{card_id}")
    }

    pub fn can_use_free_action(
        &self,
        player: usize,
        card_id: &str,
        frequency: FreeActionFrequency,
    ) -> bool {
        let key = Self::usage_key(player, card_id);
        match frequency {
            FreeActionFrequency::Unlimited => true,
            FreeActionFrequency::OncePerTurn => {
                self.free_action_uses_turn.get(&key).copied().unwrap_or(0) == 0
            }
            FreeActionFrequency::OncePerRound => {
                self.free_action_uses_round.get(&key).copied().unwrap_or(0) == 0
            }
            FreeActionFrequency::OncePerGame => {
                self.free_action_uses_game.get(&key).copied().unwrap_or(0) == 0
            }
        }
    }

    pub fn record_free_action_use(
        &mut self,
        player: usize,
        card_id: &str,
        frequency: FreeActionFrequency,
    ) {
        let key = Self::usage_key(player, card_id);
        match frequency {
            FreeActionFrequency::Unlimited => {}
            FreeActionFrequency::OncePerTurn => {
                *self.free_action_uses_turn.entry(key).or_insert(0) += 1;
            }
            FreeActionFrequency::OncePerRound => {
                *self.free_action_uses_round.entry(key).or_insert(0) += 1;
            }
            FreeActionFrequency::OncePerGame => {
                *self.free_action_uses_game.entry(key).or_insert(0) += 1;
            }
        }
    }
}

/// Returns whether `player` owns a played card with a matching `ReplaceAction`.
pub fn player_can_replace_action(
    card_set: &CardSet,
    player: &Player,
    from: ActionKind,
    to: ActionKind,
) -> bool {
    if !card_set.enabled() {
        return false;
    }
    player.played_cards.iter().any(|card_id| {
        card_set.definition(card_id).is_some_and(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::ReplaceAction { from: f, to: t } if *f == from && *t == to
                )
            })
        })
    })
}

/// Returns whether `player` is prohibited from performing `action` by either
/// a played card's `ForbidAction` effect or the runtime `turn_flow` ledger.
pub fn is_action_forbidden_for_player(
    card_set: &CardSet,
    turn_flow: &TurnFlowState,
    player_id: usize,
    player: &Player,
    action: ForbiddenActionKind,
) -> bool {
    if turn_flow.is_action_forbidden(player_id, action) {
        return true;
    }
    if !card_set.enabled() {
        return false;
    }
    player.played_cards.iter().any(|card_id| {
        card_set.definition(card_id).is_some_and(|card| {
            card.effects.iter().any(
                |effect| matches!(effect, CardEffect::ForbidAction { action: a } if *a == action),
            )
        })
    })
}

/// Execute a card-backed free action (`FreeAction::CardEffect`) through the
/// shared V10 window and frequency gate.
#[allow(clippy::too_many_arguments)]
pub fn execute_card_free_action(
    card_set: &CardSet,
    turn_flow: &mut TurnFlowState,
    player_id: usize,
    player: &mut Player,
    active_player: usize,
    in_work_phase: bool,
    has_pending: bool,
    card_id: &str,
    op: &CardFreeActionOp,
) -> Result<(), String> {
    if !card_set.enabled() {
        return Err("cards are not enabled".into());
    }
    if !player.played_cards.iter().any(|c| c == card_id) {
        return Err(format!("player does not own played card {card_id}"));
    }
    let card = card_set
        .definition(card_id)
        .ok_or_else(|| format!("unknown card {card_id}"))?;

    let mut matched_effect = None;
    for effect in &card.effects {
        if let CardEffect::AnytimeFreeAction {
            window,
            frequency,
            kind,
        } = effect
        {
            if op_matches_kind(op, kind) {
                matched_effect = Some((*window, *frequency, kind.clone()));
                break;
            }
        }
    }
    // #681 bridge: main wires V10 cards (e.g. C018 回転鋤) through
    // `CardEffect::Anytime` instead of `AnytimeFreeAction`. Accept those
    // definitions here so the `FreeAction::CardEffect` path keeps working for
    // cards registered with main's encoding. The window contract mirrors
    // `Game::current_action_window`: the owning player's own turn with no
    // pending decision.
    if matched_effect.is_none() {
        for effect in &card.effects {
            let CardEffect::Anytime(spec) = effect else {
                continue;
            };
            let crate::cards::AnytimeActionKind::ClearFieldAndPlow {
                requires_cultivated_fields,
                ..
            } = &spec.action
            else {
                continue;
            };
            if !op_matches_kind(
                op,
                &CardFreeActionKind::DiscardFieldAndPlow {
                    min_cultivated_fields: usize::from(*requires_cultivated_fields),
                },
            ) {
                continue;
            }
            if has_pending || player_id != active_player {
                return Err(
                    "anytime card effect is not allowed in current action window".into(),
                );
            }
            let frequency = match spec.frequency {
                crate::cards::AnytimeFrequency::Unlimited => FreeActionFrequency::Unlimited,
                crate::cards::AnytimeFrequency::OncePerTurn => FreeActionFrequency::OncePerTurn,
                crate::cards::AnytimeFrequency::OncePerRound => FreeActionFrequency::OncePerRound,
                crate::cards::AnytimeFrequency::OncePerGame => FreeActionFrequency::OncePerGame,
            };
            matched_effect = Some((
                ActionWindow::OwnTurn,
                frequency,
                CardFreeActionKind::DiscardFieldAndPlow {
                    min_cultivated_fields: usize::from(*requires_cultivated_fields),
                },
            ));
            break;
        }
    }
    let Some((window, frequency, kind)) = matched_effect else {
        return Err(format!(
            "card {card_id} does not support free-action op {op:?}"
        ));
    };

    if !window.is_open(player_id, active_player, in_work_phase, has_pending) {
        return Err(format!(
            "free-action window {window:?} is closed for card {card_id}"
        ));
    }
    if !turn_flow.can_use_free_action(player_id, card_id, frequency) {
        return Err(format!(
            "free-action frequency {frequency:?} exhausted for card {card_id}"
        ));
    }

    match (kind, op) {
        (
            CardFreeActionKind::MoveCrop { min_source_crops },
            CardFreeActionOp::MoveCrop {
                from_field,
                to_field,
            },
        ) => {
            if *from_field >= FARM_CELLS || *to_field >= FARM_CELLS || from_field == to_field {
                return Err("invalid field indices for crop move".into());
            }
            let crop_kind = match player.farm[*from_field].tile {
                Tile::Field {
                    crop: Some(kind),
                    remaining,
                } if remaining >= min_source_crops => kind,
                _ => {
                    return Err(format!(
                        "source field must have at least {min_source_crops} crops"
                    ));
                }
            };
            if !matches!(
                player.farm[*to_field].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            ) {
                return Err("destination must be an empty field".into());
            }
            if let Tile::Field { remaining, .. } = &mut player.farm[*from_field].tile {
                *remaining -= 1;
            }
            player.farm[*to_field].tile = Tile::Field {
                crop: Some(crop_kind),
                remaining: 1,
            };
        }
        (
            CardFreeActionKind::DiscardFieldAndPlow {
                min_cultivated_fields,
            },
            CardFreeActionOp::DiscardFieldAndPlow {
                clear_field,
                plow_cell,
            },
        ) => {
            let cultivated_count = player
                .farm
                .iter()
                .filter(|c| {
                    matches!(
                        c.tile,
                        Tile::Field {
                            crop: Some(_),
                            remaining
                        } if remaining > 0
                    )
                })
                .count();
            if cultivated_count < min_cultivated_fields {
                return Err(format!(
                    "requires at least {min_cultivated_fields} cultivated fields (have {cultivated_count})"
                ));
            }
            if *clear_field >= FARM_CELLS {
                return Err("clear_field out of range".into());
            }
            if !matches!(
                player.farm[*clear_field].tile,
                Tile::Field {
                    crop: Some(_),
                    remaining
                } if remaining > 0
            ) {
                return Err("clear_field must be a cultivated field".into());
            }
            // Discard all goods on the chosen field, then plow 1 new field.
            player.farm[*clear_field].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            crate::engine::plow(player, *plow_cell)?;
        }
        (
            CardFreeActionKind::DiscardStackedVegetableForFood { min_stack, food },
            CardFreeActionOp::DiscardStackedVegetableForFood { field },
        ) => {
            if *field >= FARM_CELLS {
                return Err("field index out of range".into());
            }
            match &mut player.farm[*field].tile {
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining,
                } if *remaining >= min_stack => {
                    *remaining -= 1;
                }
                _ => {
                    return Err(format!(
                        "field must have at least {min_stack} stacked vegetables"
                    ));
                }
            }
            player.supply.gain(Good::Food, food);
        }
        (
            CardFreeActionKind::ReplaceFieldGrainWithVegetable {
                grain_cost,
                vegetable_gain,
            },
            CardFreeActionOp::ReplaceFieldGrainWithVegetable { field },
        ) => {
            if *field >= FARM_CELLS {
                return Err("field index out of range".into());
            }
            match player.farm[*field].tile {
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining,
                } if remaining == grain_cost => {
                    player.farm[*field].tile = Tile::Field {
                        crop: Some(Crop::Vegetable),
                        remaining: vegetable_gain,
                    };
                }
                _ => {
                    return Err(format!(
                        "field must contain {grain_cost} grain to replace with vegetable"
                    ));
                }
            }
        }
        (
            CardFreeActionKind::BuildStablesWithoutPerson {
                wood_per_stable,
                food_per_stable,
            },
            CardFreeActionOp::BuildStablesWithoutPerson { cells },
        ) => {
            if cells.is_empty() {
                return Err("must specify at least one stable cell".into());
            }
            let mut seen = BTreeSet::new();
            for &cell in cells {
                if !seen.insert(cell) {
                    return Err("duplicate stable cell".into());
                }
                player.supply.pay(Good::Food, food_per_stable)?;
                crate::engine::build_stable_with_wood(player, cell, wood_per_stable)?;
            }
        }
        _ => {
            return Err("mismatched free-action kind and operation".into());
        }
    }

    turn_flow.record_free_action_use(player_id, card_id, frequency);
    Ok(())
}

fn op_matches_kind(op: &CardFreeActionOp, kind: &CardFreeActionKind) -> bool {
    matches!(
        (op, kind),
        (
            CardFreeActionOp::MoveCrop { .. },
            CardFreeActionKind::MoveCrop { .. }
        ) | (
            CardFreeActionOp::DiscardFieldAndPlow { .. },
            CardFreeActionKind::DiscardFieldAndPlow { .. }
        ) | (
            CardFreeActionOp::DiscardStackedVegetableForFood { .. },
            CardFreeActionKind::DiscardStackedVegetableForFood { .. }
        ) | (
            CardFreeActionOp::ReplaceFieldGrainWithVegetable { .. },
            CardFreeActionKind::ReplaceFieldGrainWithVegetable { .. }
        ) | (
            CardFreeActionOp::BuildStablesWithoutPerson { .. },
            CardFreeActionKind::BuildStablesWithoutPerson { .. }
        )
    )
}

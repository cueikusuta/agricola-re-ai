//! `V01_TRIGGER_PHASE` foundation: phase/event trigger kinds, snapshot timing,
//! actor scopes (`owner_only` / `any_player` / `other_player_only`),
//! frequency caps (`once_per_work_phase` / `once_per_harvest` / etc.), and
//! deterministic trigger matching & usage tracking.
//!
//! Covers all 15 new V01 triggers plus cross-player `after_renovation` /
//! `after_improvement` scoping defined in `docs/bga-card-effect-vocabulary.md`
//! without altering `LOG_VERSION=5` `state_hash()`.

use crate::model::{Animal, Good, House, Space};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Snapshot timing rule for evaluating trigger conditions/effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerSnapshotTiming {
    /// Capture state/values immediately before the triggering event mutates them
    /// (e.g., `after_take_from_accumulation` pre-take stock, `before_final_harvest`).
    BeforeEvent,
    /// Evaluate against live state at the exact point the phase starts
    /// (e.g., `harvest_feeding_start`).
    LiveState,
    /// Evaluate after the triggering event has finalized its state changes
    /// (e.g., `after_field_phase`, `harvest_breeding_phase`, `after_field_plowed`).
    AfterEvent,
}

/// Canonical V01 trigger points (15 new triggers + cross-player extensions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum V01TriggerKind {
    /// End of harvest field phase, before feeding (`C054, C110`).
    AfterFieldPhase,
    /// Start of harvest feeding phase (`E052, C109`).
    HarvestFeedingStart,
    /// End of harvest feeding phase (`D076`).
    HarvestFeedingEnd,
    /// After harvest breeding results are finalized (`C071, D115`).
    HarvestBreedingPhase,
    /// After Round 14 work phase, before final harvest (`D098`).
    BeforeFinalHarvest,
    /// After returning-home phase, including non-harvest rounds (`D018`).
    AfterReturningHome,
    /// End of owner's turn, with turn-event conditions (`B027, D027`).
    OnTurnEnd,
    /// Immediately before placing a worker (`C158, E062`).
    BeforeWorkerPlacement,
    /// Immediately before renovating (`D014`).
    BeforeRenovation,
    /// After renovating, supporting `any_player` / `other_player_only` (`C149, D077, E154`).
    AfterRenovation,
    /// Immediately before playing a major or minor improvement (`C075`).
    BeforeImprovement,
    /// After playing an improvement, supporting `any_player` / `other_player_only` (`C153, D163, E156`).
    AfterImprovement,
    /// After taking goods/animals from an accumulation space (`C081, C163, D140, D143, D146`).
    AfterTakeFromAccumulation,
    /// After converting goods/animals into food via a cooking improvement (`C053`).
    AfterCookingConversion,
    /// After gaining a good, with optional source exclusions (`C120, E053, E103`).
    AfterGoodGain,
    /// Before paying the food cost of an occupation (`D152, E060`).
    BeforePayOccupationCost,
    /// After plowing a field (distinct from `after_field_gained`; `E164, D104`).
    AfterFieldPlowed,
}

impl V01TriggerKind {
    /// Default snapshot timing documented in `docs/bga-card-effect-vocabulary.md`.
    pub const fn default_snapshot_timing(self) -> TriggerSnapshotTiming {
        match self {
            Self::BeforeFinalHarvest
            | Self::BeforeWorkerPlacement
            | Self::BeforeRenovation
            | Self::BeforeImprovement
            | Self::AfterTakeFromAccumulation
            | Self::BeforePayOccupationCost => TriggerSnapshotTiming::BeforeEvent,
            Self::HarvestFeedingStart => TriggerSnapshotTiming::LiveState,
            Self::AfterFieldPhase
            | Self::HarvestFeedingEnd
            | Self::HarvestBreedingPhase
            | Self::AfterReturningHome
            | Self::OnTurnEnd
            | Self::AfterRenovation
            | Self::AfterImprovement
            | Self::AfterCookingConversion
            | Self::AfterGoodGain
            | Self::AfterFieldPlowed => TriggerSnapshotTiming::AfterEvent,
        }
    }
}

/// Who may perform the triggering action relative to the card's owner.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ActorScope {
    /// Only triggers when the card owner performs the action.
    #[default]
    OwnerOnly,
    /// Triggers when any player (including the owner) performs the action.
    AnyPlayer,
    /// Triggers only when a player other than the owner performs the action.
    OtherPlayerOnly,
}

impl ActorScope {
    pub const fn matches(self, owner: usize, actor: usize) -> bool {
        match self {
            Self::OwnerOnly => owner == actor,
            Self::AnyPlayer => true,
            Self::OtherPlayerOnly => owner != actor,
        }
    }
}

/// Frequency limit for a V01 trigger effect.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TriggerFrequency {
    /// No per-window cap.
    #[default]
    Unlimited,
    /// At most once per turn.
    OncePerTurn,
    /// At most once per work phase (`B124, D093`).
    OncePerWorkPhase,
    /// At most once per round.
    OncePerRound,
    /// At most once per harvest (`C124, D133, D155, E109, E153`).
    OncePerHarvest,
    /// At most once across the entire game.
    OncePerGame,
}

/// Filter on improvement kind for `before_improvement` / `after_improvement`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ImprovementKindFilter {
    #[default]
    Any,
    MajorOnly,
    MinorOnly,
}

impl ImprovementKindFilter {
    pub const fn matches(self, is_major: bool) -> bool {
        match self {
            Self::Any => true,
            Self::MajorOnly => is_major,
            Self::MinorOnly => !is_major,
        }
    }
}

/// Provenance of a good gain for `after_good_gain` (`exclude_sources` filtering).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GainSource {
    AccumulationSpace,
    ActionSpace,
    CardEffect,
    HarvestField,
    HarvestBreeding,
    CookingConversion,
    Other,
}

/// Item converted during `after_cooking_conversion` (`C053`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookingItem {
    Good(Good),
    Animal(Animal),
}

/// Summary of events that occurred during a player's turn for `on_turn_end`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnEventSummary {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spaces_used: Vec<Space>,
    #[serde(default)]
    pub played_occupation: bool,
    #[serde(default)]
    pub played_improvement: bool,
    #[serde(default)]
    pub plowed_fields: u32,
    #[serde(default)]
    pub renovated: bool,
    #[serde(default)]
    pub baked_bread: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gained_goods: BTreeMap<Good, u32>,
}

/// Concrete payload emitted when a V01 phase/event occurs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum PhaseEvent {
    AfterFieldPhase {
        round: u8,
        harvested_grain: u32,
        harvested_vegetable: u32,
    },
    HarvestFeedingStart {
        round: u8,
        food_needed: u32,
        current_food: u32,
    },
    HarvestFeedingEnd {
        round: u8,
        begging_gained: u32,
        food_remaining: u32,
    },
    HarvestBreedingPhase {
        round: u8,
        bred_sheep: u32,
        bred_boar: u32,
        bred_cattle: u32,
    },
    BeforeFinalHarvest {
        round: u8,
    },
    AfterReturningHome {
        round: u8,
        is_harvest_round: bool,
    },
    OnTurnEnd {
        round: u8,
        summary: TurnEventSummary,
    },
    BeforeWorkerPlacement {
        round: u8,
        space: Space,
        person_index: u8,
    },
    BeforeRenovation {
        from: House,
        to: House,
    },
    AfterRenovation {
        from: House,
        to: House,
    },
    BeforeImprovement {
        is_major: bool,
        improvement_id: String,
    },
    AfterImprovement {
        is_major: bool,
        improvement_id: String,
        /// The actual cost paid for the improvement (after discounts and substitutions).
        paid_cost: BTreeMap<Good, u32>,
    },
    AfterTakeFromAccumulation {
        space: Space,
        good: Option<Good>,
        animal: Option<Animal>,
        /// Stock on the space immediately before the take (`snapshot=before_event`).
        stock_before_take: u32,
        amount_taken: u32,
    },
    AfterCookingConversion {
        converted: Vec<(CookingItem, u32)>,
        food_gained: u32,
    },
    AfterGoodGain {
        good: Good,
        amount: u32,
        source: GainSource,
    },
    BeforePayOccupationCost {
        card_id: String,
        base_food_cost: u32,
    },
    AfterFieldPlowed {
        fields_plowed: u32,
        via_card: bool,
    },
}

impl PhaseEvent {
    pub const fn kind(&self) -> V01TriggerKind {
        match self {
            Self::AfterFieldPhase { .. } => V01TriggerKind::AfterFieldPhase,
            Self::HarvestFeedingStart { .. } => V01TriggerKind::HarvestFeedingStart,
            Self::HarvestFeedingEnd { .. } => V01TriggerKind::HarvestFeedingEnd,
            Self::HarvestBreedingPhase { .. } => V01TriggerKind::HarvestBreedingPhase,
            Self::BeforeFinalHarvest { .. } => V01TriggerKind::BeforeFinalHarvest,
            Self::AfterReturningHome { .. } => V01TriggerKind::AfterReturningHome,
            Self::OnTurnEnd { .. } => V01TriggerKind::OnTurnEnd,
            Self::BeforeWorkerPlacement { .. } => V01TriggerKind::BeforeWorkerPlacement,
            Self::BeforeRenovation { .. } => V01TriggerKind::BeforeRenovation,
            Self::AfterRenovation { .. } => V01TriggerKind::AfterRenovation,
            Self::BeforeImprovement { .. } => V01TriggerKind::BeforeImprovement,
            Self::AfterImprovement { .. } => V01TriggerKind::AfterImprovement,
            Self::AfterTakeFromAccumulation { .. } => V01TriggerKind::AfterTakeFromAccumulation,
            Self::AfterCookingConversion { .. } => V01TriggerKind::AfterCookingConversion,
            Self::AfterGoodGain { .. } => V01TriggerKind::AfterGoodGain,
            Self::BeforePayOccupationCost { .. } => V01TriggerKind::BeforePayOccupationCost,
            Self::AfterFieldPlowed { .. } => V01TriggerKind::AfterFieldPlowed,
        }
    }
}

/// Optional event-specific condition attached to a `PhaseTriggerSpec`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseTriggerCondition {
    /// Required target house material for `before_renovation` / `after_renovation` (`D014`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renovation_target: Option<House>,
    /// Required improvement kind (`major_only` / `minor_only` / `any`) (`C075`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub improvement_kind: Option<ImprovementKindFilter>,
    /// Allowed improvement IDs/names (`C075`); empty means any improvement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub improvement_ids: Vec<String>,
    /// Allowed spaces (`before_worker_placement`, `after_take_from_accumulation`, `on_turn_end`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spaces: Vec<Space>,
    /// Minimum pre-take stock on the accumulation space (`C081, C163, D140, D143, D146`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_stock_before_take: Option<u32>,
    /// Required good (`after_take_from_accumulation`, `after_good_gain`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub good: Option<Good>,
    /// Required animal (`after_take_from_accumulation`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animal: Option<Animal>,
    /// Excluded gain sources for `after_good_gain` (e.g. `[HarvestBreeding]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_sources: Vec<GainSource>,
    /// Required cooking conversion items (`C053`); if non-empty, at least one must match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cooking_items: Vec<CookingItem>,
    /// If `Some(true)`, requires harvest round; if `Some(false)`, requires non-harvest round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_harvest_round: Option<bool>,
    /// If `Some(true)`, requires `via_card == false` (action-space plow only) for `after_field_plowed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_card_plow: Option<bool>,
    /// Minimum base food cost for `before_pay_occupation_cost` (`D152, E060`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_occupation_cost: Option<u32>,
    /// Required good in the paid cost for `after_improvement` (e.g., clay for D080).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_includes_good: Option<Good>,
    /// Minimum amount of `cost_includes_good` in the paid cost for `after_improvement`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_min_amount: Option<u32>,
    /// Require at least one animal bred in `harvest_breeding_phase`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_any_bred: Option<bool>,
    /// Require zero begging markers gained in `harvest_feeding_end`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_no_begging: Option<bool>,
}

impl PhaseTriggerCondition {
    /// Evaluate whether `event` satisfies every configured constraint.
    pub fn matches(&self, event: &PhaseEvent) -> bool {
        match event {
            PhaseEvent::BeforeRenovation { to, .. } | PhaseEvent::AfterRenovation { to, .. } => {
                self.renovation_target.is_none_or(|target| target == *to)
            }
            PhaseEvent::BeforeImprovement {
                is_major,
                improvement_id,
            } => {
                // `cost_includes_good` applies to `after_improvement` only: a
                // before-improvement event fires before the cost is paid, so
                // no paid cost exists to check.
                let kind_ok = self
                    .improvement_kind
                    .is_none_or(|filter| filter.matches(*is_major));
                let id_ok = self.improvement_ids.is_empty()
                    || self.improvement_ids.iter().any(|id| id == improvement_id);
                kind_ok && id_ok
            }
            PhaseEvent::AfterImprovement {
                is_major,
                improvement_id,
                paid_cost,
            } => {
                let kind_ok = self
                    .improvement_kind
                    .is_none_or(|filter| filter.matches(*is_major));
                let id_ok = self.improvement_ids.is_empty()
                    || self.improvement_ids.iter().any(|id| id == improvement_id);
                let cost_ok = self.cost_includes_good.is_none_or(|good| {
                    let min_amt = self.cost_min_amount.unwrap_or(1);
                    paid_cost.get(&good).copied().unwrap_or(0) >= min_amt
                });
                kind_ok && id_ok && cost_ok
            }
            PhaseEvent::BeforeWorkerPlacement { space, .. } => {
                self.spaces.is_empty() || self.spaces.contains(space)
            }
            PhaseEvent::AfterTakeFromAccumulation {
                space,
                good,
                animal,
                stock_before_take,
                ..
            } => {
                let space_ok = self.spaces.is_empty() || self.spaces.contains(space);
                let stock_ok = self
                    .min_stock_before_take
                    .is_none_or(|min| *stock_before_take >= min);
                let good_ok = self.good.is_none_or(|req| *good == Some(req));
                let animal_ok = self.animal.is_none_or(|req| *animal == Some(req));
                space_ok && stock_ok && good_ok && animal_ok
            }
            PhaseEvent::AfterCookingConversion { converted, .. } => {
                self.cooking_items.is_empty()
                    || converted
                        .iter()
                        .any(|(item, qty)| *qty > 0 && self.cooking_items.contains(item))
            }
            PhaseEvent::AfterGoodGain {
                good,
                amount,
                source,
            } => {
                *amount > 0
                    && self.good.is_none_or(|req| req == *good)
                    && !self.exclude_sources.contains(source)
            }
            PhaseEvent::AfterReturningHome {
                is_harvest_round, ..
            } => self
                .is_harvest_round
                .is_none_or(|req| req == *is_harvest_round),
            PhaseEvent::AfterFieldPlowed {
                fields_plowed,
                via_card,
            } => {
                *fields_plowed > 0
                    && !matches!((self.exclude_card_plow, *via_card), (Some(true), true))
            }
            PhaseEvent::BeforePayOccupationCost { base_food_cost, .. } => self
                .min_occupation_cost
                .is_none_or(|min| *base_food_cost >= min),
            PhaseEvent::HarvestBreedingPhase {
                bred_sheep,
                bred_boar,
                bred_cattle,
                ..
            } => {
                let total_bred = bred_sheep + bred_boar + bred_cattle;
                !matches!((self.require_any_bred, total_bred), (Some(true), 0))
            }
            PhaseEvent::HarvestFeedingEnd { begging_gained, .. } => {
                !matches!((self.require_no_begging, *begging_gained), (Some(true), n) if n > 0)
            }
            PhaseEvent::OnTurnEnd { summary, .. } => {
                self.spaces.is_empty()
                    || self.spaces.iter().any(|s| summary.spaces_used.contains(s))
            }
            PhaseEvent::AfterFieldPhase { .. }
            | PhaseEvent::HarvestFeedingStart { .. }
            | PhaseEvent::BeforeFinalHarvest { .. } => true,
        }
    }
}

/// Complete V01 trigger specification attached to a card effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseTriggerSpec {
    pub kind: V01TriggerKind,
    #[serde(default)]
    pub actor_scope: ActorScope,
    #[serde(default)]
    pub frequency: TriggerFrequency,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_timing: Option<TriggerSnapshotTiming>,
    #[serde(default)]
    pub condition: PhaseTriggerCondition,
}

impl PhaseTriggerSpec {
    pub fn new(kind: V01TriggerKind) -> Self {
        Self {
            kind,
            actor_scope: ActorScope::OwnerOnly,
            frequency: TriggerFrequency::Unlimited,
            snapshot_timing: None,
            condition: PhaseTriggerCondition::default(),
        }
    }

    pub const fn effective_snapshot_timing(&self) -> TriggerSnapshotTiming {
        match self.snapshot_timing {
            Some(timing) => timing,
            None => self.kind.default_snapshot_timing(),
        }
    }

    pub fn matches_event(&self, owner: usize, actor: usize, event: &PhaseEvent) -> bool {
        self.kind == event.kind()
            && self.actor_scope.matches(owner, actor)
            && self.condition.matches(event)
    }
}

/// Unique identifier for a specific triggered effect instance owned by a player.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TriggerUseKey {
    pub owner: usize,
    pub card_id: String,
    pub effect_index: usize,
}

impl TriggerUseKey {
    pub fn new(owner: usize, card_id: impl Into<String>, effect_index: usize) -> Self {
        Self {
            owner,
            card_id: card_id.into(),
            effect_index,
        }
    }
}

/// Deterministic ledger tracking V01 frequency limits across turn, work phase,
/// round, harvest, and game windows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerUseLedger {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used_this_turn: BTreeSet<TriggerUseKey>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used_this_work_phase: BTreeSet<TriggerUseKey>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used_this_round: BTreeSet<TriggerUseKey>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used_this_harvest: BTreeSet<TriggerUseKey>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used_this_game: BTreeSet<TriggerUseKey>,
}

impl TriggerUseLedger {
    pub fn is_empty(&self) -> bool {
        self.used_this_turn.is_empty()
            && self.used_this_work_phase.is_empty()
            && self.used_this_round.is_empty()
            && self.used_this_harvest.is_empty()
            && self.used_this_game.is_empty()
    }

    pub fn can_fire(&self, key: &TriggerUseKey, frequency: TriggerFrequency) -> bool {
        match frequency {
            TriggerFrequency::Unlimited => true,
            TriggerFrequency::OncePerTurn => !self.used_this_turn.contains(key),
            TriggerFrequency::OncePerWorkPhase => !self.used_this_work_phase.contains(key),
            TriggerFrequency::OncePerRound => !self.used_this_round.contains(key),
            TriggerFrequency::OncePerHarvest => !self.used_this_harvest.contains(key),
            TriggerFrequency::OncePerGame => !self.used_this_game.contains(key),
        }
    }

    /// Record a trigger firing. Returns `true` if allowed and newly recorded.
    pub fn record_fire(&mut self, key: TriggerUseKey, frequency: TriggerFrequency) -> bool {
        if !self.can_fire(&key, frequency) {
            return false;
        }
        match frequency {
            TriggerFrequency::Unlimited => true,
            TriggerFrequency::OncePerTurn => self.used_this_turn.insert(key),
            TriggerFrequency::OncePerWorkPhase => self.used_this_work_phase.insert(key),
            TriggerFrequency::OncePerRound => self.used_this_round.insert(key),
            TriggerFrequency::OncePerHarvest => self.used_this_harvest.insert(key),
            TriggerFrequency::OncePerGame => self.used_this_game.insert(key),
        }
    }

    pub fn reset_turn(&mut self) {
        self.used_this_turn.clear();
    }

    pub fn reset_work_phase(&mut self) {
        self.used_this_turn.clear();
        self.used_this_work_phase.clear();
    }

    pub fn reset_round(&mut self) {
        self.used_this_turn.clear();
        self.used_this_work_phase.clear();
        self.used_this_round.clear();
    }

    pub fn reset_harvest(&mut self) {
        self.used_this_harvest.clear();
    }
}

/// Candidate registered effect evaluated against a `PhaseEvent`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisteredPhaseTrigger {
    pub key: TriggerUseKey,
    pub play_order: usize,
    pub spec: PhaseTriggerSpec,
}

/// Match and order all eligible triggers for `event` performed by `actor`.
///
/// Ordering follows official Agricola clockwise seat order starting from `actor`,
/// then `play_order` (and `effect_index` as tie-breaker) within each seat.
pub fn collect_matching_triggers<'a>(
    player_count: usize,
    actor: usize,
    event: &PhaseEvent,
    candidates: &'a [RegisteredPhaseTrigger],
    ledger: &TriggerUseLedger,
) -> Vec<&'a RegisteredPhaseTrigger> {
    let mut matched: Vec<&'a RegisteredPhaseTrigger> = candidates
        .iter()
        .filter(|cand| {
            cand.spec.matches_event(cand.key.owner, actor, event)
                && ledger.can_fire(&cand.key, cand.spec.frequency)
        })
        .collect();

    matched.sort_by_key(|cand| {
        let seat_offset = if player_count == 0 {
            cand.key.owner
        } else {
            (cand.key.owner + player_count - (actor % player_count)) % player_count
        };
        (
            seat_offset,
            cand.play_order,
            cand.key.effect_index,
            cand.key.card_id.as_str(),
        )
    });
    matched
}

/// Emit an `AfterImprovement` V01 trigger event for a played/built improvement.
/// This function creates the event with the paid cost and can be extended to
/// dispatch to registered triggers in the future.
pub fn emit_after_improvement_event(
    improvement: crate::model::Improvement,
    is_major: bool,
    paid_cost: &BTreeMap<Good, u32>,
) {
    let improvement_id = match is_major {
        true => format!("{:?}", improvement).to_lowercase(),
        false => "minor_improvement".to_string(), // Minor improvements use card ID
    };
    let event = PhaseEvent::AfterImprovement {
        is_major,
        improvement_id,
        paid_cost: paid_cost.clone(),
    };
    // For now, we just create the event. In the future, this will collect and
    // execute matching triggers via `collect_matching_triggers`.
    // The event is also logged for debugging/testing purposes.
    // tracing::debug!(?event, "AfterImprovement trigger event emitted");
    let _ = event; // suppress unused warning
}

/// Helper to create an `AfterImprovement` event for minor improvements played from hand.
pub fn emit_after_minor_improvement_event(card_id: &str, paid_cost: &BTreeMap<Good, u32>) {
    let event = PhaseEvent::AfterImprovement {
        is_major: false,
        improvement_id: card_id.to_string(),
        paid_cost: paid_cost.clone(),
    };
    // tracing::debug!(?event, "AfterImprovement (minor) trigger event emitted");
    let _ = event; // suppress unused warning
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Good;

    /// Issue #2586: the cross-player `after_renovation` trigger vocabulary —
    /// kind, actor scopes, target condition, and default snapshot timing.
    #[test]
    fn after_renovation_spec_matches_kind_scope_and_target() {
        let mut spec = PhaseTriggerSpec::new(V01TriggerKind::AfterRenovation);
        // Default scope is OwnerOnly: only the renovator's own card fires.
        assert_eq!(spec.actor_scope, ActorScope::OwnerOnly);
        // Default snapshot timing for AfterRenovation is AfterEvent.
        assert_eq!(
            spec.effective_snapshot_timing(),
            TriggerSnapshotTiming::AfterEvent
        );

        let wood_to_stone = PhaseEvent::AfterRenovation {
            from: House::Wood,
            to: House::Stone,
        };
        let clay_to_stone = PhaseEvent::AfterRenovation {
            from: House::Clay,
            to: House::Stone,
        };
        let wood_to_clay = PhaseEvent::AfterRenovation {
            from: House::Wood,
            to: House::Clay,
        };

        // OwnerOnly: the owner's own renovation fires, others' do not.
        assert!(spec.matches_event(0, 0, &wood_to_stone));
        assert!(!spec.matches_event(0, 1, &wood_to_stone));

        // OtherPlayerOnly (cross-player `after_renovation`, e.g. C149/C153):
        // only another player's renovation fires.
        spec.actor_scope = ActorScope::OtherPlayerOnly;
        assert!(spec.matches_event(0, 1, &wood_to_stone));
        assert!(!spec.matches_event(0, 0, &wood_to_stone));

        // AnyPlayer covers both.
        spec.actor_scope = ActorScope::AnyPlayer;
        assert!(spec.matches_event(0, 0, &wood_to_stone));
        assert!(spec.matches_event(0, 1, &wood_to_stone));

        // renovation_target condition filters on the `to` house (D014-style).
        spec.condition.renovation_target = Some(House::Stone);
        assert!(spec.matches_event(0, 1, &wood_to_stone));
        assert!(spec.matches_event(0, 1, &clay_to_stone));
        assert!(!spec.matches_event(0, 1, &wood_to_clay));

        // A different trigger kind never matches an AfterRenovation event.
        let before = PhaseEvent::BeforeRenovation {
            from: House::Wood,
            to: House::Stone,
        };
        assert!(!spec.matches_event(0, 1, &before));
    }

    /// Issue #2586: frequency caps track AfterRenovation firings through the
    /// ledger, and `collect_matching_triggers` orders eligible owners
    /// clockwise from the acting player.
    #[test]
    fn after_renovation_ledger_and_clockwise_collection() {
        let owner_a = 0usize;
        let owner_b = 2usize;
        // Cross-player reactions (the C149/C153 shape): OtherPlayerOnly
        // scope, so the owners fire when the ACTOR (seat 1) renovates.
        let mut spec_c149 = PhaseTriggerSpec::new(V01TriggerKind::AfterRenovation);
        spec_c149.actor_scope = ActorScope::OtherPlayerOnly;
        let mut spec_c153 = PhaseTriggerSpec::new(V01TriggerKind::AfterRenovation);
        spec_c153.actor_scope = ActorScope::OtherPlayerOnly;
        let candidates = vec![
            RegisteredPhaseTrigger {
                key: TriggerUseKey::new(owner_a, "C149", 0),
                play_order: 0,
                spec: spec_c149,
            },
            RegisteredPhaseTrigger {
                key: TriggerUseKey::new(owner_b, "C153", 0),
                play_order: 1,
                spec: spec_c153,
            },
        ];
        let event = PhaseEvent::AfterRenovation {
            from: House::Clay,
            to: House::Stone,
        };
        let ledger = TriggerUseLedger::default();

        // Actor 1 renovates: owners fire in clockwise seat order 2 -> 0
        // (3-player table, actor 1).
        let matched = collect_matching_triggers(3, 1, &event, &candidates, &ledger);
        assert_eq!(matched.len(), 2);
        assert_eq!(matched[0].key.owner, 2);
        assert_eq!(matched[1].key.owner, 0);

        // A OncePerWorkPhase cap blocks the second firing of the same key.
        let mut capped = candidates.clone();
        capped[0].spec.frequency = TriggerFrequency::OncePerWorkPhase;
        let mut ledger = TriggerUseLedger::default();
        assert!(ledger.record_fire(capped[0].key.clone(), TriggerFrequency::OncePerWorkPhase));
        let matched = collect_matching_triggers(3, 1, &event, &capped, &ledger);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].key.owner, 2, "capped owner A no longer matches");
    }

    #[test]
    fn after_improvement_event_includes_paid_cost() {
        let mut paid_cost = BTreeMap::new();
        paid_cost.insert(Good::Clay, 3);
        paid_cost.insert(Good::Wood, 2);
        let event = PhaseEvent::AfterImprovement {
            is_major: true,
            improvement_id: "clay_oven".to_string(),
            paid_cost: paid_cost.clone(),
        };
        assert_eq!(event.kind(), V01TriggerKind::AfterImprovement);
        match event {
            PhaseEvent::AfterImprovement { paid_cost, .. } => {
                assert_eq!(paid_cost.get(&Good::Clay), Some(&3));
                assert_eq!(paid_cost.get(&Good::Wood), Some(&2));
            }
            _ => panic!("wrong event type"),
        }
    }

    #[test]
    fn after_improvement_cost_condition_matches_clay_ge_2() {
        let mut paid_cost = BTreeMap::new();
        paid_cost.insert(Good::Clay, 3);
        let event = PhaseEvent::AfterImprovement {
            is_major: true,
            improvement_id: "clay_oven".to_string(),
            paid_cost,
        };
        let mut spec = PhaseTriggerSpec::new(V01TriggerKind::AfterImprovement);
        spec.condition.cost_includes_good = Some(Good::Clay);
        spec.condition.cost_min_amount = Some(2);
        assert!(spec.matches_event(0, 0, &event));
    }

    #[test]
    fn after_improvement_cost_condition_does_not_match_clay_lt_2() {
        let mut paid_cost = BTreeMap::new();
        paid_cost.insert(Good::Clay, 1);
        let event = PhaseEvent::AfterImprovement {
            is_major: true,
            improvement_id: "fireplace_2".to_string(),
            paid_cost,
        };
        let mut spec = PhaseTriggerSpec::new(V01TriggerKind::AfterImprovement);
        spec.condition.cost_includes_good = Some(Good::Clay);
        spec.condition.cost_min_amount = Some(2);
        assert!(!spec.matches_event(0, 0, &event));
    }

    #[test]
    fn after_improvement_cost_condition_matches_no_clay_condition() {
        let mut paid_cost = BTreeMap::new();
        paid_cost.insert(Good::Wood, 5);
        let event = PhaseEvent::AfterImprovement {
            is_major: true,
            improvement_id: "joinery".to_string(),
            paid_cost,
        };
        let spec = PhaseTriggerSpec::new(V01TriggerKind::AfterImprovement);
        // No cost condition -> matches any improvement
        assert!(spec.matches_event(0, 0, &event));
    }
}

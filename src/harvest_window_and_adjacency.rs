//! Shared engine foundation primitives for Issue #871:
//! 1. Harvest decision window & "discard down to N" supply primitive (for D129 and
//!    future harvest-phase optional decision cards).
//! 2. Main-board action-space geometry & adjacency queries (for D165 Pig Stalker,
//!    C145 Forest Critic, and other board-adjacency card effects).
//!
//! This module is intentionally decoupled from `PublicStateHashMaterialV5` and
//! `PlayerHashMaterialV5` so existing `LOG_VERSION=5` state hashes and MCTS digests
//! remain unchanged.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Good, Player, PublicState, Space, Supply, FARM_CELLS};
use crate::pending::{Continuation, PendingDecision, PendingKind};

// ============================================================================
// Part 1: Harvest Decision Window & Discard-Down-To-N Primitive
// ============================================================================

/// Sub-stage inside a Harvest phase where an optional card decision window may open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestSubStage {
    FieldPhase,
    /// Field income is complete. Feeding has not begun.
    FieldPhaseAfterFields,
    FeedingPhaseBeforeFeed,
    FeedingPhaseAfterFeed,
    BreedingPhase,
    /// Owner purchases settle before D099 is quoted, including newly bought clay.
    PostHarvestPurchase,
    EndOfHarvest,
}

/// Specification for discarding a resource down to at most `keep_max` units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscardDownToSpec {
    pub good: Good,
    pub keep_max: u32,
}

impl DiscardDownToSpec {
    /// Returns how many units of `self.good` would be discarded from `supply`.
    pub fn discard_amount(&self, supply: &Supply) -> u32 {
        supply.get(self.good).saturating_sub(self.keep_max)
    }
}

/// Computes the exact per-good discard amounts without mutating `supply`.
pub fn preview_discard_down_to(
    supply: &Supply,
    specs: &[DiscardDownToSpec],
) -> BTreeMap<Good, u32> {
    let mut plan = BTreeMap::new();
    for spec in specs {
        let amt = spec.discard_amount(supply);
        if amt > 0 {
            let entry = plan.entry(spec.good).or_insert(0);
            if amt > *entry {
                *entry = amt;
            }
        }
    }
    plan
}

/// Atomically discards resources down to each `DiscardDownToSpec::keep_max` cap.
/// Never underflows and returns the exact amount discarded per `Good`.
pub fn apply_discard_down_to(
    supply: &mut Supply,
    specs: &[DiscardDownToSpec],
) -> BTreeMap<Good, u32> {
    let plan = preview_discard_down_to(supply, specs);
    for (&good, &amt) in &plan {
        let current = supply.get(good);
        supply.set(good, current.saturating_sub(amt));
    }
    plan
}

/// Follow-up action granted when a player accepts a harvest decision offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestFollowUpAction {
    MajorOrMinorImprovement,
    Renovation,
    BuildRoom,
    BuildStables,
    Sow,
    Custom(String),
    /// A single resource-for-point exchange from the owner's played card.
    BonusPointExchange,
    FinalBonusPointExchange,
    AssetValuePurchase,
}

/// An individual harvest-phase decision offer queued for a player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestDecisionOffer {
    pub offer_id: String,
    pub card_id: String,
    pub player: usize,
    pub stage: HarvestSubStage,
    #[serde(default)]
    pub discard_down_to: Vec<DiscardDownToSpec>,
    #[serde(default)]
    pub follow_up: Option<HarvestFollowUpAction>,
    pub optional: bool,
}

/// Player choice when resolving a `HarvestDecisionOffer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestDecisionChoice {
    Decline,
    Accept,
}

/// Continuation metadata needed to resume the Harvest phase after a follow-up action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestResumePoint {
    pub round: u8,
    pub stage: HarvestSubStage,
    pub next_player: usize,
    pub pending_follow_up: Option<HarvestFollowUpAction>,
}

/// Structured outcome produced when resolving the head offer of a `HarvestDecisionWindow`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestDecisionResolution {
    pub offer_id: String,
    pub card_id: String,
    pub player: usize,
    pub accepted: bool,
    pub discarded: BTreeMap<Good, u32>,
    pub resume_point: HarvestResumePoint,
}

/// FIFO queue managing harvest-phase decision windows and suspend/resume state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestDecisionWindow {
    offers: Vec<HarvestDecisionOffer>,
}

impl HarvestDecisionWindow {
    pub fn new() -> Self {
        Self { offers: Vec::new() }
    }

    pub fn enqueue(&mut self, offer: HarvestDecisionOffer) {
        self.offers.push(offer);
    }

    pub fn is_empty(&self) -> bool {
        self.offers.is_empty()
    }

    pub fn len(&self) -> usize {
        self.offers.len()
    }

    pub fn peek_next(&self) -> Option<&HarvestDecisionOffer> {
        self.offers.first()
    }

    /// Resolves the next queued harvest offer against `player_supply`.
    ///
    /// - Rejects `Decline` if the offer is mandatory (`optional == false`).
    /// - On `Accept`, applies any `discard_down_to` rules atomically and attaches
    ///   `offer.follow_up` to `HarvestResumePoint::pending_follow_up`.
    /// - On `Decline`, leaves `player_supply` untouched and clears `pending_follow_up`.
    pub fn resolve_next(
        &mut self,
        choice: HarvestDecisionChoice,
        player_supply: &mut Supply,
        round: u8,
        player_count: usize,
    ) -> Result<HarvestDecisionResolution, String> {
        let Some(head) = self.offers.first() else {
            return Err("no pending harvest decision offer".to_string());
        };
        if choice == HarvestDecisionChoice::Decline && !head.optional {
            return Err(format!(
                "harvest decision offer '{}' ({}) is mandatory and cannot be declined",
                head.offer_id, head.card_id
            ));
        }

        let offer = self.offers.remove(0);
        let accepted = choice == HarvestDecisionChoice::Accept;
        let discarded = if accepted {
            apply_discard_down_to(player_supply, &offer.discard_down_to)
        } else {
            BTreeMap::new()
        };
        let next_player = if player_count == 0 {
            0
        } else {
            (offer.player + 1) % player_count
        };
        let resume_point = HarvestResumePoint {
            round,
            stage: offer.stage,
            next_player,
            pending_follow_up: if accepted { offer.follow_up } else { None },
        };

        Ok(HarvestDecisionResolution {
            offer_id: offer.offer_id,
            card_id: offer.card_id,
            player: offer.player,
            accepted,
            discarded,
            resume_point,
        })
    }
}

/// Queued harvest decision offer with optional exclusive-OR follow-up choices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedHarvestOffer {
    pub offer: HarvestDecisionOffer,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow_up_choices: Vec<HarvestFollowUpAction>,
}

/// Boxed payload for `PendingKind::HarvestDecisionWindow` to keep `PendingKind`
/// and `card_events::EffectResult` compact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestDecisionWindowPayload {
    pub offer: HarvestDecisionOffer,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow_up_choices: Vec<HarvestFollowUpAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub valid_room_sites: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub valid_stable_sites: Vec<usize>,
    /// C071: legal (field, crop) plantings offered to the owner at offer time.
    /// `sites` in the resolution addresses this list by cell+crop, so a stale
    /// decision can never plant something the offer did not contain.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub valid_sow_plantings: Vec<crate::engine::Plant>,
}

/// Resumable continuation stored inside `Continuation::HarvestWindow(Box<...>)`
/// when a harvest decision window pauses `Game` mid-harvest (Issue #871).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestWindowContinuation {
    pub round: u8,
    pub paused_stage: HarvestSubStage,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remaining_offers: Vec<QueuedHarvestOffer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feeding: Vec<crate::harvest::FeedingPlan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breeding: Vec<crate::breeding::BreedingPlan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub c063_field_cell: Vec<Option<usize>>,
    #[serde(default)]
    pub next_decision_id: u64,
}

/// Sorts queued harvest offers deterministically by clockwise seat distance from
/// `start_player`, then `stage`, then `card_id`, then `offer_id`.
pub fn sort_queued_harvest_offers(
    offers: &mut [QueuedHarvestOffer],
    start_player: usize,
    num_players: usize,
) {
    let count = num_players.max(1);
    let anchor = start_player % count;
    offers.sort_by(|a, b| {
        let seat_a = (a.offer.player % count + count - anchor) % count;
        let seat_b = (b.offer.player % count + count - anchor) % count;
        a.offer
            .stage
            .cmp(&b.offer.stage)
            .then_with(|| seat_a.cmp(&seat_b))
            .then_with(|| a.offer.card_id.cmp(&b.offer.card_id))
            .then_with(|| a.offer.offer_id.cmp(&b.offer.offer_id))
    });
}

fn offers_follow_up(queued: &QueuedHarvestOffer, action: &HarvestFollowUpAction) -> bool {
    queued.follow_up_choices.contains(action) || queued.offer.follow_up.as_ref() == Some(action)
}

/// Builds a `PendingDecision` for the head offer of a harvest decision window.
pub fn build_harvest_window_pending_decision(
    game: &crate::model::Game,
    queued: &QueuedHarvestOffer,
    cont: HarvestWindowContinuation,
    decision_id: u64,
) -> PendingDecision {
    let player = &game.public.players[queued.offer.player];
    if queued.offer.follow_up == Some(HarvestFollowUpAction::AssetValuePurchase) {
        let options = crate::harvest::asset_value_choices(&player.supply);
        let payload = serde_json::json!({
            "type":"asset_value_purchase",
            "options": options.iter().map(|item| serde_json::json!({
                "good": item.good(), "food": item.food_cost(),
            })).collect::<Vec<_>>(),
        });
        let mut decision = PendingDecision::new(
            decision_id,
            queued.offer.player,
            PendingKind::Custom {
                source_card: "B082".into(),
                payload,
            },
            game.state_hash(),
            serde_json::Value::Null,
        );
        decision.continuation = Continuation::HarvestWindow(Box::new(cont));
        return decision;
    }
    if queued.offer.follow_up == Some(HarvestFollowUpAction::FinalBonusPointExchange) {
        let maximum =
            crate::harvest::final_bonus_exchange_rule(&game.card_set, &queued.offer.card_id)
                .map_or(0, |rule| {
                    crate::bonus_scoring_ops::max_affordable_harvest_exchanges(player, rule)
                });
        let mut pending = PendingDecision::new(
            decision_id,
            queued.offer.player,
            PendingKind::FinalHarvestBonus {
                card_id: queued.offer.card_id.clone(),
                maximum,
            },
            game.state_hash(),
            serde_json::Value::Null,
        );
        pending.continuation = Continuation::HarvestWindow(Box::new(cont));
        return pending;
    }
    let valid_room_sites = if offers_follow_up(queued, &HarvestFollowUpAction::BuildRoom) {
        crate::engine::room_build_candidates(player)
    } else {
        Vec::new()
    };
    let valid_stable_sites = if offers_follow_up(queued, &HarvestFollowUpAction::BuildStables) {
        (0..FARM_CELLS)
            .filter(|&i| crate::engine::stable_site_available(player, i))
            .collect()
    } else {
        Vec::new()
    };
    let valid_sow_plantings = if offers_follow_up(queued, &HarvestFollowUpAction::Sow) {
        match queued.offer.card_id.as_str() {
            "C071" => crate::cards::per_card_generated::c071::sow_options(player),
            "D115" => crate::cards::per_card_generated::d115::sow_options(player),
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };
    PendingDecision {
        id: decision_id,
        player: queued.offer.player,
        kind: PendingKind::HarvestDecisionWindow(Box::new(HarvestDecisionWindowPayload {
            offer: queued.offer.clone(),
            follow_up_choices: queued.follow_up_choices.clone(),
            valid_room_sites,
            valid_stable_sites,
            valid_sow_plantings,
        })),
        state_hash_before: game.state_hash(),
        context: serde_json::json!({
            "type": "harvest_decision_window",
            "stage": queued.offer.stage,
            "card_id": queued.offer.card_id,
            "offer_id": queued.offer.offer_id,
        }),
        continuation: Continuation::HarvestWindow(Box::new(cont)),
    }
}

/// Atomically applies a `PendingResolution::HarvestDecisionWindow` to `player`.
#[allow(clippy::too_many_arguments)]
pub fn apply_harvest_window_resolution(
    player: &mut Player,
    offer: &HarvestDecisionOffer,
    follow_up_choices: &[HarvestFollowUpAction],
    choice: HarvestDecisionChoice,
    chosen_follow_up: Option<&HarvestFollowUpAction>,
    sites: &[usize],
    round: u8,
    player_count: usize,
) -> Result<HarvestDecisionResolution, String> {
    let next_player = if player_count == 0 {
        0
    } else {
        (offer.player + 1) % player_count
    };
    if choice == HarvestDecisionChoice::Decline {
        if !offer.optional {
            return Err(format!(
                "harvest decision offer '{}' ({}) is mandatory and cannot be declined",
                offer.offer_id, offer.card_id
            ));
        }
        if chosen_follow_up.is_some() || !sites.is_empty() {
            return Err("declined harvest decision cannot specify a follow-up or sites".into());
        }
        return Ok(HarvestDecisionResolution {
            offer_id: offer.offer_id.clone(),
            card_id: offer.card_id.clone(),
            player: offer.player,
            accepted: false,
            discarded: BTreeMap::new(),
            resume_point: HarvestResumePoint {
                round,
                stage: offer.stage,
                next_player,
                pending_follow_up: None,
            },
        });
    }

    let effective_follow_up: Option<HarvestFollowUpAction> = if !follow_up_choices.is_empty() {
        let Some(chosen) = chosen_follow_up else {
            return Err("accepted harvest decision must choose one follow-up action".into());
        };
        if !follow_up_choices.contains(chosen) {
            return Err("chosen harvest follow-up action was not offered".into());
        }
        Some(chosen.clone())
    } else if let Some(chosen) = chosen_follow_up {
        if offer.follow_up.as_ref() != Some(chosen) {
            return Err("chosen harvest follow-up action does not match offer".into());
        }
        Some(chosen.clone())
    } else {
        offer.follow_up.clone()
    };

    let mut projected = player.clone();
    let discarded = apply_discard_down_to(&mut projected.supply, &offer.discard_down_to);

    match effective_follow_up.as_ref() {
        None => {
            if !sites.is_empty() {
                return Err(
                    "harvest decision without follow-up action cannot specify sites".into(),
                );
            }
        }
        Some(HarvestFollowUpAction::BuildStables) => {
            if sites.is_empty() {
                return Err("BuildStables follow-up requires at least one stable site".into());
            }
            for &site in sites {
                crate::engine::build_stable_with_wood(&mut projected, site, 2)?;
            }
        }
        Some(HarvestFollowUpAction::BuildRoom) => {
            if sites.is_empty() {
                return Err("BuildRoom follow-up requires at least one room site".into());
            }
            for &site in sites {
                if !crate::engine::can_build_room_with_reed_discount(&projected, 0) {
                    return Err("room is not affordable during harvest follow-up".into());
                }
                crate::engine::build_room_with_reed_discount(&mut projected, site, 0)?;
            }
        }
        Some(other) => {
            return Err(format!(
                "harvest follow-up action {other:?} is not yet wired for execution"
            ));
        }
    }

    *player = projected;
    Ok(HarvestDecisionResolution {
        offer_id: offer.offer_id.clone(),
        card_id: offer.card_id.clone(),
        player: offer.player,
        accepted: true,
        discarded,
        resume_point: HarvestResumePoint {
            round,
            stage: offer.stage,
            next_player,
            pending_follow_up: effective_follow_up,
        },
    })
}

// ============================================================================
// Part 2: Main-Board Action Space Geometry & Adjacency Table
// ============================================================================

/// 2D grid coordinate for an action space on the main board.
/// `col` increases left-to-right; `row` increases top-to-bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BoardCoord {
    pub col: i8,
    pub row: i8,
}

impl BoardCoord {
    pub const fn new(col: i8, row: i8) -> Self {
        Self { col, row }
    }

    pub fn is_adjacent_to(self, other: Self, axis: AdjacencyAxis) -> bool {
        let dc = (self.col - other.col).abs();
        let dr = (self.row - other.row).abs();
        match axis {
            AdjacencyAxis::LeftOrRight => dc == 1 && dr == 0,
            AdjacencyAxis::AboveOrBelow => dc == 0 && dr == 1,
            AdjacencyAxis::Orthogonal => dc + dr == 1,
        }
    }
}

/// Adjacency direction filter for board-geometry card effects.
///
/// Separating `LeftOrRight` and `AboveOrBelow` lets cards with conflicting
/// printings (such as D165 Pig Stalker's English vs Japanese text) select the
/// exact spec-resolved axis without changing engine geometry code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjacencyAxis {
    LeftOrRight,
    AboveOrBelow,
    Orthogonal,
}

/// Canonical coordinates for each stage slot of the 14 round cards on the
/// Agricola Revised Edition 2016 main board.
const ROUND_CARD_SLOTS: [BoardCoord; 14] = [
    // Stage 1 (Rounds 1-4)
    BoardCoord::new(3, 0),
    BoardCoord::new(3, 1),
    BoardCoord::new(3, 2),
    BoardCoord::new(3, 3),
    // Stage 2 (Rounds 5-7)
    BoardCoord::new(4, 0),
    BoardCoord::new(4, 1),
    BoardCoord::new(4, 2),
    // Stage 3 (Rounds 8-9)
    BoardCoord::new(5, 0),
    BoardCoord::new(5, 1),
    // Stage 4 (Rounds 10-11)
    BoardCoord::new(6, 0),
    BoardCoord::new(6, 1),
    // Stage 5 (Rounds 12-13)
    BoardCoord::new(7, 0),
    BoardCoord::new(7, 1),
    // Stage 6 (Round 14)
    BoardCoord::new(8, 0),
];

/// Mapping from `Space` to main-board `BoardCoord`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardLayout {
    coords: BTreeMap<Space, BoardCoord>,
}

impl BoardLayout {
    /// Builds a custom layout from an explicit coordinate map.
    pub fn from_coords(coords: BTreeMap<Space, BoardCoord>) -> Self {
        Self { coords }
    }

    /// Builds the standard Agricola Revised Edition 2016 main-board layout for
    /// `player_count` (2, 3, or 4) and the currently revealed round spaces in
    /// reveal order (index 0 = Round 1 .. index 13 = Round 14).
    pub fn revised_2016(player_count: usize, revealed_round_spaces: &[Space]) -> Self {
        let mut coords = BTreeMap::new();

        // 3p / 4p side board (left of base board)
        if player_count == 3 {
            coords.insert(Space::Copse, BoardCoord::new(0, 0));
            coords.insert(Space::ResourceMarket, BoardCoord::new(0, 1));
            coords.insert(Space::ExtraLessons, BoardCoord::new(0, 2));
            coords.insert(Space::Grove, BoardCoord::new(0, 3));
        } else if player_count >= 4 {
            coords.insert(Space::ExtraLessons, BoardCoord::new(-1, 0));
            coords.insert(Space::AnimalMarket, BoardCoord::new(-1, 1));
            coords.insert(Space::ModestFamilyGrowth, BoardCoord::new(-1, 2));
            coords.insert(Space::TravelingPlayers, BoardCoord::new(-1, 3));

            coords.insert(Space::Copse, BoardCoord::new(0, 0));
            coords.insert(Space::Grove, BoardCoord::new(0, 1));
            coords.insert(Space::Hollow, BoardCoord::new(0, 2));
            coords.insert(Space::ResourceMarket, BoardCoord::new(0, 3));
        }

        // Base action board — left column (col 1)
        coords.insert(Space::FarmExpansion, BoardCoord::new(1, 0));
        coords.insert(Space::MeetingPlace, BoardCoord::new(1, 1));
        coords.insert(Space::GrainSeeds, BoardCoord::new(1, 2));
        coords.insert(Space::Farmland, BoardCoord::new(1, 3));

        // Base action board — right column (col 2)
        coords.insert(Space::Lessons, BoardCoord::new(2, 0));
        coords.insert(Space::DayLaborer, BoardCoord::new(2, 1));
        coords.insert(Space::Forest, BoardCoord::new(2, 2));
        coords.insert(Space::ClayPit, BoardCoord::new(2, 3));
        coords.insert(Space::ReedBank, BoardCoord::new(2, 4));
        coords.insert(Space::Fishing, BoardCoord::new(2, 5));

        // Revealed round cards (cols 3..=8)
        for (idx, &space) in revealed_round_spaces.iter().enumerate() {
            if let Some(&slot) = ROUND_CARD_SLOTS.get(idx) {
                coords.insert(space, slot);
            }
        }

        Self { coords }
    }

    pub fn coord_of(&self, space: Space) -> Option<BoardCoord> {
        self.coords.get(&space).copied()
    }

    /// Returns all spaces adjacent to `space` along `axis` in deterministic `Space` order.
    pub fn adjacent_spaces(&self, space: Space, axis: AdjacencyAxis) -> Vec<Space> {
        let Some(origin) = self.coord_of(space) else {
            return Vec::new();
        };
        let mut out: Vec<Space> = self
            .coords
            .iter()
            .filter_map(|(&other_space, &coord)| {
                if other_space != space && origin.is_adjacent_to(coord, axis) {
                    Some(other_space)
                } else {
                    None
                }
            })
            .collect();
        out.sort();
        out
    }

    /// Returns `true` if `player` occupies at least one space adjacent to `target` along `axis`.
    pub fn owner_occupies_adjacent_space(
        &self,
        public: &PublicState,
        player: usize,
        target: Space,
        axis: AdjacencyAxis,
    ) -> bool {
        self.adjacent_spaces(target, axis)
            .into_iter()
            .any(|adj| is_space_occupied_by(public, adj, player))
    }

    /// Returns `true` if any player occupies at least one space adjacent to `target` along `axis`.
    pub fn any_adjacent_space_occupied(
        &self,
        public: &PublicState,
        target: Space,
        axis: AdjacencyAxis,
    ) -> bool {
        self.adjacent_spaces(target, axis)
            .into_iter()
            .any(|adj| is_space_occupied_by_any(public, adj))
    }

    /// Predicate helper for D165 Pig Stalker: returns `true` when `used_space` is
    /// an animal accumulation space and `owner` occupies a space immediately adjacent
    /// to `used_space` along the configured `axis`.
    pub fn d165_pig_stalker_triggers(
        &self,
        public: &PublicState,
        owner: usize,
        used_space: Space,
        axis: AdjacencyAxis,
    ) -> bool {
        is_animal_accumulation_space(used_space)
            && self.owner_occupies_adjacent_space(public, owner, used_space, axis)
    }
}

/// Returns `true` for main-board animal accumulation spaces.
///
/// Only the three accumulation markets count: `Space::AnimalMarket` is the
/// additional-space purchase action (pay 1 food, take 1 chosen animal), not
/// an accumulation space, so D165 must not trigger when it is used.
pub fn is_animal_accumulation_space(space: Space) -> bool {
    matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    )
}

/// Returns `true` if `player` currently occupies `space` in `public`.
pub fn is_space_occupied_by(public: &PublicState, space: Space, player: usize) -> bool {
    public
        .used_by_player
        .get(player)
        .map(|spaces| spaces.contains(&space))
        .unwrap_or(false)
        || public.space_occupant_owner.get(&space) == Some(&player)
}

/// Returns `true` if any player currently occupies `space` in `public`.
pub fn is_space_occupied_by_any(public: &PublicState, space: Space) -> bool {
    public.used.contains(&space) || public.space_occupant_owner.contains_key(&space)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn discard_down_to_caps_resources_without_underflow() {
        let mut supply = Supply {
            wood: 5,
            clay: 1,
            food: 7,
            ..Supply::default()
        };
        let specs = [
            DiscardDownToSpec {
                good: Good::Wood,
                keep_max: 2,
            },
            DiscardDownToSpec {
                good: Good::Clay,
                keep_max: 3,
            },
            DiscardDownToSpec {
                good: Good::Food,
                keep_max: 0,
            },
        ];

        let preview = preview_discard_down_to(&supply, &specs);
        assert_eq!(preview.get(&Good::Wood), Some(&3));
        assert_eq!(preview.get(&Good::Clay), None);
        assert_eq!(preview.get(&Good::Food), Some(&7));

        let discarded = apply_discard_down_to(&mut supply, &specs);
        assert_eq!(discarded, preview);
        assert_eq!(supply.wood, 2);
        assert_eq!(supply.clay, 1);
        assert_eq!(supply.food, 0);
    }

    #[test]
    fn harvest_decision_window_accept_and_decline_semantics() {
        let mut window = HarvestDecisionWindow::new();
        window.enqueue(HarvestDecisionOffer {
            offer_id: "d129-r4".to_string(),
            card_id: "D129".to_string(),
            player: 0,
            stage: HarvestSubStage::FeedingPhaseAfterFeed,
            discard_down_to: vec![DiscardDownToSpec {
                good: Good::Food,
                keep_max: 0,
            }],
            follow_up: Some(HarvestFollowUpAction::MajorOrMinorImprovement),
            optional: true,
        });
        window.enqueue(HarvestDecisionOffer {
            offer_id: "mandatory-check".to_string(),
            card_id: "TEST_MANDATORY".to_string(),
            player: 1,
            stage: HarvestSubStage::EndOfHarvest,
            discard_down_to: vec![],
            follow_up: None,
            optional: false,
        });

        let mut p0_supply = Supply {
            food: 4,
            wood: 2,
            ..Supply::default()
        };
        let res = window
            .resolve_next(HarvestDecisionChoice::Accept, &mut p0_supply, 4, 2)
            .expect("accept should succeed");
        assert!(res.accepted);
        assert_eq!(res.discarded.get(&Good::Food), Some(&4));
        assert_eq!(p0_supply.food, 0);
        assert_eq!(p0_supply.wood, 2);
        assert_eq!(
            res.resume_point.pending_follow_up,
            Some(HarvestFollowUpAction::MajorOrMinorImprovement)
        );
        assert_eq!(res.resume_point.next_player, 1);

        let mut p1_supply = Supply::default();
        let err = window
            .resolve_next(HarvestDecisionChoice::Decline, &mut p1_supply, 4, 2)
            .expect_err("mandatory offer cannot be declined");
        assert!(err.contains("mandatory"));
        assert_eq!(window.len(), 1);
    }

    #[test]
    fn board_layout_distinguishes_left_right_and_above_below_adjacency() {
        let revealed = [
            Space::Fencing,
            Space::GrainUtilization,
            Space::SheepMarket,
            Space::MajorImprovement,
            Space::FamilyGrowthWithRoom,
            Space::HouseRedevelopment,
            Space::WesternQuarry,
            Space::PigMarket,
        ];
        let layout = BoardLayout::revised_2016(2, &revealed);

        // SheepMarket is at (3, 2): left is Forest (2, 2), right is WesternQuarry (4, 2),
        // above is GrainUtilization (3, 1), below is MajorImprovement (3, 3).
        let lr = layout.adjacent_spaces(Space::SheepMarket, AdjacencyAxis::LeftOrRight);
        assert_eq!(lr, vec![Space::Forest, Space::WesternQuarry]);

        let ab = layout.adjacent_spaces(Space::SheepMarket, AdjacencyAxis::AboveOrBelow);
        assert_eq!(ab, vec![Space::MajorImprovement, Space::GrainUtilization]);

        let mut game = Game::new(Config {
            players: 2,
            seed: 42,
            ..Config::default()
        });
        game.public.used.insert(Space::Forest);
        game.public.space_occupant_owner.insert(Space::Forest, 0);
        if game.public.used_by_player.len() < 2 {
            game.public.used_by_player.resize_with(2, Default::default);
        }
        game.public.used_by_player[0].insert(Space::Forest);

        assert!(layout.d165_pig_stalker_triggers(
            &game.public,
            0,
            Space::SheepMarket,
            AdjacencyAxis::LeftOrRight
        ));
        assert!(!layout.d165_pig_stalker_triggers(
            &game.public,
            0,
            Space::SheepMarket,
            AdjacencyAxis::AboveOrBelow
        ));
        assert!(!layout.d165_pig_stalker_triggers(
            &game.public,
            1,
            Space::SheepMarket,
            AdjacencyAxis::LeftOrRight
        ));
        // Non-animal space must not trigger D165
        assert!(!layout.d165_pig_stalker_triggers(
            &game.public,
            0,
            Space::ClayPit,
            AdjacencyAxis::Orthogonal
        ));
        // AnimalMarket is a purchase action, not an accumulation space: it
        // must never trigger D165 even when a vertical neighbour is occupied.
        assert!(!is_animal_accumulation_space(Space::AnimalMarket));
        assert!(is_animal_accumulation_space(Space::SheepMarket));
        assert!(is_animal_accumulation_space(Space::PigMarket));
        assert!(is_animal_accumulation_space(Space::CattleMarket));
    }

    #[test]
    fn harvest_window_and_layout_serde_round_trip() {
        let mut window = HarvestDecisionWindow::new();
        window.enqueue(HarvestDecisionOffer {
            offer_id: "offer-1".to_string(),
            card_id: "D129".to_string(),
            player: 0,
            stage: HarvestSubStage::FeedingPhaseAfterFeed,
            discard_down_to: vec![DiscardDownToSpec {
                good: Good::Grain,
                keep_max: 1,
            }],
            follow_up: Some(HarvestFollowUpAction::Renovation),
            optional: true,
        });
        let json = serde_json::to_string(&window).expect("serialize window");
        let parsed: HarvestDecisionWindow = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, window);

        let layout = BoardLayout::revised_2016(4, &[Space::SheepMarket, Space::PigMarket]);
        let ljson = serde_json::to_string(&layout).expect("serialize layout");
        let lparsed: BoardLayout = serde_json::from_str(&ljson).expect("deserialize layout");
        assert_eq!(lparsed, layout);
    }

    fn advance_to_final_worker_of_round(game: &mut crate::model::Game, target_round: u8) {
        use crate::engine::{Action, Detail};
        use crate::pending::Transition;
        const SIMPLE_SPACES: [Space; 6] = [
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
        ];
        loop {
            let placed: u8 = game.public.workers_placed.iter().sum();
            let quota: u8 = game.public.work_quota.iter().sum();
            if game.public.round == target_round && placed + 1 == quota {
                break;
            }
            for p in &mut game.public.players {
                if p.supply.food < 10 {
                    p.supply.food = 10;
                }
            }
            let available = game.available_spaces();
            let space = SIMPLE_SPACES
                .iter()
                .copied()
                .find(|s| available.contains(s))
                .expect("at least one simple space available");
            let transition = game
                .apply_with_decisions(Action {
                    space,
                    detail: Detail::None,
                })
                .expect("simple work action");
            assert_eq!(transition, Transition::Completed);
        }
    }

    fn finish_final_worker_of_round(game: &mut crate::model::Game) -> crate::pending::Transition {
        use crate::engine::{Action, Detail};
        const SIMPLE_SPACES: [Space; 6] = [
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
        ];
        let available = game.available_spaces();
        let space = SIMPLE_SPACES
            .iter()
            .copied()
            .find(|s| available.contains(s))
            .expect("simple space for final worker");
        game.apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .expect("final worker applies")
    }

    fn d129_like_offer(player: usize) -> QueuedHarvestOffer {
        QueuedHarvestOffer {
            offer: HarvestDecisionOffer {
                offer_id: "d129-r4".to_string(),
                card_id: "D129".to_string(),
                player,
                stage: HarvestSubStage::FieldPhase,
                discard_down_to: vec![DiscardDownToSpec {
                    good: Good::Wood,
                    keep_max: 5,
                }],
                follow_up: None,
                optional: true,
            },
            follow_up_choices: vec![
                HarvestFollowUpAction::BuildStables,
                HarvestFollowUpAction::BuildRoom,
            ],
        }
    }

    fn carded_two_player_game(seed: u64) -> crate::model::Game {
        use crate::cards::{verified_basic_card_set, CardKind};
        let set = verified_basic_card_set(2).expect("verified basic card set");
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .take(14)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .take(14)
            .map(|c| c.id.clone())
            .collect();
        let mut hands = vec![Vec::new(), Vec::new()];
        for i in 0..7 {
            hands[0].push(minors[i].clone());
            hands[0].push(occs[i].clone());
            hands[1].push(minors[7 + i].clone());
            hands[1].push(occs[7 + i].clone());
        }
        crate::model::Game::with_cards_and_hands(
            Config {
                players: 2,
                seed,
                ..Config::default()
            },
            set,
            hands,
        )
        .expect("game with verified basic card set")
    }

    #[test]
    fn harvest_window_pauses_before_start_round_and_resumes_build_stables() {
        use crate::pending::{PendingResolution, Transition};

        let mut game = carded_two_player_game(42);
        advance_to_final_worker_of_round(&mut game, 4);

        game.public.players[0].supply.set(Good::Wood, 8);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game.enqueue_harvest_offer(d129_like_offer(0));

        let transition = finish_final_worker_of_round(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));
        assert_eq!(game.public.round, 4);
        assert!(game.pending().is_some());

        // Save/restore round-trip while paused preserves state_hash and pending decision.
        let paused_hash = game.state_hash();
        let saved = serde_json::to_string(&game).expect("serialize paused game");
        let mut restored: crate::model::Game =
            serde_json::from_str(&saved).expect("deserialize paused game");
        assert_eq!(restored.state_hash(), paused_hash);

        let stable_site = match &restored.pending().expect("pending").kind {
            PendingKind::HarvestDecisionWindow(payload) => {
                assert_eq!(payload.offer.card_id, "D129");
                assert_eq!(payload.follow_up_choices.len(), 2);
                payload.valid_stable_sites[0]
            }
            other => panic!("expected HarvestDecisionWindow, got {other:?}"),
        };

        let resumed = restored
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Accept,
                chosen_follow_up: Some(HarvestFollowUpAction::BuildStables),
                sites: vec![stable_site],
            })
            .expect("resolve harvest decision");
        assert_eq!(resumed, Transition::Completed);
        assert!(restored.pending().is_none());
        assert_eq!(restored.public.round, 5);
        // 8 wood -> discarded down to 5 -> paid 2 wood for 1 stable = 3 wood left.
        assert_eq!(restored.public.players[0].supply.get(Good::Wood), 3);
        assert_eq!(restored.public.players[0].supply.get(Good::Clay), 1);
        assert!(restored.public.players[0].farm[stable_site].stable);
    }

    #[test]
    fn harvest_window_accept_build_room_at_normal_cost_with_exact_5_wood() {
        use crate::pending::{PendingResolution, Transition};

        let mut game = crate::model::Game::new(Config {
            players: 2,
            seed: 43,
            ..Config::default()
        });
        advance_to_final_worker_of_round(&mut game, 4);

        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game.enqueue_harvest_offer(d129_like_offer(0));

        let transition = finish_final_worker_of_round(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));

        let wood_at_pause = game.public.players[0].supply.get(Good::Wood);
        let reed_at_pause = game.public.players[0].supply.get(Good::Reed);
        assert_eq!(wood_at_pause, 5);
        assert!(reed_at_pause >= 2);

        let room_site = match &game.pending().expect("pending").kind {
            PendingKind::HarvestDecisionWindow(payload) => payload.valid_room_sites[0],
            other => panic!("expected HarvestDecisionWindow, got {other:?}"),
        };

        let resumed = game
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Accept,
                chosen_follow_up: Some(HarvestFollowUpAction::BuildRoom),
                sites: vec![room_site],
            })
            .expect("build room in harvest window");
        assert_eq!(resumed, Transition::Completed);
        assert_eq!(game.public.round, 5);
        // Exact 5 wood -> 0 discarded -> 5 wood + 2 reed paid for 1 wood room.
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Reed),
            reed_at_pause - 2
        );
        assert_eq!(game.public.players[0].rooms(), 3);
    }

    #[test]
    fn harvest_window_decline_and_unaffordable_rollback() {
        use crate::pending::{PendingResolution, Transition};

        let mut game = crate::model::Game::new(Config {
            players: 2,
            seed: 44,
            ..Config::default()
        });
        advance_to_final_worker_of_round(&mut game, 4);

        game.public.players[0].supply.set(Good::Wood, 8);
        game.public.players[0].supply.set(Good::Reed, 0);
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game.enqueue_harvest_offer(d129_like_offer(0));

        let transition = finish_final_worker_of_round(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));

        let room_site = match &game.pending().expect("pending").kind {
            PendingKind::HarvestDecisionWindow(payload) => payload.valid_room_sites[0],
            other => panic!("expected HarvestDecisionWindow, got {other:?}"),
        };

        // Unaffordable BuildRoom (0 reed) rolls back atomically and keeps pending intact.
        let err = game
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Accept,
                chosen_follow_up: Some(HarvestFollowUpAction::BuildRoom),
                sites: vec![room_site],
            })
            .expect_err("unaffordable room build must fail");
        assert!(err.contains("affordable") || err.contains("reed"));
        assert!(game.pending().is_some());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 8);

        // Declining leaves wood at 8 and advances cleanly to round 5.
        let resumed = game
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Decline,
                chosen_follow_up: None,
                sites: Vec::new(),
            })
            .expect("decline harvest decision");
        assert_eq!(resumed, Transition::Completed);
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 8);
    }

    #[test]
    fn harvest_window_round_14_finishes_game_and_empty_queue_preserves_v5_hash() {
        use crate::pending::{PendingResolution, Transition};

        let baseline = crate::model::Game::new(Config {
            players: 2,
            seed: 45,
            ..Config::default()
        });
        let baseline_json = serde_json::to_string(&baseline).expect("serialize");
        assert!(!baseline_json.contains("queued_harvest_offers"));

        let mut game = baseline.clone();
        assert_eq!(game.state_hash(), baseline.state_hash());

        advance_to_final_worker_of_round(&mut game, 14);
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game.enqueue_harvest_offer(d129_like_offer(0));

        let transition = finish_final_worker_of_round(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(!game.public.finished);

        let resumed = game
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Decline,
                chosen_follow_up: None,
                sites: Vec::new(),
            })
            .expect("resolve round 14 harvest window");
        assert_eq!(resumed, Transition::Completed);
        assert!(game.public.finished);
        assert_eq!(game.public.round, 14);
    }
}

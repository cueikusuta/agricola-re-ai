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

use crate::model::{Good, PublicState, Space, Supply};

// ============================================================================
// Part 1: Harvest Decision Window & Discard-Down-To-N Primitive
// ============================================================================

/// Sub-stage inside a Harvest phase where an optional card decision window may open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestSubStage {
    FieldPhase,
    FeedingPhaseBeforeFeed,
    FeedingPhaseAfterFeed,
    BreedingPhase,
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
pub fn is_animal_accumulation_space(space: Space) -> bool {
    matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket | Space::AnimalMarket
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
}

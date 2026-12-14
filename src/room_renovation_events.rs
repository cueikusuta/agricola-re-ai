//! Shared event foundation for post-room-construction and post-renovation card triggers
//! (Issue #834).
//!
//! This module provides card-agnostic primitives that unblock cards reacting to room
//! construction and house renovation without hardcoding unverified card text:
//!
//! 1. **Pre/Post Action Snapshots** ([`RoomConstructionEvent`], [`RenovationEvent`]):
//!    detect newly built rooms (including multi-room builds and cell indices), house
//!    material transitions, total room counts, and round windows.
//! 2. **Multi-Room & Material-Scoped Cost Rules** ([`RoomConstructionCostRule`],
//!    [`RoomConstructionDiscount`]): evaluate material- and room-count-gated discounts
//!    on room construction actions.
//! 3. **Owner vs. Actor Cross-Player Dispatch** ([`EventAudience`],
//!    [`dispatch_order_from_actor`], [`collect_room_construction_triggers`],
//!    [`collect_renovation_triggers`]): route room-construction and renovation events
//!    not only to the active player, but also to other players' played triggers in
//!    clockwise table order starting from the actor.
//! 4. **Trigger Frequency & Optional Follow-up Resolution Window**
//!    ([`TriggerFrequency`], [`OptionalFollowUpKind`], [`can_accept_follow_up`],
//!    [`apply_follow_up`]): distinguish once-per-action vs. per-room-built frequencies
//!    and validate/apply optional resource exchanges, direct gains, and room-gated
//!    family growth atomically against `player.supply`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Good, House, Player, Tile};

/// Standard Agricola family member cap (maximum 5 family members).
pub const MAX_FAMILY_MEMBERS: u8 = 5;

fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

// ---------------------------------------------------------------------------
// 1. Filters, Audience, Frequency, and Event Kinds
// ---------------------------------------------------------------------------

/// Filter matching a player's house material on room construction or renovation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HouseMaterialFilter {
    Any,
    Wood,
    Clay,
    Stone,
}

impl HouseMaterialFilter {
    /// Returns `true` if `house` satisfies this material filter.
    pub fn matches(self, house: House) -> bool {
        match self {
            Self::Any => true,
            Self::Wood => house == House::Wood,
            Self::Clay => house == House::Clay,
            Self::Stone => house == House::Stone,
        }
    }
}

/// Relationship between the card owner and the player who performed the action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventAudience {
    /// Fires only when the card owner is the acting player.
    ActorOnly,
    /// Fires only when a *different* player performs the action (e.g. C144).
    OtherPlayersOnly,
    /// Fires when either the card owner or any other player performs the action (e.g. E049).
    AnyPlayer,
}

impl EventAudience {
    /// Returns `true` if a rule owned by `owner_id` reacts to an event caused by `actor_id`.
    pub fn matches(self, owner_id: usize, actor_id: usize) -> bool {
        match self {
            Self::ActorOnly => owner_id == actor_id,
            Self::OtherPlayersOnly => owner_id != actor_id,
            Self::AnyPlayer => true,
        }
    }
}

/// How many times a room-construction trigger fires when multiple rooms are built in one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerFrequency {
    /// Fires once per qualifying action regardless of how many rooms were built.
    OncePerAction,
    /// Fires once for each room built during the action.
    PerRoomBuilt,
}

impl TriggerFrequency {
    /// Compute the trigger multiplicity for an action that constructed `rooms_built` rooms.
    pub fn trigger_count(self, rooms_built: usize) -> usize {
        if rooms_built == 0 {
            return 0;
        }
        match self {
            Self::OncePerAction => 1,
            Self::PerRoomBuilt => rooms_built,
        }
    }
}

/// Which construction/renovation lifecycle event activates a trigger rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomRenovationEventKind {
    RoomConstruction,
    Renovation,
    RoomConstructionOrRenovation,
}

impl RoomRenovationEventKind {
    pub fn matches_room_construction(self) -> bool {
        matches!(
            self,
            Self::RoomConstruction | Self::RoomConstructionOrRenovation
        )
    }

    pub fn matches_renovation(self) -> bool {
        matches!(self, Self::Renovation | Self::RoomConstructionOrRenovation)
    }
}

// ---------------------------------------------------------------------------
// 2. Pre/Post Action Event Snapshots
// ---------------------------------------------------------------------------

/// Snapshot payload describing a completed room-construction action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomConstructionEvent {
    pub actor_id: usize,
    pub house_before: House,
    pub house_after: House,
    pub rooms_before: usize,
    pub rooms_after: usize,
    pub newly_built_room_cells: Vec<usize>,
    pub round: u8,
}

impl RoomConstructionEvent {
    /// Build a [`RoomConstructionEvent`] by diffing pre- and post-action player snapshots.
    ///
    /// Returns `None` if no new room was constructed (`after.rooms() <= before.rooms()`).
    pub fn from_players(before: &Player, after: &Player, round: u8) -> Option<Self> {
        let rooms_before = before.rooms();
        let rooms_after = after.rooms();
        if rooms_after <= rooms_before {
            return None;
        }
        let mut newly_built_room_cells = Vec::new();
        for (idx, cell) in after.farm.iter().enumerate() {
            let was_room = before
                .farm
                .get(idx)
                .is_some_and(|prev| matches!(prev.tile, Tile::Room));
            if !was_room && matches!(cell.tile, Tile::Room) {
                newly_built_room_cells.push(idx);
            }
        }
        Some(Self {
            actor_id: after.id,
            house_before: before.house,
            house_after: after.house,
            rooms_before,
            rooms_after,
            newly_built_room_cells,
            round,
        })
    }

    /// Number of rooms built in this action.
    pub fn rooms_built(&self) -> usize {
        self.rooms_after.saturating_sub(self.rooms_before)
    }

    /// Returns `true` when two or more rooms were built in the same action.
    pub fn built_multiple_rooms(&self) -> bool {
        self.rooms_built() >= 2
    }

    /// Returns `true` if the house material after construction matches `filter`.
    pub fn matches_material(&self, filter: HouseMaterialFilter) -> bool {
        filter.matches(self.house_after)
    }

    /// Returns `true` if at least `min_rooms_built` rooms were added in this action.
    pub fn matches_min_rooms_built(&self, min_rooms_built: usize) -> bool {
        self.rooms_built() >= min_rooms_built
    }

    /// Returns `true` if the actor's total room count after construction is at least `min_total`.
    pub fn matches_min_total_rooms(&self, min_total: usize) -> bool {
        self.rooms_after >= min_total
    }
}

/// Snapshot payload describing a completed house renovation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenovationEvent {
    pub actor_id: usize,
    pub from_house: House,
    pub to_house: House,
    pub rooms_at_renovation: usize,
    pub round: u8,
}

impl RenovationEvent {
    /// Build a [`RenovationEvent`] by diffing pre- and post-action player snapshots.
    ///
    /// Returns `None` if the player's house material did not change.
    pub fn from_players(before: &Player, after: &Player, round: u8) -> Option<Self> {
        if before.house == after.house {
            return None;
        }
        Some(Self {
            actor_id: after.id,
            from_house: before.house,
            to_house: after.house,
            rooms_at_renovation: after.rooms(),
            round,
        })
    }

    /// Returns `true` when both the source and target house materials match the filters.
    pub fn matches_transition(&self, from: HouseMaterialFilter, to: HouseMaterialFilter) -> bool {
        from.matches(self.from_house) && to.matches(self.to_house)
    }

    /// Returns `true` when the renovation occurred within `min_round..=max_round`.
    pub fn is_in_round_range(&self, min_round: u8, max_round: u8) -> bool {
        (min_round..=max_round).contains(&self.round)
    }
}

// ---------------------------------------------------------------------------
// 3. Multi-Room & Material-Scoped Room Construction Cost Rules
// ---------------------------------------------------------------------------

/// Passive rule modifying room-construction resource costs based on house material
/// and number of rooms built in a single action (e.g. multi-room cost discounts).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoomConstructionCostRule {
    pub card_id: String,
    pub material_filter: HouseMaterialFilter,
    /// Minimum number of rooms built in the same action for this rule to apply.
    pub min_rooms_in_action: usize,
    pub wood_discount: u32,
    pub clay_discount: u32,
    pub stone_discount: u32,
    pub reed_discount: u32,
    /// If `true`, discounts scale per room built; otherwise they apply once per action.
    pub per_room: bool,
}

impl RoomConstructionCostRule {
    /// Returns `true` if this rule applies to building `rooms_to_build` rooms of type `house`.
    pub fn applies_to(&self, house: House, rooms_to_build: usize) -> bool {
        rooms_to_build > 0
            && rooms_to_build >= self.min_rooms_in_action
            && self.material_filter.matches(house)
    }
}

/// Aggregated resource discounts for a room construction action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomConstructionDiscount {
    pub wood: u32,
    pub clay: u32,
    pub stone: u32,
    pub reed: u32,
}

impl RoomConstructionDiscount {
    pub fn is_zero(&self) -> bool {
        self.wood == 0 && self.clay == 0 && self.stone == 0 && self.reed == 0
    }

    /// Apply this discount to a list of `(Good, amount)` base costs using saturating subtraction.
    pub fn apply_to_cost(&self, base_cost: &[(Good, u32)]) -> Vec<(Good, u32)> {
        let mut remaining_wood = self.wood;
        let mut remaining_clay = self.clay;
        let mut remaining_stone = self.stone;
        let mut remaining_reed = self.reed;

        let mut adjusted = Vec::with_capacity(base_cost.len());
        for &(good, amount) in base_cost {
            let discounted = match good {
                Good::Wood => {
                    let used = remaining_wood.min(amount);
                    remaining_wood -= used;
                    amount - used
                }
                Good::Clay => {
                    let used = remaining_clay.min(amount);
                    remaining_clay -= used;
                    amount - used
                }
                Good::Stone => {
                    let used = remaining_stone.min(amount);
                    remaining_stone -= used;
                    amount - used
                }
                Good::Reed => {
                    let used = remaining_reed.min(amount);
                    remaining_reed -= used;
                    amount - used
                }
                _ => amount,
            };
            if discounted > 0 {
                adjusted.push((good, discounted));
            }
        }
        adjusted
    }
}

/// Register a [`RoomConstructionCostRule`] on `player` (deduplicated).
pub fn register_room_construction_cost_rule(player: &mut Player, rule: RoomConstructionCostRule) {
    if !player.room_construction_cost_rules.contains(&rule) {
        player.room_construction_cost_rules.push(rule);
    }
}

/// Compute the total [`RoomConstructionDiscount`] for `player` building `rooms_to_build` rooms
/// of material `house`.
pub fn compute_room_construction_discount(
    player: &Player,
    house: House,
    rooms_to_build: usize,
) -> RoomConstructionDiscount {
    let mut total = RoomConstructionDiscount::default();
    if rooms_to_build == 0 {
        return total;
    }
    let mult = u32::try_from(rooms_to_build).unwrap_or(u32::MAX);
    for rule in &player.room_construction_cost_rules {
        if !rule.applies_to(house, rooms_to_build) {
            continue;
        }
        let factor = if rule.per_room { mult } else { 1 };
        total.wood = total
            .wood
            .saturating_add(rule.wood_discount.saturating_mul(factor));
        total.clay = total
            .clay
            .saturating_add(rule.clay_discount.saturating_mul(factor));
        total.stone = total
            .stone
            .saturating_add(rule.stone_discount.saturating_mul(factor));
        total.reed = total
            .reed
            .saturating_add(rule.reed_discount.saturating_mul(factor));
    }
    total
}

// ---------------------------------------------------------------------------
// 4. Trigger Rules, Cross-Player Dispatch & Optional Follow-up Resolution
// ---------------------------------------------------------------------------

/// Action executed when a room-construction or renovation trigger resolves.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionalFollowUpKind {
    /// Direct resource grant to the card owner's supply (e.g. other-player room/renovation gains).
    GainResources { resources: Vec<(Good, u32)> },
    /// Optional resource exchange paid from and credited to the card owner's supply.
    OptionalExchange {
        pay: Vec<(Good, u32)>,
        gain: Vec<(Good, u32)>,
        max_times_per_trigger: u32,
    },
    /// Optional payment followed by immediate family growth (optionally requiring an empty room).
    OptionalPayAndFamilyGrowth {
        cost: Vec<(Good, u32)>,
        requires_empty_room: bool,
    },
}

/// Persistent trigger rule registered on a card owner's [`Player`] state for room
/// construction and/or house renovation events.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoomRenovationTriggerRule {
    pub card_id: String,
    pub event_kind: RoomRenovationEventKind,
    pub audience: EventAudience,
    pub frequency: TriggerFrequency,
    /// For room construction: required house material of the built room.
    /// For renovation: required target (`to_house`) material.
    pub material_filter: HouseMaterialFilter,
    /// Optional source (`from_house`) material filter for renovation events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renovation_from_filter: Option<HouseMaterialFilter>,
    /// Minimum rooms built in the triggering room-construction action (0 = no minimum).
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub min_rooms_built: usize,
    /// Minimum total rooms the actor must have after the event (0 = no minimum).
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub min_total_rooms: usize,
    /// Optional inclusive `(min_round, max_round)` window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_range: Option<(u8, u8)>,
    /// Whether the card owner may decline this follow-up decision.
    pub optional: bool,
    pub follow_up: OptionalFollowUpKind,
}

impl RoomRenovationTriggerRule {
    fn round_matches(&self, round: u8) -> bool {
        match self.round_range {
            Some((min_round, max_round)) => (min_round..=max_round).contains(&round),
            None => true,
        }
    }
}

/// Single resolved dispatch entry ready for execution or pending-decision presentation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRenovationDispatchEntry {
    pub owner_id: usize,
    pub actor_id: usize,
    pub card_id: String,
    pub trigger_count: usize,
    pub optional: bool,
    pub follow_up: OptionalFollowUpKind,
}

/// Register a [`RoomRenovationTriggerRule`] on `player` (deduplicated).
pub fn register_room_renovation_trigger(player: &mut Player, rule: RoomRenovationTriggerRule) {
    if !player.room_renovation_triggers.contains(&rule) {
        player.room_renovation_triggers.push(rule);
    }
}

/// Return player indices in clockwise table order starting from `actor_id`.
pub fn dispatch_order_from_actor(player_count: usize, actor_id: usize) -> Vec<usize> {
    if player_count == 0 || actor_id >= player_count {
        return Vec::new();
    }
    (0..player_count)
        .map(|offset| (actor_id + offset) % player_count)
        .collect()
}

/// Collect all qualifying post-room-construction trigger entries across all players,
/// ordered clockwise starting from `event.actor_id` and preserving each owner's rule order.
pub fn collect_room_construction_triggers(
    players: &[Player],
    event: &RoomConstructionEvent,
) -> Vec<RoomRenovationDispatchEntry> {
    let rooms_built = event.rooms_built();
    if rooms_built == 0 {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for owner_id in dispatch_order_from_actor(players.len(), event.actor_id) {
        let owner = &players[owner_id];
        for rule in &owner.room_renovation_triggers {
            if !rule.event_kind.matches_room_construction() {
                continue;
            }
            if !rule.audience.matches(owner.id, event.actor_id) {
                continue;
            }
            if !event.matches_material(rule.material_filter) {
                continue;
            }
            if !event.matches_min_rooms_built(rule.min_rooms_built) {
                continue;
            }
            if !event.matches_min_total_rooms(rule.min_total_rooms) {
                continue;
            }
            if !rule.round_matches(event.round) {
                continue;
            }
            let count = rule.frequency.trigger_count(rooms_built);
            if count == 0 {
                continue;
            }
            entries.push(RoomRenovationDispatchEntry {
                owner_id: owner.id,
                actor_id: event.actor_id,
                card_id: rule.card_id.clone(),
                trigger_count: count,
                optional: rule.optional,
                follow_up: rule.follow_up.clone(),
            });
        }
    }
    entries
}

/// Collect all qualifying post-renovation trigger entries across all players,
/// ordered clockwise starting from `event.actor_id` and preserving each owner's rule order.
pub fn collect_renovation_triggers(
    players: &[Player],
    event: &RenovationEvent,
) -> Vec<RoomRenovationDispatchEntry> {
    if event.from_house == event.to_house {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for owner_id in dispatch_order_from_actor(players.len(), event.actor_id) {
        let owner = &players[owner_id];
        for rule in &owner.room_renovation_triggers {
            if !rule.event_kind.matches_renovation() {
                continue;
            }
            if !rule.audience.matches(owner.id, event.actor_id) {
                continue;
            }
            let from_filter = rule
                .renovation_from_filter
                .unwrap_or(HouseMaterialFilter::Any);
            if !event.matches_transition(from_filter, rule.material_filter) {
                continue;
            }
            if event.rooms_at_renovation < rule.min_total_rooms {
                continue;
            }
            if !rule.round_matches(event.round) {
                continue;
            }
            entries.push(RoomRenovationDispatchEntry {
                owner_id: owner.id,
                actor_id: event.actor_id,
                card_id: rule.card_id.clone(),
                trigger_count: 1,
                optional: rule.optional,
                follow_up: rule.follow_up.clone(),
            });
        }
    }
    entries
}

fn aggregate_costs(items: &[(Good, u32)], times: u32) -> Result<BTreeMap<Good, u32>, String> {
    let mut totals = BTreeMap::new();
    for &(good, amount) in items {
        let scaled = amount
            .checked_mul(times)
            .ok_or_else(|| "follow-up resource quantity overflow".to_string())?;
        if scaled == 0 {
            continue;
        }
        let entry = totals.entry(good).or_insert(0u32);
        *entry = entry
            .checked_add(scaled)
            .ok_or_else(|| "follow-up resource quantity overflow".to_string())?;
    }
    Ok(totals)
}

fn player_can_pay(owner: &Player, totals: &BTreeMap<Good, u32>) -> bool {
    totals
        .iter()
        .all(|(&good, &required)| owner.supply.get(good) >= required)
}

/// Returns `true` if `owner` can legally accept `follow_up` `times` times right now.
pub fn can_accept_follow_up(owner: &Player, follow_up: &OptionalFollowUpKind, times: u32) -> bool {
    if times == 0 {
        return false;
    }
    match follow_up {
        OptionalFollowUpKind::GainResources { .. } => true,
        OptionalFollowUpKind::OptionalExchange {
            pay,
            max_times_per_trigger,
            ..
        } => {
            if times > *max_times_per_trigger {
                return false;
            }
            match aggregate_costs(pay, times) {
                Ok(totals) => player_can_pay(owner, &totals),
                Err(_) => false,
            }
        }
        OptionalFollowUpKind::OptionalPayAndFamilyGrowth {
            cost,
            requires_empty_room,
        } => {
            if times != 1 {
                return false;
            }
            if owner.family >= MAX_FAMILY_MEMBERS {
                return false;
            }
            if *requires_empty_room && owner.rooms() <= usize::from(owner.family) {
                return false;
            }
            match aggregate_costs(cost, 1) {
                Ok(totals) => player_can_pay(owner, &totals),
                Err(_) => false,
            }
        }
    }
}

/// Validate and atomically apply `follow_up` (`times` repetitions) to `owner`.
///
/// On error, `owner` is not modified.
pub fn apply_follow_up(
    owner: &mut Player,
    follow_up: &OptionalFollowUpKind,
    times: u32,
) -> Result<(), String> {
    if times == 0 {
        return Err("follow-up repetition count must be at least 1".into());
    }
    match follow_up {
        OptionalFollowUpKind::GainResources { resources } => {
            let gains = aggregate_costs(resources, times)?;
            for (good, amount) in gains {
                owner.supply.gain(good, amount);
            }
            Ok(())
        }
        OptionalFollowUpKind::OptionalExchange {
            pay,
            gain,
            max_times_per_trigger,
        } => {
            if times > *max_times_per_trigger {
                return Err(format!(
                    "exchange count {times} exceeds max_times_per_trigger {max_times_per_trigger}"
                ));
            }
            let payment = aggregate_costs(pay, times)?;
            if !player_can_pay(owner, &payment) {
                return Err("insufficient supply to pay optional exchange cost".into());
            }
            let gains = aggregate_costs(gain, times)?;
            for (good, amount) in payment {
                owner.supply.pay(good, amount)?;
            }
            for (good, amount) in gains {
                owner.supply.gain(good, amount);
            }
            Ok(())
        }
        OptionalFollowUpKind::OptionalPayAndFamilyGrowth {
            cost,
            requires_empty_room,
        } => {
            if times != 1 {
                return Err("family growth follow-up can only be applied once per trigger".into());
            }
            if owner.family >= MAX_FAMILY_MEMBERS {
                return Err("family is already at maximum size".into());
            }
            if *requires_empty_room && owner.rooms() <= usize::from(owner.family) {
                return Err("empty room required for family growth".into());
            }
            let payment = aggregate_costs(cost, 1)?;
            if !player_can_pay(owner, &payment) {
                return Err("insufficient supply to pay family growth cost".into());
            }
            for (good, amount) in payment {
                owner.supply.pay(good, amount)?;
            }
            owner.family = owner
                .family
                .checked_add(1)
                .ok_or_else(|| "family count overflow".to_string())?;
            owner.newborns = owner
                .newborns
                .checked_add(1)
                .ok_or_else(|| "newborns count overflow".to_string())?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn room_construction_snapshot_detects_single_and_multi_room_builds() {
        let before = Player::new(0, 2);
        let mut after = before.clone();
        after.farm[1].tile = Tile::Room;
        after.farm[2].tile = Tile::Room;

        let event = RoomConstructionEvent::from_players(&before, &after, 5)
            .expect("building 2 rooms must emit event");
        assert_eq!(event.actor_id, 0);
        assert_eq!(event.rooms_before, 2);
        assert_eq!(event.rooms_after, 4);
        assert_eq!(event.rooms_built(), 2);
        assert!(event.built_multiple_rooms());
        assert_eq!(event.newly_built_room_cells, vec![1, 2]);
        assert!(event.matches_material(HouseMaterialFilter::Wood));
        assert!(!event.matches_material(HouseMaterialFilter::Clay));
        assert!(event.matches_min_rooms_built(2));
        assert!(!event.matches_min_rooms_built(3));
        assert!(event.matches_min_total_rooms(4));
    }

    #[test]
    fn room_construction_snapshot_returns_none_when_no_room_built() {
        let before = Player::new(0, 2);
        let after = before.clone();
        assert!(RoomConstructionEvent::from_players(&before, &after, 3).is_none());
    }

    #[test]
    fn renovation_event_detects_house_upgrade_and_round_range() {
        let before = Player::new(1, 3);
        let mut after = before.clone();
        after.house = House::Clay;

        let event =
            RenovationEvent::from_players(&before, &after, 7).expect("renovation must emit event");
        assert_eq!(event.actor_id, 1);
        assert_eq!(event.from_house, House::Wood);
        assert_eq!(event.to_house, House::Clay);
        assert_eq!(event.rooms_at_renovation, 2);
        assert!(event.matches_transition(HouseMaterialFilter::Wood, HouseMaterialFilter::Clay));
        assert!(!event.matches_transition(HouseMaterialFilter::Clay, HouseMaterialFilter::Stone));
        assert!(event.is_in_round_range(5, 9));
        assert!(!event.is_in_round_range(8, 14));

        assert!(RenovationEvent::from_players(&before, &before, 7).is_none());
    }

    #[test]
    fn multi_room_and_material_cost_discount_rules() {
        let mut player = Player::new(0, 2);
        let rule = RoomConstructionCostRule {
            card_id: "TEST_MULTI_ROOM".into(),
            material_filter: HouseMaterialFilter::Wood,
            min_rooms_in_action: 2,
            wood_discount: 2,
            clay_discount: 0,
            stone_discount: 0,
            reed_discount: 1,
            per_room: false,
        };
        register_room_construction_cost_rule(&mut player, rule.clone());
        register_room_construction_cost_rule(&mut player, rule);
        assert_eq!(player.room_construction_cost_rules.len(), 1);

        // Single room does not qualify for min_rooms_in_action == 2.
        let one_room = compute_room_construction_discount(&player, House::Wood, 1);
        assert!(one_room.is_zero());

        // Wrong house material does not qualify.
        let clay_two = compute_room_construction_discount(&player, House::Clay, 2);
        assert!(clay_two.is_zero());

        // Building 2 wood rooms qualifies once per action.
        let wood_two = compute_room_construction_discount(&player, House::Wood, 2);
        assert_eq!(wood_two.wood, 2);
        assert_eq!(wood_two.reed, 1);
        let adjusted = wood_two.apply_to_cost(&[(Good::Wood, 10), (Good::Reed, 4)]);
        assert_eq!(adjusted, vec![(Good::Wood, 8), (Good::Reed, 3)]);
    }

    #[test]
    fn cross_player_room_construction_dispatch_respects_audience_and_clockwise_order() {
        let mut p0 = Player::new(0, 2);
        let mut p1 = Player::new(1, 2);
        let mut p2 = Player::new(2, 2);

        // Player 0 reacts to any player building a wood room.
        register_room_renovation_trigger(
            &mut p0,
            RoomRenovationTriggerRule {
                card_id: "ANY_WOOD_ROOM".into(),
                event_kind: RoomRenovationEventKind::RoomConstruction,
                audience: EventAudience::AnyPlayer,
                frequency: TriggerFrequency::OncePerAction,
                material_filter: HouseMaterialFilter::Wood,
                renovation_from_filter: None,
                min_rooms_built: 1,
                min_total_rooms: 0,
                round_range: None,
                optional: false,
                follow_up: OptionalFollowUpKind::GainResources {
                    resources: vec![(Good::Food, 1)],
                },
            },
        );
        // Player 1 (the actor) has an actor-only trigger.
        register_room_renovation_trigger(
            &mut p1,
            RoomRenovationTriggerRule {
                card_id: "ACTOR_ONLY_ROOM".into(),
                event_kind: RoomRenovationEventKind::RoomConstruction,
                audience: EventAudience::ActorOnly,
                frequency: TriggerFrequency::PerRoomBuilt,
                material_filter: HouseMaterialFilter::Any,
                renovation_from_filter: None,
                min_rooms_built: 1,
                min_total_rooms: 0,
                round_range: None,
                optional: true,
                follow_up: OptionalFollowUpKind::OptionalExchange {
                    pay: vec![(Good::Wood, 1)],
                    gain: vec![(Good::Food, 2)],
                    max_times_per_trigger: 1,
                },
            },
        );
        // Player 2 reacts only when another player builds a wood room.
        register_room_renovation_trigger(
            &mut p2,
            RoomRenovationTriggerRule {
                card_id: "OTHER_WOOD_ROOM".into(),
                event_kind: RoomRenovationEventKind::RoomConstruction,
                audience: EventAudience::OtherPlayersOnly,
                frequency: TriggerFrequency::OncePerAction,
                material_filter: HouseMaterialFilter::Wood,
                renovation_from_filter: None,
                min_rooms_built: 1,
                min_total_rooms: 0,
                round_range: None,
                optional: false,
                follow_up: OptionalFollowUpKind::GainResources {
                    resources: vec![(Good::Wood, 1)],
                },
            },
        );

        let before_p1 = p1.clone();
        p1.farm[1].tile = Tile::Room;
        p1.farm[2].tile = Tile::Room;
        let event = RoomConstructionEvent::from_players(&before_p1, &p1, 4).unwrap();

        let players = vec![p0, p1, p2];
        let entries = collect_room_construction_triggers(&players, &event);
        // Clockwise from actor 1: 1 -> 2 -> 0.
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].owner_id, 1);
        assert_eq!(entries[0].card_id, "ACTOR_ONLY_ROOM");
        assert_eq!(entries[0].trigger_count, 2);
        assert_eq!(entries[1].owner_id, 2);
        assert_eq!(entries[1].card_id, "OTHER_WOOD_ROOM");
        assert_eq!(entries[1].trigger_count, 1);
        assert_eq!(entries[2].owner_id, 0);
        assert_eq!(entries[2].card_id, "ANY_WOOD_ROOM");
        assert_eq!(entries[2].trigger_count, 1);
    }

    #[test]
    fn cross_player_renovation_dispatch_delivers_to_other_player_owner() {
        let mut p0 = Player::new(0, 2);
        let mut p1 = Player::new(1, 3);

        // Player 0 owns an other-player renovation trigger (e.g. C144 pattern).
        register_room_renovation_trigger(
            &mut p0,
            RoomRenovationTriggerRule {
                card_id: "OTHER_RENOVATION_REED".into(),
                event_kind: RoomRenovationEventKind::Renovation,
                audience: EventAudience::OtherPlayersOnly,
                frequency: TriggerFrequency::OncePerAction,
                material_filter: HouseMaterialFilter::Any,
                renovation_from_filter: None,
                min_rooms_built: 0,
                min_total_rooms: 0,
                round_range: None,
                optional: false,
                follow_up: OptionalFollowUpKind::GainResources {
                    resources: vec![(Good::Reed, 1)],
                },
            },
        );

        // When Player 0 renovates their own house, OtherPlayersOnly does NOT fire.
        let p0_before = p0.clone();
        let mut p0_after = p0.clone();
        p0_after.house = House::Clay;
        let own_event = RenovationEvent::from_players(&p0_before, &p0_after, 6).unwrap();
        let own_entries = collect_renovation_triggers(&[p0_after.clone(), p1.clone()], &own_event);
        assert!(own_entries.is_empty());

        // When Player 1 renovates, Player 0's trigger fires.
        let p1_before = p1.clone();
        p1.house = House::Clay;
        let other_event = RenovationEvent::from_players(&p1_before, &p1, 6).unwrap();
        let entries = collect_renovation_triggers(&[p0, p1], &other_event);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].owner_id, 0);
        assert_eq!(entries[0].actor_id, 1);
        assert_eq!(entries[0].card_id, "OTHER_RENOVATION_REED");
    }

    #[test]
    fn optional_exchange_and_pay_for_family_growth_validation_and_application() {
        let mut owner = Player::new(0, 2);
        owner.supply.gain(Good::Wood, 2);

        let exchange = OptionalFollowUpKind::OptionalExchange {
            pay: vec![(Good::Wood, 1)],
            gain: vec![(Good::Food, 2)],
            max_times_per_trigger: 2,
        };
        assert!(can_accept_follow_up(&owner, &exchange, 2));
        assert!(!can_accept_follow_up(&owner, &exchange, 3));
        apply_follow_up(&mut owner, &exchange, 2).unwrap();
        assert_eq!(owner.supply.get(Good::Wood), 0);
        assert_eq!(owner.supply.get(Good::Food), 6);

        // Room-required family growth fails while rooms == family (2 == 2).
        let growth = OptionalFollowUpKind::OptionalPayAndFamilyGrowth {
            cost: vec![(Good::Food, 3)],
            requires_empty_room: true,
        };
        assert!(!can_accept_follow_up(&owner, &growth, 1));
        assert!(apply_follow_up(&mut owner, &growth, 1).is_err());
        assert_eq!(owner.supply.get(Good::Food), 6);
        assert_eq!(owner.family, 2);

        // Add a 3rd room; now family growth succeeds and deducts 3 food.
        owner.farm[1].tile = Tile::Room;
        assert!(can_accept_follow_up(&owner, &growth, 1));
        apply_follow_up(&mut owner, &growth, 1).unwrap();
        assert_eq!(owner.supply.get(Good::Food), 3);
        assert_eq!(owner.family, 3);
        assert_eq!(owner.newborns, 1);
    }

    #[test]
    fn serde_round_trip_and_v5_state_hash_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();
        let baseline_player_json = serde_json::to_string(&game.public.players[0]).unwrap();
        assert!(!baseline_player_json.contains("room_construction_cost_rules"));
        assert!(!baseline_player_json.contains("room_renovation_triggers"));

        register_room_construction_cost_rule(
            &mut game.public.players[0],
            RoomConstructionCostRule {
                card_id: "TEST_COST".into(),
                material_filter: HouseMaterialFilter::Wood,
                min_rooms_in_action: 2,
                wood_discount: 1,
                clay_discount: 0,
                stone_discount: 0,
                reed_discount: 1,
                per_room: false,
            },
        );
        register_room_renovation_trigger(
            &mut game.public.players[0],
            RoomRenovationTriggerRule {
                card_id: "TEST_TRIGGER".into(),
                event_kind: RoomRenovationEventKind::RoomConstructionOrRenovation,
                audience: EventAudience::OtherPlayersOnly,
                frequency: TriggerFrequency::OncePerAction,
                material_filter: HouseMaterialFilter::Any,
                renovation_from_filter: None,
                min_rooms_built: 0,
                min_total_rooms: 0,
                round_range: Some((1, 14)),
                optional: true,
                follow_up: OptionalFollowUpKind::GainResources {
                    resources: vec![(Good::Reed, 1)],
                },
            },
        );

        assert_eq!(game.state_hash(), baseline_hash);

        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: Game = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.public.players[0].room_construction_cost_rules,
            game.public.players[0].room_construction_cost_rules
        );
        assert_eq!(
            decoded.public.players[0].room_renovation_triggers,
            game.public.players[0].room_renovation_triggers
        );
        assert_eq!(decoded.state_hash(), baseline_hash);
    }
}

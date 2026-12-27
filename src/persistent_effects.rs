//! Shared persistent / passive effect foundation primitives for Issue #837.
//!
//! Unblocks the persistent/passive card mechanics identified in Issue #837:
//! 1. **Card Play Action Restriction** (`PlayActionRestriction`, e.g. A010 Wooden Shed:
//!    playable only via a Major Improvement action).
//! 2. **Persistent Action Prohibitions** (`ActionProhibition`, e.g. A010 Wooden Shed:
//!    owner may no longer renovate).
//! 3. **Conditional & Temporary Housing Capacity + Returning-Home Expiry**
//!    (`ConditionalHousingRule`, e.g. C010 Bunk Beds: +1 capacity with exactly 4 rooms;
//!    `TemporaryHousingRule`, e.g. A127 Lodger: +1 capacity until round 9 and
//!    remove excess family member at the round-9 returning-home phase if no other
//!    housing exists).
//! 4. **Persistent Cost Waivers** (`CostWaiverRule`, e.g. C014 Straw-Thatched Roof:
//!    waive reed cost for both room building and renovation).
//! 5. **Unified Farmyard Constraint Summary** (`PersistentFarmConstraints`), surfacing
//!    the new rules alongside existing farmyard/pasture flags (E016, E033, E036).
//!
//! All state fields on [`Player`] use `#[serde(default, skip_serializing_if = "Vec::is_empty")]`
//! and are excluded from `PlayerHashMaterialV5`, preserving `LOG_VERSION=5` `state_hash`,
//! legacy save compatibility, and MCTS digest stability when no rule is active.

use serde::{Deserialize, Serialize};

use crate::model::{Good, House, Player};

fn bool_is_false(value: &bool) -> bool {
    !*value
}

// ---------------------------------------------------------------------------
// 1. Card Play Action Restriction (A010 Wooden Shed)
// ---------------------------------------------------------------------------

/// Action channel through which a card is being played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardPlayActionSource {
    /// Major Improvement action space or granted Major Improvement action.
    MajorImprovement,
    /// Minor Improvement action space or granted Minor Improvement action.
    MinorImprovement,
    /// Occupation action space or granted Occupation action.
    Occupation,
    /// Wish for Children / Family Growth + Minor Improvement follow-up.
    FamilyGrowthMinor,
    /// House Redevelopment / Farm Redevelopment improvement follow-up.
    RenovationMajorOrMinor,
    /// Meeting Place minor improvement follow-up.
    MeetingPlaceMinor,
    /// Card play granted by another card effect.
    CardGranted,
}

/// Restricts a specific card so it may only be played via one of `allowed_sources`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayActionRestriction {
    pub card_id: String,
    pub allowed_sources: Vec<CardPlayActionSource>,
}

impl PlayActionRestriction {
    /// Create a custom play-action restriction for `card_id`.
    pub fn new(card_id: impl Into<String>, allowed_sources: Vec<CardPlayActionSource>) -> Self {
        Self {
            card_id: card_id.into(),
            allowed_sources,
        }
    }

    /// Restriction for cards playable only via a Major Improvement action
    /// (e.g. A010 板張りの小屋 / Wooden Shed).
    pub fn major_improvement_only(card_id: impl Into<String>) -> Self {
        Self::new(card_id, vec![CardPlayActionSource::MajorImprovement])
    }

    /// Returns `true` if `source` is permitted by this restriction.
    pub fn allows(&self, source: CardPlayActionSource) -> bool {
        self.allowed_sources.contains(&source)
    }
}

/// Returns `true` if `card_id` may be played through `source` given `restrictions`.
///
/// Cards without any matching restriction are unrestricted (`true`). If multiple
/// restrictions target the same `card_id`, every matching restriction must allow `source`.
pub fn is_card_play_source_allowed(
    restrictions: &[PlayActionRestriction],
    card_id: &str,
    source: CardPlayActionSource,
) -> bool {
    restrictions
        .iter()
        .filter(|rule| rule.card_id == card_id)
        .all(|rule| rule.allows(source))
}

// ---------------------------------------------------------------------------
// 2. Persistent Action Prohibitions (A010 Wooden Shed: forbid_renovation)
// ---------------------------------------------------------------------------

/// Persistent prohibition blocking a core player action for the rest of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionProhibitionKind {
    /// Owner may no longer renovate their house (e.g. A010 Wooden Shed).
    ForbidRenovation,
    /// Owner may no longer build rooms.
    ForbidRoomBuilding,
    /// Owner may no longer take family growth actions.
    ForbidFamilyGrowth,
}

/// A persistent action prohibition attributed to a played card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionProhibition {
    pub source_card_id: String,
    pub kind: ActionProhibitionKind,
}

impl ActionProhibition {
    pub fn new(source_card_id: impl Into<String>, kind: ActionProhibitionKind) -> Self {
        Self {
            source_card_id: source_card_id.into(),
            kind,
        }
    }

    /// Preset constructor for A010 板張りの小屋 (Wooden Shed): forbid renovation.
    pub fn a010_forbid_renovation() -> Self {
        Self::new("A010", ActionProhibitionKind::ForbidRenovation)
    }
}

/// Register a persistent action prohibition on `player` (idempotent).
pub fn register_action_prohibition(player: &mut Player, rule: ActionProhibition) {
    if !player.action_prohibitions.contains(&rule) {
        player.action_prohibitions.push(rule);
    }
}

/// Returns `true` if `player` has an active prohibition of `kind`.
pub fn is_action_prohibited(player: &Player, kind: ActionProhibitionKind) -> bool {
    player
        .action_prohibitions
        .iter()
        .any(|rule| rule.kind == kind)
}

/// Convenience check for `ActionProhibitionKind::ForbidRenovation`.
pub fn is_renovation_forbidden(player: &Player) -> bool {
    is_action_prohibited(player, ActionProhibitionKind::ForbidRenovation)
}

// ---------------------------------------------------------------------------
// 3. Conditional & Temporary Housing Capacity + Expiry (C010, A127)
// ---------------------------------------------------------------------------

fn house_tier(house: House) -> u8 {
    match house {
        House::Wood => 0,
        House::Clay => 1,
        House::Stone => 2,
    }
}

/// Live-state condition gating a [`ConditionalHousingRule`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HousingCondition {
    /// Always active once registered.
    Always,
    /// Active when `player.rooms() >= min_rooms`.
    MinRooms(usize),
    /// Active only when `player.rooms() == exact_rooms`
    /// (e.g. C010 Bunk Beds: exactly 4 rooms -> the house holds 5 people;
    /// a fifth room already houses five, so no sixth place is granted).
    ExactRooms(usize),
    /// Active only when `player.house == house`.
    HouseType(House),
    /// Active when `player.house` is at least `min_house` (Wood < Clay < Stone).
    MinHouseTier(House),
}

impl HousingCondition {
    /// Evaluate this condition against `player`'s live board state.
    pub fn is_satisfied(&self, player: &Player) -> bool {
        match *self {
            Self::Always => true,
            Self::MinRooms(min_rooms) => player.rooms() >= min_rooms,
            Self::ExactRooms(exact_rooms) => player.rooms() == exact_rooms,
            Self::HouseType(house) => player.house == house,
            Self::MinHouseTier(min_house) => house_tier(player.house) >= house_tier(min_house),
        }
    }
}

/// Conditional housing capacity modifier evaluated dynamically against live farm state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionalHousingRule {
    pub source_card_id: String,
    pub condition: HousingCondition,
    pub extra_capacity: u8,
}

impl ConditionalHousingRule {
    pub fn new(
        source_card_id: impl Into<String>,
        condition: HousingCondition,
        extra_capacity: u8,
    ) -> Self {
        Self {
            source_card_id: source_card_id.into(),
            condition,
            extra_capacity,
        }
    }

    /// Preset constructor for C010 二段ベッド (Bunk Beds):
    /// with exactly 4 rooms, the house holds 5 people. The ledger text states
    /// the resulting capacity ("…あなたの家は5人まで住むことができる"), not an
    /// unbounded +1: at five rooms the house already fits five people, so the
    /// bonus lapses instead of creating a sixth place. This mirrors the live
    /// rule in `Player::housing_capacity` and the spec predicate
    /// `room_count {n: 4}` (exact count; `>=` is spelled `{min}` elsewhere).
    pub fn c010_bunk_beds() -> Self {
        Self::new("C010", HousingCondition::ExactRooms(4), 1)
    }
}

/// Temporary housing capacity rule active through `until_round` (inclusive),
/// with optional excess-person removal at the returning-home phase of `until_round`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryHousingRule {
    pub source_card_id: String,
    pub extra_capacity: u8,
    /// Last round during which this temporary housing counts toward capacity.
    pub until_round: u8,
    /// If `true`, expiring this rule removes excess family members beyond remaining housing.
    pub remove_excess_person_on_expiry: bool,
    /// Set to `true` once expiry has been processed at or after `until_round`.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub expired: bool,
}

impl TemporaryHousingRule {
    pub fn new(
        source_card_id: impl Into<String>,
        extra_capacity: u8,
        until_round: u8,
        remove_excess_person_on_expiry: bool,
    ) -> Self {
        Self {
            source_card_id: source_card_id.into(),
            extra_capacity,
            until_round,
            remove_excess_person_on_expiry,
            expired: false,
        }
    }

    /// Preset constructor for A127 間借り人 (Lodger):
    /// houses 1 person through round 9; at the round-9 returning-home phase,
    /// remove 1 person if no other room/housing is available.
    pub fn a127_lodger() -> Self {
        Self::new("A127", 1, 9, true)
    }

    /// Returns `true` if this temporary housing rule is active during `round`.
    pub fn is_active_in_round(&self, round: u8) -> bool {
        !self.expired && round <= self.until_round
    }
}

/// Result of processing temporary housing expiries at the end of a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryHousingExpiryOutcome {
    pub expired_card_ids: Vec<String>,
    pub family_before: u8,
    pub family_after: u8,
    pub removed_people: u8,
    pub remaining_housing_capacity: usize,
}

/// Register a conditional housing rule on `player` (idempotent).
pub fn register_conditional_housing(player: &mut Player, rule: ConditionalHousingRule) {
    if !player.conditional_housing_rules.contains(&rule) {
        player.conditional_housing_rules.push(rule);
    }
}

/// Register a temporary housing rule on `player` (idempotent).
pub fn register_temporary_housing(player: &mut Player, rule: TemporaryHousingRule) {
    if !player.temporary_housing_rules.contains(&rule) {
        player.temporary_housing_rules.push(rule);
    }
}

/// Sum of active conditional housing bonuses for `player`'s current board state.
pub fn conditional_housing_bonus(player: &Player) -> usize {
    player
        .conditional_housing_rules
        .iter()
        .filter(|rule| rule.condition.is_satisfied(player))
        .map(|rule| usize::from(rule.extra_capacity))
        .sum()
}

/// Sum of active temporary housing bonuses for `player` during `round`.
pub fn temporary_housing_bonus(player: &Player, round: u8) -> usize {
    player
        .temporary_housing_rules
        .iter()
        .filter(|rule| rule.is_active_in_round(round))
        .map(|rule| usize::from(rule.extra_capacity))
        .sum()
}

/// Total effective housing capacity for `player` during `round`, combining:
/// - physical rooms (`player.rooms()`)
/// - unconditional card housing (`player.extra_housing`)
/// - Homekeeper capacity (`player.homekeeper_extra_capacity()`)
/// - active card-housing latches (`player.card_housing_latches`)
/// - active [`ConditionalHousingRule`] bonuses
/// - active [`TemporaryHousingRule`] bonuses for `round`
pub fn effective_housing_capacity(player: &Player, round: u8) -> usize {
    player.housing_capacity()
        + conditional_housing_bonus(player)
        + temporary_housing_bonus(player, round)
}

/// Returns `true` if `player` may take a room-requiring Family Growth action in `round`.
pub fn can_grow_family_with_room(player: &Player, round: u8) -> bool {
    !is_action_prohibited(player, ActionProhibitionKind::ForbidFamilyGrowth)
        && player.family < 5
        && effective_housing_capacity(player, round) > usize::from(player.family)
}

/// Resolve expiring [`TemporaryHousingRule`]s at the returning-home phase of `ending_round`.
///
/// Any non-expired rule with `until_round <= ending_round` is marked `expired = true`.
/// If at least one newly-expired rule specifies `remove_excess_person_on_expiry`,
/// the player's family size is clamped down to the remaining housing capacity for
/// `ending_round + 1` (and `newborns` is clamped so it never exceeds `family`).
pub fn resolve_temporary_housing_expiry(
    player: &mut Player,
    ending_round: u8,
) -> TemporaryHousingExpiryOutcome {
    let family_before = player.family;
    let mut expired_card_ids = Vec::new();
    let mut should_remove_excess = false;

    for rule in &mut player.temporary_housing_rules {
        if !rule.expired && rule.until_round <= ending_round {
            rule.expired = true;
            expired_card_ids.push(rule.source_card_id.clone());
            if rule.remove_excess_person_on_expiry {
                should_remove_excess = true;
            }
        }
    }

    let next_round = ending_round.saturating_add(1);
    let remaining_housing_capacity = effective_housing_capacity(player, next_round);

    if should_remove_excess && usize::from(player.family) > remaining_housing_capacity {
        let capped = remaining_housing_capacity.min(usize::from(u8::MAX)) as u8;
        player.family = capped;
        if player.newborns > player.family {
            player.newborns = player.family;
        }
    }

    let family_after = player.family;
    let removed_people = family_before.saturating_sub(family_after);

    TemporaryHousingExpiryOutcome {
        expired_card_ids,
        family_before,
        family_after,
        removed_people,
        remaining_housing_capacity,
    }
}

// ---------------------------------------------------------------------------
// 4. Persistent Cost Waivers (C014 Straw-Thatched Roof)
// ---------------------------------------------------------------------------

/// Construction / action scope to which a [`CostWaiverRule`] applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostWaiverScope {
    /// Building a new room on the farmyard.
    RoomBuilding,
    /// Renovating the house (Wood -> Clay or Clay -> Stone).
    Renovation,
    /// Building fences.
    FenceBuilding,
    /// Building stables.
    StableBuilding,
}

/// Persistent rule waiving all cost of `good` within the listed `scopes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostWaiverRule {
    pub source_card_id: String,
    pub good: Good,
    pub scopes: Vec<CostWaiverScope>,
}

impl CostWaiverRule {
    pub fn new(
        source_card_id: impl Into<String>,
        good: Good,
        scopes: Vec<CostWaiverScope>,
    ) -> Self {
        Self {
            source_card_id: source_card_id.into(),
            good,
            scopes,
        }
    }

    /// Preset constructor for C014 わら葺き屋根 (Straw-Thatched Roof):
    /// building rooms and renovating no longer require reed.
    pub fn c014_straw_thatched_roof() -> Self {
        Self::new(
            "C014",
            Good::Reed,
            vec![CostWaiverScope::RoomBuilding, CostWaiverScope::Renovation],
        )
    }

    pub fn applies_to(&self, scope: CostWaiverScope, good: Good) -> bool {
        self.good == good && self.scopes.contains(&scope)
    }
}

/// Register a persistent cost waiver on `player` (idempotent).
pub fn register_cost_waiver(player: &mut Player, rule: CostWaiverRule) {
    if !player.cost_waivers.contains(&rule) {
        player.cost_waivers.push(rule);
    }
}

/// Returns `true` if `player` has an active waiver for `good` in `scope`.
pub fn is_cost_waived(player: &Player, scope: CostWaiverScope, good: Good) -> bool {
    player
        .cost_waivers
        .iter()
        .any(|rule| rule.applies_to(scope, good))
}

/// Apply active [`CostWaiverRule`]s to `(base_good, base_amount)` for `scope`.
pub fn apply_cost_waivers(
    player: &Player,
    scope: CostWaiverScope,
    base_good: Good,
    base_amount: u32,
) -> u32 {
    if is_cost_waived(player, scope, base_good) {
        0
    } else {
        base_amount
    }
}

/// Effective reed cost to build one room, combining persistent `RoomBuilding`
/// reed waivers (e.g. C014) with any one-action `reed_discount_per_room`.
pub fn effective_room_reed_cost(player: &Player, one_action_reed_discount: u32) -> u32 {
    effective_room_reed_cost_for_round(player, one_action_reed_discount, None)
}

/// Round-aware variant of [`effective_room_reed_cost`] (supports C128 Wooden Hut Extender:
/// wooden room costs 1 reed instead of 2).
pub fn effective_room_reed_cost_for_round(
    player: &Player,
    one_action_reed_discount: u32,
    _round: Option<u8>,
) -> u32 {
    let default_reed = if player.house == crate::model::House::Wood
        && player.played_cards.iter().any(|id| id == "C128")
    {
        1
    } else {
        2u32
    };
    let base = default_reed.saturating_sub(one_action_reed_discount);
    apply_cost_waivers(player, CostWaiverScope::RoomBuilding, Good::Reed, base)
}

/// Effective reed cost for one house renovation, combining persistent `Renovation`
/// reed waivers (e.g. C014) with accumulated `player.renovation_reed_discount` (e.g. D081).
pub fn effective_renovation_reed_cost(player: &Player) -> u32 {
    let base = 1u32.saturating_sub(player.renovation_reed_discount);
    apply_cost_waivers(player, CostWaiverScope::Renovation, Good::Reed, base)
}

// ---------------------------------------------------------------------------
// 5. Unified Persistent Farmyard Constraint Summary (Issue #837 + E016/E033/E036)
// ---------------------------------------------------------------------------

/// Consolidated read-only view of persistent farmyard/construction constraints
/// active on a player (covering both new Issue #837 rules and existing E016/E033/E036 flags).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentFarmConstraints {
    pub renovation_forbidden: bool,
    pub room_reed_waived: bool,
    pub renovation_reed_waived: bool,
    pub free_outer_edge_fences: bool,
    pub must_have_empty_stable_pasture: bool,
    pub must_have_empty_pasture: u32,
}

/// Build a [`PersistentFarmConstraints`] snapshot for `player`.
pub fn farm_constraints(player: &Player) -> PersistentFarmConstraints {
    PersistentFarmConstraints {
        renovation_forbidden: is_renovation_forbidden(player),
        room_reed_waived: is_cost_waived(player, CostWaiverScope::RoomBuilding, Good::Reed),
        renovation_reed_waived: is_cost_waived(player, CostWaiverScope::Renovation, Good::Reed),
        free_outer_edge_fences: player.free_outer_edge_fences,
        must_have_empty_stable_pasture: player.must_have_empty_stable_pasture,
        must_have_empty_pasture: player.must_have_empty_pasture,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::RenovateCost;
    use crate::engine::{
        build_room_with_reed_discount, can_build_room_with_reed_discount, can_renovate_with_cost,
        renovate_with_cost,
    };
    use crate::model::{Config, Game, Tile};

    #[test]
    fn play_action_restriction_allows_only_major_improvement_for_a010() {
        let restrictions = vec![PlayActionRestriction::major_improvement_only("A010")];
        assert!(is_card_play_source_allowed(
            &restrictions,
            "A010",
            CardPlayActionSource::MajorImprovement
        ));
        assert!(!is_card_play_source_allowed(
            &restrictions,
            "A010",
            CardPlayActionSource::MinorImprovement
        ));
        assert!(!is_card_play_source_allowed(
            &restrictions,
            "A010",
            CardPlayActionSource::FamilyGrowthMinor
        ));
        assert!(!is_card_play_source_allowed(
            &restrictions,
            "A010",
            CardPlayActionSource::MeetingPlaceMinor
        ));
        // Unlisted cards remain unrestricted.
        assert!(is_card_play_source_allowed(
            &restrictions,
            "C010",
            CardPlayActionSource::MinorImprovement
        ));
    }

    #[test]
    fn action_prohibition_forbids_renovation_in_construction() {
        let mut player = Player::new(0, 0);
        player.supply.clay = 5;
        player.supply.reed = 2;

        // Baseline: player with 2 wooden rooms, clay, and reed can renovate.
        assert!(!is_renovation_forbidden(&player));
        assert!(can_renovate_with_cost(&player, RenovateCost::Normal, None));

        // Register A010 forbid_renovation (idempotent).
        register_action_prohibition(&mut player, ActionProhibition::a010_forbid_renovation());
        register_action_prohibition(&mut player, ActionProhibition::a010_forbid_renovation());
        assert_eq!(player.action_prohibitions.len(), 1);
        assert!(is_renovation_forbidden(&player));

        // Normal, discounted, and free renovations are all blocked.
        assert!(!can_renovate_with_cost(&player, RenovateCost::Normal, None));
        assert!(!can_renovate_with_cost(
            &player,
            RenovateCost::FreeBuildingResources,
            None
        ));
        assert!(renovate_with_cost(&mut player, RenovateCost::Normal, None).is_err());
        assert_eq!(player.house, House::Wood);
    }

    #[test]
    fn conditional_housing_c010_bunk_beds_and_condition_variants() {
        let mut player = Player::new(0, 0);
        register_conditional_housing(&mut player, ConditionalHousingRule::c010_bunk_beds());
        // Idempotent registration.
        register_conditional_housing(&mut player, ConditionalHousingRule::c010_bunk_beds());
        assert_eq!(player.conditional_housing_rules.len(), 1);

        // 2 rooms -> Bunk Beds inactive (capacity = 2).
        assert_eq!(conditional_housing_bonus(&player), 0);
        assert_eq!(effective_housing_capacity(&player, 5), 2);
        assert!(!can_grow_family_with_room(&player, 5));

        // 3 rooms -> still below threshold 4 (capacity = 3).
        player.farm[1].tile = Tile::Room;
        assert_eq!(player.rooms(), 3);
        assert_eq!(conditional_housing_bonus(&player), 0);
        assert_eq!(effective_housing_capacity(&player, 5), 3);

        // 4 rooms -> Bunk Beds grants +1 (capacity = 5), allowing growth from 4 to 5.
        player.farm[2].tile = Tile::Room;
        player.family = 4;
        assert_eq!(player.rooms(), 4);
        assert_eq!(conditional_housing_bonus(&player), 1);
        assert_eq!(effective_housing_capacity(&player, 5), 5);
        assert!(can_grow_family_with_room(&player, 5));

        // Verify other HousingCondition variants.
        assert!(HousingCondition::ExactRooms(4).is_satisfied(&player));
        assert!(!HousingCondition::ExactRooms(3).is_satisfied(&player));
        assert!(HousingCondition::HouseType(House::Wood).is_satisfied(&player));
        assert!(!HousingCondition::HouseType(House::Clay).is_satisfied(&player));
        assert!(HousingCondition::MinHouseTier(House::Wood).is_satisfied(&player));
        assert!(!HousingCondition::MinHouseTier(House::Clay).is_satisfied(&player));
        assert!(HousingCondition::Always.is_satisfied(&player));

        // 5 rooms -> the C010 bonus lapses: five rooms already house five
        // people, and the card does not grant a sixth place (ledger text
        // states the capacity 5, not rooms+1). This is the room-5 boundary
        // of the C010 contract (Issue #2014, U-1 decided as exactly-4).
        player.farm[3].tile = Tile::Room;
        assert_eq!(player.rooms(), 5);
        assert_eq!(conditional_housing_bonus(&player), 0);
        assert_eq!(effective_housing_capacity(&player, 5), 5);
        assert!(!HousingCondition::ExactRooms(4).is_satisfied(&player));
    }

    #[test]
    fn temporary_housing_a127_lodger_expiry_removes_excess_person() {
        let mut player = Player::new(0, 0);
        register_temporary_housing(&mut player, TemporaryHousingRule::a127_lodger());
        register_temporary_housing(&mut player, TemporaryHousingRule::a127_lodger());
        assert_eq!(player.temporary_housing_rules.len(), 1);

        // Through round 9, 2 rooms + Lodger = capacity 3.
        assert_eq!(effective_housing_capacity(&player, 5), 3);
        assert_eq!(effective_housing_capacity(&player, 9), 3);
        assert!(can_grow_family_with_room(&player, 9));

        // Player grows to 3 family members using the Lodger space.
        player.family = 3;
        player.newborns = 1;

        // Round 8 end does not expire Lodger.
        let r8 = resolve_temporary_housing_expiry(&mut player, 8);
        assert!(r8.expired_card_ids.is_empty());
        assert_eq!(r8.removed_people, 0);
        assert_eq!(player.family, 3);

        // Round 9 returning-home phase expires Lodger and removes the unhoused person.
        let r9 = resolve_temporary_housing_expiry(&mut player, 9);
        assert_eq!(r9.expired_card_ids, vec!["A127".to_string()]);
        assert_eq!(r9.family_before, 3);
        assert_eq!(r9.family_after, 2);
        assert_eq!(r9.removed_people, 1);
        assert_eq!(r9.remaining_housing_capacity, 2);
        assert_eq!(player.family, 2);
        assert_eq!(effective_housing_capacity(&player, 10), 2);

        // Calling expiry again is idempotent.
        let r10 = resolve_temporary_housing_expiry(&mut player, 10);
        assert!(r10.expired_card_ids.is_empty());
        assert_eq!(r10.removed_people, 0);
        assert_eq!(player.family, 2);
    }

    #[test]
    fn temporary_housing_a127_keeps_person_when_other_room_exists() {
        let mut player = Player::new(0, 0);
        register_temporary_housing(&mut player, TemporaryHousingRule::a127_lodger());
        player.family = 3;
        // Player builds a 3rd room before round 9 ends.
        player.farm[1].tile = Tile::Room;
        assert_eq!(player.rooms(), 3);

        let r9 = resolve_temporary_housing_expiry(&mut player, 9);
        assert_eq!(r9.expired_card_ids, vec!["A127".to_string()]);
        assert_eq!(r9.removed_people, 0);
        assert_eq!(r9.family_after, 3);
        assert_eq!(r9.remaining_housing_capacity, 3);
        assert_eq!(player.family, 3);
    }

    #[test]
    fn cost_waiver_c014_waives_reed_for_room_building_and_renovation() {
        let mut player = Player::new(0, 0);
        player.supply.wood = 5;
        player.supply.clay = 2;
        player.supply.reed = 0;

        // Without C014, 0 reed blocks both room building and renovation.
        assert_eq!(effective_room_reed_cost(&player, 0), 2);
        assert_eq!(effective_renovation_reed_cost(&player), 1);
        assert!(!can_build_room_with_reed_discount(&player, 0));
        assert!(!can_renovate_with_cost(&player, RenovateCost::Normal, None));

        // Register C014 Straw-Thatched Roof (idempotent).
        register_cost_waiver(&mut player, CostWaiverRule::c014_straw_thatched_roof());
        register_cost_waiver(&mut player, CostWaiverRule::c014_straw_thatched_roof());
        assert_eq!(player.cost_waivers.len(), 1);
        assert_eq!(effective_room_reed_cost(&player, 0), 0);
        assert_eq!(effective_renovation_reed_cost(&player), 0);

        // Room building succeeds with 5 wood and 0 reed.
        assert!(can_build_room_with_reed_discount(&player, 0));
        build_room_with_reed_discount(&mut player, 1, 0).unwrap();
        assert_eq!(player.rooms(), 3);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.reed, 0);

        // Renovation to clay succeeds with 3 clay and 0 reed.
        player.supply.clay = 3;
        assert!(can_renovate_with_cost(&player, RenovateCost::Normal, None));
        renovate_with_cost(&mut player, RenovateCost::Normal, None).unwrap();
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.reed, 0);
    }

    #[test]
    fn farm_constraints_summary_aggregates_issue_837_and_existing_flags() {
        let mut player = Player::new(0, 0);
        register_action_prohibition(&mut player, ActionProhibition::a010_forbid_renovation());
        register_cost_waiver(&mut player, CostWaiverRule::c014_straw_thatched_roof());
        player.free_outer_edge_fences = true;
        player.must_have_empty_stable_pasture = true;
        player.must_have_empty_pasture = 1;

        let summary = farm_constraints(&player);
        assert!(summary.renovation_forbidden);
        assert!(summary.room_reed_waived);
        assert!(summary.renovation_reed_waived);
        assert!(summary.free_outer_edge_fences);
        assert!(summary.must_have_empty_stable_pasture);
        assert_eq!(summary.must_have_empty_pasture, 1);
    }

    #[test]
    fn serde_round_trip_and_v5_state_hash_stability() {
        let mut game = Game::new(Config::default());
        let baseline_hash = game.state_hash();
        let baseline_player_json = serde_json::to_string(&game.public.players[0]).unwrap();
        assert!(!baseline_player_json.contains("action_prohibitions"));
        assert!(!baseline_player_json.contains("conditional_housing_rules"));
        assert!(!baseline_player_json.contains("temporary_housing_rules"));
        assert!(!baseline_player_json.contains("cost_waivers"));

        register_action_prohibition(
            &mut game.public.players[0],
            ActionProhibition::a010_forbid_renovation(),
        );
        register_conditional_housing(
            &mut game.public.players[0],
            ConditionalHousingRule::c010_bunk_beds(),
        );
        register_temporary_housing(
            &mut game.public.players[0],
            TemporaryHousingRule::a127_lodger(),
        );
        register_cost_waiver(
            &mut game.public.players[0],
            CostWaiverRule::c014_straw_thatched_roof(),
        );

        // LOG_VERSION=5 state_hash must stay identical (excluded from PlayerHashMaterialV5).
        assert_eq!(game.state_hash(), baseline_hash);
        assert!(game.is_renovation_forbidden(0));
        assert_eq!(game.effective_housing_capacity(0), 3);

        // Full Game serde round-trip preserves all 4 rule collections.
        let encoded = serde_json::to_string(&game).unwrap();
        let decoded: Game = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.public.players[0].action_prohibitions,
            game.public.players[0].action_prohibitions
        );
        assert_eq!(
            decoded.public.players[0].conditional_housing_rules,
            game.public.players[0].conditional_housing_rules
        );
        assert_eq!(
            decoded.public.players[0].temporary_housing_rules,
            game.public.players[0].temporary_housing_rules
        );
        assert_eq!(
            decoded.public.players[0].cost_waivers,
            game.public.players[0].cost_waivers
        );
        assert_eq!(decoded.state_hash(), baseline_hash);

        // Game-level temporary housing expiry delegation.
        game.public.players[0].family = 3;
        let outcomes = game.resolve_temporary_housing_expiries(9);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].0, 0);
        assert_eq!(outcomes[0].1.removed_people, 1);
        assert_eq!(game.public.players[0].family, 2);
    }
}

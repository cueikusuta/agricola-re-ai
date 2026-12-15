//! Post-room-build and post-renovation event hook foundation primitives (#834).
//!
//! Unblocks cards triggered after room construction or house renovation by providing:
//! - General `RoomBuildEvent` and `RenovationEvent` payloads carrying multi-room counts
//!   and house material tiers (`Wood`, `Clay`, `Stone`).
//! - Explicit `TriggerCadence` (`PerAction` vs `PerRoomBuilt`) and `TriggerActorScope`
//!   (`OwnerOnly`, `OtherPlayersOnly`, `AnyPlayer`) for opponent-renovation owner dispatch.
//! - Deterministic clockwise dispatch and atomic optional-payment resolution.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// House material tier relevant to room-build and renovation triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HouseMaterial {
    Wood,
    Clay,
    Stone,
}

/// Event emitted immediately after a player builds one or more rooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomBuildEvent {
    pub actor: usize,
    pub rooms_built: u32,
    pub total_rooms_after: u32,
    pub house_material: HouseMaterial,
    pub round: u8,
}

/// Event emitted immediately after a player renovates their house.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenovationEvent {
    pub actor: usize,
    pub from_material: HouseMaterial,
    pub to_material: HouseMaterial,
    pub total_rooms: u32,
    pub round: u8,
}

/// Whether a room-build trigger fires once per build action or once per room built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerCadence {
    PerAction,
    PerRoomBuilt,
}

/// Whose room-build or renovation action activates a card owner's trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerActorScope {
    OwnerOnly,
    OtherPlayersOnly,
    AnyPlayer,
}

/// Kind of event a trigger listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomRenovationEventKind {
    RoomBuild {
        material_filter: Option<HouseMaterial>,
        cadence: TriggerCadence,
    },
    Renovation {
        to_material_filter: Option<HouseMaterial>,
    },
    RoomBuildOrRenovation {
        material_filter: Option<HouseMaterial>,
        room_cadence: TriggerCadence,
    },
}

/// Effect payload emitted when a trigger matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomRenovationEffect {
    GainGoods(Vec<(Good, u32)>),
    OptionalPaymentForGoods {
        cost: Vec<(Good, u32)>,
        reward: Vec<(Good, u32)>,
    },
    GrantExtraAction {
        action_tag: String,
    },
}

/// Registered trigger belonging to `owner` for a specific card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRenovationTriggerSpec {
    pub card_id: String,
    pub owner: usize,
    pub scope: TriggerActorScope,
    pub event_kind: RoomRenovationEventKind,
    pub effect: RoomRenovationEffect,
}

/// Resolved trigger firing queued for execution in deterministic seat order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggeredRoomRenovationGrant {
    pub card_id: String,
    pub recipient: usize,
    pub trigger_count: u32,
    pub effect: RoomRenovationEffect,
}

fn scope_matches(scope: TriggerActorScope, owner: usize, actor: usize) -> bool {
    match scope {
        TriggerActorScope::OwnerOnly => owner == actor,
        TriggerActorScope::OtherPlayersOnly => owner != actor,
        TriggerActorScope::AnyPlayer => true,
    }
}

fn clockwise_distance(from: usize, to: usize, player_count: usize) -> usize {
    if player_count == 0 {
        return to;
    }
    (to + player_count - (from % player_count)) % player_count
}

/// Dispatches all matching post-room-build triggers in clockwise order starting from `event.actor`.
pub fn dispatch_room_build_triggers(
    event: &RoomBuildEvent,
    triggers: &[RoomRenovationTriggerSpec],
    player_count: usize,
) -> Vec<TriggeredRoomRenovationGrant> {
    if event.rooms_built == 0 {
        return Vec::new();
    }
    let mut fired: Vec<(usize, usize, TriggeredRoomRenovationGrant)> = Vec::new();
    for (idx, trig) in triggers.iter().enumerate() {
        if !scope_matches(trig.scope, trig.owner, event.actor) {
            continue;
        }
        let cadence = match trig.event_kind {
            RoomRenovationEventKind::RoomBuild {
                material_filter,
                cadence,
            } => {
                if material_filter.is_some_and(|m| m != event.house_material) {
                    continue;
                }
                cadence
            }
            RoomRenovationEventKind::RoomBuildOrRenovation {
                material_filter,
                room_cadence,
            } => {
                if material_filter.is_some_and(|m| m != event.house_material) {
                    continue;
                }
                room_cadence
            }
            RoomRenovationEventKind::Renovation { .. } => continue,
        };
        let trigger_count = match cadence {
            TriggerCadence::PerAction => 1,
            TriggerCadence::PerRoomBuilt => event.rooms_built,
        };
        fired.push((
            clockwise_distance(event.actor, trig.owner, player_count),
            idx,
            TriggeredRoomRenovationGrant {
                card_id: trig.card_id.clone(),
                recipient: trig.owner,
                trigger_count,
                effect: trig.effect.clone(),
            },
        ));
    }
    fired.sort_by_key(|&(dist, idx, _)| (dist, idx));
    fired.into_iter().map(|(_, _, grant)| grant).collect()
}

/// Dispatches all matching post-renovation triggers (including opponent-renovation owner hooks)
/// in clockwise order starting from `event.actor`.
pub fn dispatch_renovation_triggers(
    event: &RenovationEvent,
    triggers: &[RoomRenovationTriggerSpec],
    player_count: usize,
) -> Vec<TriggeredRoomRenovationGrant> {
    let mut fired: Vec<(usize, usize, TriggeredRoomRenovationGrant)> = Vec::new();
    for (idx, trig) in triggers.iter().enumerate() {
        if !scope_matches(trig.scope, trig.owner, event.actor) {
            continue;
        }
        match trig.event_kind {
            RoomRenovationEventKind::Renovation { to_material_filter } => {
                if to_material_filter.is_some_and(|m| m != event.to_material) {
                    continue;
                }
            }
            RoomRenovationEventKind::RoomBuildOrRenovation {
                material_filter, ..
            } => {
                if material_filter.is_some_and(|m| m != event.to_material) {
                    continue;
                }
            }
            RoomRenovationEventKind::RoomBuild { .. } => continue,
        }
        fired.push((
            clockwise_distance(event.actor, trig.owner, player_count),
            idx,
            TriggeredRoomRenovationGrant {
                card_id: trig.card_id.clone(),
                recipient: trig.owner,
                trigger_count: 1,
                effect: trig.effect.clone(),
            },
        ));
    }
    fired.sort_by_key(|&(dist, idx, _)| (dist, idx));
    fired.into_iter().map(|(_, _, grant)| grant).collect()
}

/// Atomically resolves an optional payment trigger for `supply`.
/// If `accept` is false, does nothing and returns `Ok(false)`.
/// If `accept` is true and any cost cannot be paid, leaves `supply` unchanged and returns `Err`.
pub fn resolve_optional_trigger_payment(
    cost: &[(Good, u32)],
    reward: &[(Good, u32)],
    accept: bool,
    supply: &mut Supply,
) -> Result<bool, String> {
    if !accept {
        return Ok(false);
    }
    let mut sim = supply.clone();
    for &(good, amount) in cost {
        sim.pay(good, amount)?;
    }
    for &(good, amount) in reward {
        sim.gain(good, amount);
    }
    *supply = sim;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_room_build_distinguishes_per_action_vs_per_room_and_material() {
        let triggers = vec![
            RoomRenovationTriggerSpec {
                card_id: "PER_ROOM_CLAY".to_string(),
                owner: 0,
                scope: TriggerActorScope::OwnerOnly,
                event_kind: RoomRenovationEventKind::RoomBuild {
                    material_filter: Some(HouseMaterial::Clay),
                    cadence: TriggerCadence::PerRoomBuilt,
                },
                effect: RoomRenovationEffect::GainGoods(vec![(Good::Food, 2)]),
            },
            RoomRenovationTriggerSpec {
                card_id: "PER_ACTION_ANY".to_string(),
                owner: 0,
                scope: TriggerActorScope::OwnerOnly,
                event_kind: RoomRenovationEventKind::RoomBuild {
                    material_filter: None,
                    cadence: TriggerCadence::PerAction,
                },
                effect: RoomRenovationEffect::GrantExtraAction {
                    action_tag: "free_stable".to_string(),
                },
            },
            RoomRenovationTriggerSpec {
                card_id: "STONE_ONLY".to_string(),
                owner: 0,
                scope: TriggerActorScope::OwnerOnly,
                event_kind: RoomRenovationEventKind::RoomBuild {
                    material_filter: Some(HouseMaterial::Stone),
                    cadence: TriggerCadence::PerRoomBuilt,
                },
                effect: RoomRenovationEffect::GainGoods(vec![(Good::Grain, 1)]),
            },
        ];

        let event = RoomBuildEvent {
            actor: 0,
            rooms_built: 2,
            total_rooms_after: 4,
            house_material: HouseMaterial::Clay,
            round: 7,
        };
        let grants = dispatch_room_build_triggers(&event, &triggers, 4);
        assert_eq!(grants.len(), 2);
        assert_eq!(grants[0].card_id, "PER_ROOM_CLAY");
        assert_eq!(grants[0].trigger_count, 2);
        assert_eq!(grants[1].card_id, "PER_ACTION_ANY");
        assert_eq!(grants[1].trigger_count, 1);
    }

    #[test]
    fn opponent_renovation_dispatches_to_owners_in_clockwise_order() {
        let triggers = vec![
            RoomRenovationTriggerSpec {
                card_id: "OPP_RENO_P1".to_string(),
                owner: 1,
                scope: TriggerActorScope::OtherPlayersOnly,
                event_kind: RoomRenovationEventKind::Renovation {
                    to_material_filter: None,
                },
                effect: RoomRenovationEffect::GainGoods(vec![(Good::Food, 1)]),
            },
            RoomRenovationTriggerSpec {
                card_id: "OPP_RENO_P3".to_string(),
                owner: 3,
                scope: TriggerActorScope::OtherPlayersOnly,
                event_kind: RoomRenovationEventKind::Renovation {
                    to_material_filter: Some(HouseMaterial::Clay),
                },
                effect: RoomRenovationEffect::GainGoods(vec![(Good::Clay, 1)]),
            },
            RoomRenovationTriggerSpec {
                card_id: "SELF_ONLY_P2".to_string(),
                owner: 2,
                scope: TriggerActorScope::OwnerOnly,
                event_kind: RoomRenovationEventKind::Renovation {
                    to_material_filter: Some(HouseMaterial::Clay),
                },
                effect: RoomRenovationEffect::GainGoods(vec![(Good::Reed, 1)]),
            },
        ];

        // Actor is seat 2 in a 4-player game -> clockwise order is 2, 3, 0, 1
        let event = RenovationEvent {
            actor: 2,
            from_material: HouseMaterial::Wood,
            to_material: HouseMaterial::Clay,
            total_rooms: 3,
            round: 6,
        };
        let grants = dispatch_renovation_triggers(&event, &triggers, 4);
        let order: Vec<(&str, usize)> = grants
            .iter()
            .map(|g| (g.card_id.as_str(), g.recipient))
            .collect();
        assert_eq!(
            order,
            vec![("SELF_ONLY_P2", 2), ("OPP_RENO_P3", 3), ("OPP_RENO_P1", 1),]
        );
    }

    #[test]
    fn optional_trigger_payment_is_atomic() {
        let mut supply = Supply::default();
        supply.gain(Good::Food, 1);

        // Declining leaves supply unchanged
        assert_eq!(
            resolve_optional_trigger_payment(
                &[(Good::Food, 2)],
                &[(Good::Stone, 1)],
                false,
                &mut supply
            ),
            Ok(false)
        );
        assert_eq!(supply.get(Good::Food), 1);

        // Accepting without enough food fails atomically
        assert!(resolve_optional_trigger_payment(
            &[(Good::Food, 2)],
            &[(Good::Stone, 1)],
            true,
            &mut supply
        )
        .is_err());
        assert_eq!(supply.get(Good::Food), 1);
        assert_eq!(supply.get(Good::Stone), 0);

        // Accepting with enough food pays and grants reward
        supply.gain(Good::Food, 1);
        assert_eq!(
            resolve_optional_trigger_payment(
                &[(Good::Food, 2)],
                &[(Good::Stone, 1)],
                true,
                &mut supply
            ),
            Ok(true)
        );
        assert_eq!(supply.get(Good::Food), 0);
        assert_eq!(supply.get(Good::Stone), 1);
    }
}

//! Priority 4 Hard Unimplemented Card Cluster 2 (10 bga_checked complex cards):
//! - `A039` 礼拝所 (Chapel)
//! - `A089` 厩設計士 (Stable Planner)
//! - `A100` 後見人 (Curator)
//! - `A127` 間借り人 (Lodger)
//! - `B085` 作手 (Farm Hand)
//! - `B093` 腹心の友 (Confidant)
//! - `B096` 養樹園の指物師 (Tree Farm Joiner)
//! - `B119` 杣人 (Lumberjack)
//! - `E028` しおり (Bookmark)
//! - `E090` 肥料収集家 (Dung Collector)

use crate::card_action_space_ops::CardActionSpaceRegistry;
use crate::model::{Cell, Good, Supply, Tile};
use serde::{Deserialize, Serialize};

pub const MAX_ROUND: u8 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HardCluster2CardKind {
    A039Chapel,
    A089StablePlanner,
    A100Curator,
    A127Lodger,
    B085FarmHand,
    B093Confidant,
    B096TreeFarmJoiner,
    B119Lumberjack,
    E028Bookmark,
    E090DungCollector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum B093ActionChoice {
    SowOrBuildFences,
}

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let cur = supply.get(good);
    supply.set(good, cur.saturating_add(amount));
}

/// `A039` 礼拝所 (Chapel): registers public action space on the card and resolves
/// a non-owner visit (actor pays 1 grain to owner, actor gains 3 bonus points).
pub fn a039_register_and_visit(
    registry: &mut CardActionSpaceRegistry,
    owner_seat: usize,
    actor_seat: usize,
    owner_supply: &mut Supply,
    actor_supply: &mut Supply,
    actor_bonus_points: &mut i32,
) -> Result<(), String> {
    registry.register_a039_chapel(owner_seat);
    if actor_seat == owner_seat {
        return Err("A039 Chapel only triggers on another player's visit".to_string());
    }
    actor_supply.pay(Good::Grain, 1)?;
    add_good(owner_supply, Good::Grain, 1);
    *actor_bonus_points += 3;
    Ok(())
}

/// `A089` 厩設計士 (Stable Planner): on play, marks `current_round + 3, +6, +9`
/// (ignoring rounds > 14).
pub fn a089_target_rounds(current_round: u8) -> Vec<u8> {
    [3u8, 6, 9]
        .into_iter()
        .filter_map(|offset| current_round.checked_add(offset))
        .filter(|&r| r <= MAX_ROUND)
        .collect()
}

/// `A089` 厩設計士 (Stable Planner): at the start of a marked round, consumes the
/// marker and places 1 free stable on an eligible cell (`Empty` or `Pasture` without a stable).
pub fn a089_claim_free_stable(
    marked_rounds: &mut Vec<u8>,
    current_round: u8,
    farm: &mut [Cell; 15],
    cell_idx: usize,
) -> Result<bool, String> {
    let Some(pos) = marked_rounds.iter().position(|&r| r == current_round) else {
        return Ok(false);
    };
    let cell = farm
        .get_mut(cell_idx)
        .ok_or_else(|| "invalid farm cell index".to_string())?;
    if cell.stable || !matches!(cell.tile, Tile::Empty | Tile::Pasture { .. }) {
        return Err("cell cannot hold a new stable".to_string());
    }
    marked_rounds.remove(pos);
    cell.stable = true;
    Ok(true)
}

/// `A100` 後見人 (Curator): during returning-home phase, if at least 3 family members
/// returned from accumulation spaces, owner may pay 1 food to gain 1 bonus point.
pub fn a100_returning_home_bonus(
    persons_from_accum_spaces: u8,
    owner_supply: &mut Supply,
    owner_bonus_points: &mut i32,
) -> Result<bool, String> {
    if persons_from_accum_spaces < 3 {
        return Ok(false);
    }
    owner_supply.pay(Good::Food, 1)?;
    *owner_bonus_points += 1;
    Ok(true)
}

/// `A127` 間借り人 (Lodger): +1 person capacity through round 9; 0 afterward.
pub fn a127_effective_capacity(base_rooms: u8, current_round: u8) -> u8 {
    if current_round <= 9 {
        base_rooms.saturating_add(1)
    } else {
        base_rooms
    }
}

/// `A127` 間借り人 (Lodger): at the end of round 9, if family members exceed `base_rooms`,
/// removes 1 excess person without housing.
pub fn a127_round_9_housing_check(
    current_round: u8,
    family_members: &mut u8,
    base_rooms: u8,
) -> bool {
    if current_round == 9 && *family_members > base_rooms {
        *family_members -= 1;
        true
    } else {
        false
    }
}

/// `B085` 作手 (Farm Hand): checks whether the 3x5 farm grid contains at least one
/// 2x2 arrangement of field tiles.
pub fn b085_has_2x2_field_cluster(farm: &[Cell; 15]) -> bool {
    for row in 0..2 {
        for col in 0..4 {
            let idxs = [
                row * 5 + col,
                row * 5 + col + 1,
                (row + 1) * 5 + col,
                (row + 1) * 5 + col + 1,
            ];
            if idxs
                .iter()
                .all(|&idx| matches!(farm[idx].tile, Tile::Field { .. }))
            {
                return true;
            }
        }
    }
    false
}

/// `B085` 作手 (Farm Hand): once per game on building a stable, if a 2x2 field cluster
/// exists, grants +1 person-only capacity (0 animal capacity).
pub fn b085_trigger_once(used: &mut bool, farm: &[Cell; 15]) -> bool {
    if *used || !b085_has_2x2_field_cluster(farm) {
        return false;
    }
    *used = true;
    true
}

/// `B093` 腹心の友 (Confidant): on play, chooses 2, 3, or 4 consecutive next round spaces
/// (capped at round 14) to receive 1 food each.
pub fn b093_schedule_food(current_round: u8, chosen_count: u8) -> Result<Vec<u8>, String> {
    if !(2..=4).contains(&chosen_count) {
        return Err("B093 Confidant requires choosing 2, 3, or 4 rounds".to_string());
    }
    Ok((1..=chosen_count)
        .filter_map(|offset| current_round.checked_add(offset))
        .filter(|&r| r <= MAX_ROUND)
        .collect())
}

/// `B093` 腹心の友 (Confidant): at round start, retrieves scheduled 1 food and grants
/// a Sow or Build Fences action choice.
pub fn b093_round_start_collect(
    scheduled: &mut Vec<u8>,
    current_round: u8,
    supply: &mut Supply,
) -> Option<B093ActionChoice> {
    let pos = scheduled.iter().position(|&r| r == current_round)?;
    scheduled.remove(pos);
    add_good(supply, Good::Food, 1);
    Some(B093ActionChoice::SowOrBuildFences)
}

/// `B096` 養樹園の指物師 (Tree Farm Joiner): returns up to the next 2 odd-numbered
/// round spaces after `current_round` (within `1..=14`).
pub fn b096_next_two_odd_rounds(current_round: u8) -> Vec<u8> {
    ((current_round + 1)..=MAX_ROUND)
        .filter(|r| r % 2 == 1)
        .take(2)
        .collect()
}

/// `B096` 養樹園の指物師 (Tree Farm Joiner): at each marked odd round start, takes 1 wood
/// and grants a Minor Improvement action.
pub fn b096_round_start_collect(
    scheduled: &mut Vec<u8>,
    current_round: u8,
    supply: &mut Supply,
) -> bool {
    let Some(pos) = scheduled.iter().position(|&r| r == current_round) else {
        return false;
    };
    scheduled.remove(pos);
    add_good(supply, Good::Wood, 1);
    true
}

/// `B119` 杣人 (Lumberjack): on play, immediately gains 1 wood and schedules 1 wood
/// on each of the next `fences_built` round spaces (within `1..=14`).
pub fn b119_on_play(current_round: u8, fences_built: u8, supply: &mut Supply) -> Vec<u8> {
    add_good(supply, Good::Wood, 1);
    (1..=fences_built)
        .filter_map(|offset| current_round.checked_add(offset))
        .filter(|&r| r <= MAX_ROUND)
        .collect()
}

/// `B119` 杣人 (Lumberjack): collects 1 scheduled wood at round start.
pub fn b119_round_start_collect(
    scheduled: &mut Vec<u8>,
    current_round: u8,
    supply: &mut Supply,
) -> bool {
    let Some(pos) = scheduled.iter().position(|&r| r == current_round) else {
        return false;
    };
    scheduled.remove(pos);
    add_good(supply, Good::Wood, 1);
    true
}

/// `E028` しおり (Bookmark): on play, marks the next 3 round spaces (`+1, +2, +3`, `<= 14`).
pub fn e028_target_rounds(current_round: u8) -> Vec<u8> {
    (1u8..=3)
        .filter_map(|offset| current_round.checked_add(offset))
        .filter(|&r| r <= MAX_ROUND)
        .collect()
}

/// `E028` しおり (Bookmark): consumes marker on `current_round` and grants 1 free Occupation action.
pub fn e028_round_start_grant(scheduled: &mut Vec<u8>, current_round: u8) -> bool {
    let Some(pos) = scheduled.iter().position(|&r| r == current_round) else {
        return false;
    };
    scheduled.remove(pos);
    true
}

/// `E090` 肥料収集家 (Dung Collector): during breeding phase, if at least 2 offspring
/// were born, owner may pay 1 food to plow 1 empty farm cell.
pub fn e090_breeding_plow(
    offspring_born: u8,
    owner_supply: &mut Supply,
    farm: &mut [Cell; 15],
    cell_idx: usize,
) -> Result<bool, String> {
    if offspring_born < 2 {
        return Ok(false);
    }
    let cell = farm
        .get_mut(cell_idx)
        .ok_or_else(|| "invalid farm cell index".to_string())?;
    if !matches!(cell.tile, Tile::Empty) || cell.stable {
        return Err("target cell is not empty for plowing".to_string());
    }
    owner_supply.pay(Good::Food, 1)?;
    cell.tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    Ok(true)
}

/// Experimental definitions for explicit card sets, not the verified pool.
pub fn cluster_two_cards() -> Vec<crate::cards::CardDefinition> {
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement};
    vec![
        CardDefinition {
            use_limit: None,
            id: "A039".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3), (Good::Clay, 2)],
            points: 3,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::A039Chapel,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A089".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::A089StablePlanner,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A100".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::A100Curator,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A127".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HardCluster2Card {
                    kind: crate::hard_cluster_2_ops::HardCluster2CardKind::A127Lodger,
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B085".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::B085FarmHand,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B093".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::B093Confidant,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B096".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::B096TreeFarmJoiner,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B119".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::B119Lumberjack,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E028".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::E028Bookmark,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E090".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::E090DungCollector,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

pub(crate) fn on_play(
    player: &mut crate::model::Player,
    round: u8,
    id: &str,
    kind: HardCluster2CardKind,
) -> Result<(), String> {
    use crate::model::{RoundSpaceAction as Action, RoundSpaceGrantedAction as Grant};
    use crate::model::{RoundSpacePayload as Payload, RoundSpacePayload::Marker};
    use HardCluster2CardKind::*;
    let wood = Payload::Good {
        good: Good::Wood,
        amount: 1,
    };
    let (targets, payload, options) = match kind {
        A089StablePlanner => {
            for target in a089_target_rounds(round) {
                if player.stables_committed() >= 4 {
                    break;
                }
                player.reserve_round_space_action(
                    round,
                    target,
                    id,
                    Payload::Stable,
                    Action::BuildStable,
                )?;
            }
            return Ok(());
        }
        A127Lodger => {
            use crate::persistent_effects::TemporaryHousingRule;
            if round <= 9 {
                player
                    .temporary_housing_rules
                    .push(TemporaryHousingRule::a127_lodger());
            }
            return Ok(());
        }
        B119Lumberjack => {
            let fences = player.fences.len() as u8;
            for target in b119_on_play(round, fences, &mut player.supply) {
                player.schedule_round_space_delivery(target, id, wood);
            }
            return Ok(());
        }
        B093Confidant => (
            b093_schedule_food(round, 4)?,
            Payload::Good {
                good: Good::Food,
                amount: 1,
            },
            vec![Grant::Sow, Grant::Fence],
        ),
        B096TreeFarmJoiner => (
            b096_next_two_odd_rounds(round),
            wood,
            vec![Grant::MinorImprovement],
        ),
        E028Bookmark => (
            e028_target_rounds(round),
            Marker,
            vec![Grant::FreeOccupation],
        ),
        _ => return Ok(()),
    };
    for target in targets {
        player.schedule_round_space_grant_action(
            round,
            target,
            id,
            payload,
            Action::ChooseAction {
                options: options.clone(),
            },
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_schedules_only_remaining_rounds() {
        let mut player = crate::model::Player::new(0, 0);
        on_play(&mut player, 13, "E028", HardCluster2CardKind::E028Bookmark).unwrap();
        assert_eq!(player.round_space_deliveries.len(), 1);
        assert_eq!(player.round_space_deliveries[&14][0].card_id, "E028");
    }

    fn empty_farm() -> [Cell; 15] {
        std::array::from_fn(|_| Cell::default())
    }

    #[test]
    fn test_a039_chapel_other_player_visit() {
        let mut reg = CardActionSpaceRegistry::default();
        let mut owner = Supply::default();
        let mut actor = Supply::default();
        actor.set(Good::Grain, 2);
        let mut vp = 0;

        assert!(a039_register_and_visit(&mut reg, 0, 0, &mut owner, &mut actor, &mut vp).is_err());
        a039_register_and_visit(&mut reg, 0, 1, &mut owner, &mut actor, &mut vp).unwrap();
        assert_eq!(owner.get(Good::Grain), 1);
        assert_eq!(actor.get(Good::Grain), 1);
        assert_eq!(vp, 3);
    }

    #[test]
    fn test_a089_stable_planner_rounds_and_build() {
        let mut rounds = a089_target_rounds(7);
        assert_eq!(rounds, vec![10, 13]);
        let mut farm = empty_farm();
        assert!(!a089_claim_free_stable(&mut rounds, 9, &mut farm, 2).unwrap());
        assert!(a089_claim_free_stable(&mut rounds, 10, &mut farm, 2).unwrap());
        assert!(farm[2].stable);
        assert_eq!(rounds, vec![13]);
    }

    #[test]
    fn test_a100_curator_returning_home() {
        let mut s = Supply::default();
        s.set(Good::Food, 2);
        let mut vp = 0;
        assert!(!a100_returning_home_bonus(2, &mut s, &mut vp).unwrap());
        assert!(a100_returning_home_bonus(3, &mut s, &mut vp).unwrap());
        assert_eq!(s.get(Good::Food), 1);
        assert_eq!(vp, 1);
    }

    #[test]
    fn test_a127_lodger_capacity_and_round_9_expiry() {
        assert_eq!(a127_effective_capacity(2, 9), 3);
        assert_eq!(a127_effective_capacity(2, 10), 2);
        let mut fam = 3;
        assert!(!a127_round_9_housing_check(8, &mut fam, 2));
        assert!(a127_round_9_housing_check(9, &mut fam, 2));
        assert_eq!(fam, 2);
    }

    #[test]
    fn test_b085_farm_hand_2x2_fields() {
        let mut farm = empty_farm();
        assert!(!b085_has_2x2_field_cluster(&farm));
        for idx in [0, 1, 5, 6] {
            farm[idx].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        let mut used = false;
        assert!(b085_trigger_once(&mut used, &farm));
        assert!(!b085_trigger_once(&mut used, &farm));
    }

    #[test]
    fn test_b093_b096_b119_e028_future_rounds() {
        let mut s = Supply::default();
        let mut b093 = b093_schedule_food(11, 4).unwrap();
        assert_eq!(b093, vec![12, 13, 14]);
        assert_eq!(
            b093_round_start_collect(&mut b093, 12, &mut s),
            Some(B093ActionChoice::SowOrBuildFences)
        );
        assert_eq!(s.get(Good::Food), 1);

        let mut b096 = b096_next_two_odd_rounds(4);
        assert_eq!(b096, vec![5, 7]);
        assert!(b096_round_start_collect(&mut b096, 5, &mut s));
        assert_eq!(s.get(Good::Wood), 1);

        let mut b119 = b119_on_play(10, 3, &mut s);
        assert_eq!(s.get(Good::Wood), 2);
        assert_eq!(b119, vec![11, 12, 13]);
        assert!(b119_round_start_collect(&mut b119, 11, &mut s));
        assert_eq!(s.get(Good::Wood), 3);

        let mut e028 = e028_target_rounds(12);
        assert_eq!(e028, vec![13, 14]);
        assert!(e028_round_start_grant(&mut e028, 13));
        assert_eq!(e028, vec![14]);
    }

    #[test]
    fn test_e090_dung_collector_breeding_plow() {
        let mut s = Supply::default();
        s.set(Good::Food, 2);
        let mut farm = empty_farm();
        assert!(!e090_breeding_plow(1, &mut s, &mut farm, 4).unwrap());
        assert!(e090_breeding_plow(2, &mut s, &mut farm, 4).unwrap());
        assert_eq!(s.get(Good::Food), 1);
        assert!(matches!(
            farm[4].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
    }
}

//! Priority 4 Hard Cluster 6 card mechanics
//! (D139, E030, E054, E062, E081, E103, E109, E123, E132, E133, E134).

use crate::model::{Animal, Good, Player};

const BUILDING_MATERIALS: [Good; 4] = [Good::Wood, Good::Clay, Good::Stone, Good::Reed];

/// D139 Chairman (議長):
/// When a player uses Meeting Place, before resolving it: if another player uses it,
/// both that player and the owner gain 1 food; if the owner uses it, the owner gains 1 food.
pub fn d139_on_meeting_place(owner: &mut Player, actor_is_owner: bool, actor: Option<&mut Player>) {
    owner
        .supply
        .set(Good::Food, owner.supply.get(Good::Food) + 1);
    if !actor_is_owner {
        if let Some(other) = actor {
            other
                .supply
                .set(Good::Food, other.supply.get(Good::Food) + 1);
        }
    }
}

/// E030 Child's Toy (子供のおもちゃ):
/// Printed choice cost is 1 wood OR 1 clay; prerequisite is exactly 2 adults (excluding newborns).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum E030CostChoice {
    Wood,
    Clay,
}

pub fn e030_can_play(adults: u32, player: &Player, choice: E030CostChoice) -> bool {
    if adults != 2 {
        return false;
    }
    match choice {
        E030CostChoice::Wood => player.supply.get(Good::Wood) >= 1,
        E030CostChoice::Clay => player.supply.get(Good::Clay) >= 1,
    }
}

pub fn e030_pay_cost(player: &mut Player, choice: E030CostChoice) -> bool {
    let good = match choice {
        E030CostChoice::Wood => Good::Wood,
        E030CostChoice::Clay => Good::Clay,
    };
    player.supply.pay(good, 1).is_ok()
}

/// E054 Contraband (密輸品):
/// Applies to minor and major improvements played/built after E054 whose printed cost
/// includes at least 1 building resource (wood, clay, reed, stone).
pub fn e054_qualifies_for_improvement(printed_cost: &[(Good, u32)]) -> bool {
    printed_cost
        .iter()
        .any(|(good, amount)| *amount > 0 && BUILDING_MATERIALS.contains(good))
}

/// E062 Sour Dough (サワードウ):
/// Before worker placement, if all players have at least 1 unplaced person,
/// owner may take a Bake Bread action without placing/consuming a person.
pub fn e062_can_free_bake(
    all_players_unplaced_people: &[u32],
    played_occupations: u32,
    has_baking_imp: bool,
) -> bool {
    played_occupations >= 3
        && has_baking_imp
        && !all_players_unplaced_people.is_empty()
        && all_players_unplaced_people.iter().all(|&n| n >= 1)
}

/// E081 Alchemists Lab (錬金術師の実験室):
/// Action space usable by all players; non-owner pays owner 1 food first;
/// user gains 1 of each building resource type they already have in stock.
pub fn e081_use_action_space(
    owner: &mut Player,
    user_is_owner: bool,
    other_user: Option<&mut Player>,
) -> bool {
    if user_is_owner {
        for good in BUILDING_MATERIALS {
            if owner.supply.get(good) >= 1 {
                owner.supply.set(good, owner.supply.get(good) + 1);
            }
        }
        true
    } else if let Some(user) = other_user {
        if user.supply.pay(Good::Food, 1).is_err() {
            return false;
        }
        owner
            .supply
            .set(Good::Food, owner.supply.get(Good::Food) + 1);
        for good in BUILDING_MATERIALS {
            if user.supply.get(good) >= 1 {
                user.supply.set(good, user.supply.get(good) + 1);
            }
        }
        true
    } else {
        false
    }
}

/// E103 Wolf (オオカミ):
/// On play: pile [Clay, Wood, Grain] (bottom to top). Whenever owner gains a good matching
/// the current top of the pile, pop it and gain 1 wild boar.
pub fn e103_initial_pile() -> Vec<Good> {
    vec![Good::Clay, Good::Wood, Good::Grain]
}

pub fn e103_on_gain_good(pile: &mut Vec<Good>, gained: Good) -> bool {
    if pile.last().copied() == Some(gained) {
        pile.pop();
        true
    } else {
        false
    }
}

/// E109 Braid Maker (網細工師):
/// Once per harvest, convert 1 reed -> 2 food; also allows building Basketmaker's Workshop
/// for 1 reed + 1 stone on either Major or Minor Improvement action.
pub fn e109_harvest_convert_reed(player: &mut Player, used_this_harvest: bool) -> bool {
    if used_this_harvest {
        return false;
    }
    if player.supply.pay(Good::Reed, 1).is_ok() {
        player
            .supply
            .set(Good::Food, player.supply.get(Good::Food) + 2);
        true
    } else {
        false
    }
}

/// E123 Resource Hoarder (資材集め):
/// On play: pile [Stone, Clay, Stone, Reed, Wood, Clay] (bottom to top) on card.
/// When paying for rooms/improvements/renovation, may spend >=1 consecutive goods from top.
pub fn e123_initial_pile() -> Vec<Good> {
    vec![
        Good::Stone,
        Good::Clay,
        Good::Stone,
        Good::Reed,
        Good::Wood,
        Good::Clay,
    ]
}

pub fn e123_spend_from_top(pile: &mut Vec<Good>, count: usize) -> Vec<Good> {
    let take = count.min(pile.len());
    let mut spent = Vec::with_capacity(take);
    for _ in 0..take {
        if let Some(g) = pile.pop() {
            spent.push(g);
        }
    }
    spent
}

/// E132 Veggie Lover (野菜好き):
/// During harvest, may convert 1 grain + 1 vegetable -> 6 food.
/// End-game bonus: non-cumulative 2/4/6 VP for 1/2/3+ pairs of (grain, vegetable) in stock.
pub fn e132_harvest_convert_pair(player: &mut Player) -> bool {
    if player.supply.get(Good::Grain) >= 1 && player.supply.get(Good::Vegetable) >= 1 {
        let _ = player.supply.pay(Good::Grain, 1);
        let _ = player.supply.pay(Good::Vegetable, 1);
        player
            .supply
            .set(Good::Food, player.supply.get(Good::Food) + 6);
        true
    } else {
        false
    }
}

pub fn e132_end_game_bonus(player: &Player) -> i32 {
    let pairs = player
        .supply
        .get(Good::Grain)
        .min(player.supply.get(Good::Vegetable));
    match pairs {
        0 => 0,
        1 => 2,
        2 => 4,
        _ => 6,
    }
}

/// E133 Champion Breeder (優秀なブリーダー):
/// In breeding phase, if newly born animals placed on farm == 2 -> +1 bonus VP; >= 3 -> +2 bonus VP.
pub fn e133_breeding_bonus_points(newborns_placed: u32) -> i32 {
    match newborns_placed {
        0 | 1 => 0,
        2 => 1,
        _ => 2,
    }
}

/// E134 Omnifarmer (万能農家):
/// Once per harvest, place 1 harvested crop or newborn animal permanently on card.
/// Once per game, exchange 2/3/4/5 distinct types on card for 3/5/7/9 bonus VP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum E134Item {
    Grain,
    Vegetable,
    Sheep,
    Boar,
    Cattle,
}

impl From<Animal> for E134Item {
    fn from(a: Animal) -> Self {
        match a {
            Animal::Sheep => E134Item::Sheep,
            Animal::Boar => E134Item::Boar,
            Animal::Cattle => E134Item::Cattle,
        }
    }
}

pub fn e134_place_item(stored: &mut Vec<E134Item>, item: E134Item) {
    if !stored.contains(&item) {
        stored.push(item);
    }
}

pub fn e134_exchange_points(distinct_count: usize) -> i32 {
    match distinct_count {
        0 | 1 => 0,
        2 => 3,
        3 => 5,
        4 => 7,
        _ => 9,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d139_chairman_meeting_place() {
        let mut owner = Player::new(0, 0);
        let mut other = Player::new(1, 0);
        d139_on_meeting_place(&mut owner, false, Some(&mut other));
        assert_eq!(owner.supply.get(Good::Food), 1);
        assert_eq!(other.supply.get(Good::Food), 1);
        d139_on_meeting_place(&mut owner, true, None);
        assert_eq!(owner.supply.get(Good::Food), 2);
    }

    #[test]
    fn e030_childs_toy_cost_and_prereq() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Clay, 1);
        assert!(!e030_can_play(3, &p, E030CostChoice::Clay));
        assert!(e030_can_play(2, &p, E030CostChoice::Clay));
        assert!(e030_pay_cost(&mut p, E030CostChoice::Clay));
        assert_eq!(p.supply.get(Good::Clay), 0);
    }

    #[test]
    fn e054_contraband_cost_check() {
        assert!(!e054_qualifies_for_improvement(&[(Good::Food, 2)]));
        assert!(e054_qualifies_for_improvement(&[
            (Good::Clay, 1),
            (Good::Food, 1)
        ]));
    }

    #[test]
    fn e062_sour_dough_unplaced_check() {
        assert!(e062_can_free_bake(&[1, 2], 3, true));
        assert!(!e062_can_free_bake(&[0, 2], 3, true));
    }

    #[test]
    fn e081_alchemists_lab_payment_and_gain() {
        let mut owner = Player::new(0, 0);
        let mut user = Player::new(1, 0);
        user.supply.set(Good::Food, 1);
        user.supply.set(Good::Wood, 2);
        user.supply.set(Good::Stone, 1);
        assert!(e081_use_action_space(&mut owner, false, Some(&mut user)));
        assert_eq!(owner.supply.get(Good::Food), 1);
        assert_eq!(user.supply.get(Good::Food), 0);
        assert_eq!(user.supply.get(Good::Wood), 3);
        assert_eq!(user.supply.get(Good::Stone), 2);
        assert_eq!(user.supply.get(Good::Clay), 0);
    }

    #[test]
    fn e103_wolf_pile_pop_order() {
        let mut pile = e103_initial_pile();
        assert!(!e103_on_gain_good(&mut pile, Good::Wood));
        assert!(e103_on_gain_good(&mut pile, Good::Grain));
        assert!(e103_on_gain_good(&mut pile, Good::Wood));
        assert!(e103_on_gain_good(&mut pile, Good::Clay));
        assert!(pile.is_empty());
    }

    #[test]
    fn e109_braid_maker_harvest_conversion() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Reed, 2);
        assert!(e109_harvest_convert_reed(&mut p, false));
        assert_eq!(p.supply.get(Good::Reed), 1);
        assert_eq!(p.supply.get(Good::Food), 2);
        assert!(!e109_harvest_convert_reed(&mut p, true));
    }

    #[test]
    fn e123_resource_hoarder_consecutive_spend() {
        let mut pile = e123_initial_pile();
        let spent = e123_spend_from_top(&mut pile, 2);
        assert_eq!(spent, vec![Good::Clay, Good::Wood]);
        assert_eq!(pile.len(), 4);
    }

    #[test]
    fn e132_veggie_lover_harvest_and_scoring() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Grain, 3);
        p.supply.set(Good::Vegetable, 2);
        assert_eq!(e132_end_game_bonus(&p), 4);
        assert!(e132_harvest_convert_pair(&mut p));
        assert_eq!(p.supply.get(Good::Food), 6);
        assert_eq!(e132_end_game_bonus(&p), 2);
    }

    #[test]
    fn e133_and_e134_breeding_and_omnifarmer() {
        assert_eq!(e133_breeding_bonus_points(1), 0);
        assert_eq!(e133_breeding_bonus_points(2), 1);
        assert_eq!(e133_breeding_bonus_points(3), 2);
        let mut stored = Vec::new();
        e134_place_item(&mut stored, E134Item::Grain);
        e134_place_item(&mut stored, E134Item::from(Animal::Sheep));
        e134_place_item(&mut stored, E134Item::Vegetable);
        assert_eq!(e134_exchange_points(stored.len()), 5);
    }
}

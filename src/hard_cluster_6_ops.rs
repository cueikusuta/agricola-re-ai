//! Priority 4 Hard Cluster 6 card mechanics
//! (E030, E054, E062, E081, E103, E109, E123, E132, E133, E134; D139 moved
//! to its per-card wiring, see below).
//!
//! Like `hard_cluster_7_ops.rs`, these cards stay `needs_resolution` in
//! `data/bga-card-specs/*.json` because their effects need engine/vocabulary
//! work that does not exist yet (harvest and after-good-gain triggers,
//! dynamic payment choices, work-phase action replacement, card storage
//! integration, and an anytime free-action window). They are therefore
//! intentionally **not registered** in `band_*.rs`; this module only provides
//! verified helper logic and unit tests for the parts the spec JSONs already
//! decide. Each helper cites the spec field it encodes, and everything not
//! encoded here remains recorded in the card's `review.unresolved_fields`.
//!
//! Cards whose logic already exists in dedicated modules (do not duplicate):
//! - E030: `crate::housing_family_exceptions_ops` (playability with at most
//!   2 adults, wood/clay payment, 2 food per newborn during feeding).
//! - E109: `crate::stone_house_and_alt_ops` (reed -> 2 food once per harvest,
//!   Basketmaker's Workshop alternative cost 1 reed + 1 stone).
//! - E132: `crate::scoring_and_pair_ops` (grain + vegetable -> 6 food once
//!   per harvest; 1/2/3 pairs -> 2/4/6 bonus points at scoring).

use crate::model::{Animal, Good, Player, Supply};

const BUILDING_MATERIALS: [Good; 4] = [Good::Wood, Good::Clay, Good::Stone, Good::Reed];

/// D139 Chairman (ぎちょう / Chairman):
/// whenever the Meeting Place action space is used, the D139 owner gains 1
/// food; when the user is another player, that player also gains 1 food
/// (D139.json effects[0]). The "before the space resolves" timing is engine
/// glue and stays with the future trigger wiring.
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

/// E054 Contraband (みつゆひん / Contraband) qualification predicate:
/// the triggering improvement's printed cost contains at least one building
/// resource (wood, clay, reed, stone) with a positive amount.
pub fn e054_qualifies_for_improvement(printed_cost: &[(Good, u32)]) -> bool {
    printed_cost
        .iter()
        .any(|(good, amount)| *amount > 0 && BUILDING_MATERIALS.contains(good))
}

/// E054 effect steps (E054.json effects[0].steps): pay 1 additional building
/// resource of a type listed in the triggering improvement's printed cost and
/// gain 3 food. Returns `false` (and changes nothing) when `chosen` is not a
/// building material, is absent from the printed cost, or cannot be paid.
///
/// Whether a Fireplace returned towards a Cooking Hearth still exposes a clay
/// payment stays open in E054.json `unresolved_fields`; this helper only
/// models the decided payment/gain core.
pub fn e054_pay_resource_gain_food(
    player: &mut Player,
    printed_cost: &[(Good, u32)],
    chosen: Good,
) -> bool {
    if !BUILDING_MATERIALS.contains(&chosen) {
        return false;
    }
    if !printed_cost
        .iter()
        .any(|(good, amount)| *good == chosen && *amount > 0)
    {
        return false;
    }
    if player.supply.pay(chosen, 1).is_err() {
        return false;
    }
    player
        .supply
        .set(Good::Food, player.supply.get(Good::Food) + 3);
    true
}

/// E062 Sour Dough (サワードウ) play prerequisites
/// (E062.json play.prerequisites): at least 3 played occupations and at least
/// one baking improvement.
pub fn e062_play_prerequisites_met(played_occupations: u32, has_baking_improvement: bool) -> bool {
    played_occupations >= 3 && has_baking_improvement
}

/// E062 effect condition (E062.json effects[0].conditions): every player,
/// including the owner, still has at least 1 unplaced person.
///
/// The replacement itself (skip person placement without consuming a person
/// and take a Bake Bread action, once per round, optional) is the recorded
/// engine blocker in E062.json `unresolved_fields`.
pub fn e062_all_players_have_unplaced_person(unplaced_people_per_player: &[u32]) -> bool {
    !unplaced_people_per_player.is_empty()
        && unplaced_people_per_player.iter().all(|&count| count >= 1)
}

/// E081 Alchemists Lab (れんきんじゅつしの実験室) play prerequisite
/// (E081.json play.prerequisites): at least 3 played occupations.
pub fn e081_play_prerequisites_met(played_occupations: u32) -> bool {
    played_occupations >= 3
}

/// E081 action-space use (E081.json effects): the user gains 1 of each
/// building resource type they already have in stock, and a non-owner user
/// first pays 1 food to the owner. Returns `false` (and changes nothing) when
/// there is no user, or — conservative reading of the open question recorded
/// as BQ-13 in E081.json `unresolved_fields` — when a non-owner user cannot
/// pay the 1 food.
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

/// E103 Wolf (おおかみ / Wolf) starting pile (E103.json effects[0]):
/// 1 clay, 1 wood and 1 grain stacked on the card, bottom to top.
pub fn e103_initial_pile() -> Vec<Good> {
    vec![Good::Clay, Good::Wood, Good::Grain]
}

/// Result of a matched E103 pile trigger: the matched item moves from the
/// card to the owner's supply, and the owner gains 1 wild boar
/// (E103.json effects[1]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct E103PileMatch {
    pub moved_good: Good,
    pub boar: u32,
}

/// E103 pile trigger (E103.json effects[1]): each time the owner gains a good
/// matching the current top of the pile, the item moves from the card into
/// the owner's supply and the owner gains 1 boar. Returns `None` (and changes
/// nothing) when the gained good does not match the top item. Placing the
/// boar on the farm stays engine glue because animals are farm entities.
pub fn e103_on_gain_good(
    pile: &mut Vec<Good>,
    gained: Good,
    owner_supply: &mut Supply,
) -> Option<E103PileMatch> {
    if pile.last().copied() != Some(gained) {
        return None;
    }
    pile.pop();
    owner_supply.set(gained, owner_supply.get(gained) + 1);
    Some(E103PileMatch {
        moved_good: gained,
        boar: 1,
    })
}

/// E123 Resource Hoarder (しざいあつめ) starting pile (E123.json effects[0]):
/// stone, clay, stone, reed, wood, clay stacked on the card, bottom to top.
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

/// E123 payment use (E123.json effects[1]): when building a room, playing or
/// building an improvement, or renovating, the owner may spend one or more
/// consecutive topmost items from the pile, top-down. Returns the spent goods
/// in top-down (spend) order; requesting more than the pile holds spends the
/// whole pile.
pub fn e123_spend_from_top(pile: &mut Vec<Good>, count: usize) -> Vec<Good> {
    let take = count.min(pile.len());
    let mut spent = Vec::with_capacity(take);
    for _ in 0..take {
        if let Some(good) = pile.pop() {
            spent.push(good);
        }
    }
    spent
}

/// E133 チャンピオンブリーダー (Champion Breeder) breeding bonus
/// (E133.json effects[0]): in each harvest's breeding phase the owner gains
/// 1 bonus point once 2 newborn animals are newly kept on the farm and 2 bonus
/// points at 3 or more. The tier counts the newborns kept in that phase as a
/// whole (not per species, and not a 0.5-point rate per animal), matching the
/// ledger card_text pairing 2/3 with 1/2 and the unofficial Compendium v4.1
/// reading recorded in docs/rule-decisions.md.
///
/// The canonical reading and the harvest wiring live with the card definition
/// (`src/cards/per_card/E133.rs`, Issue #3442); this is the hard-cluster entry
/// point and delegates so the tier cannot drift into a second copy.
pub fn e133_breeding_bonus_points(kept_newborns: u32) -> i32 {
    crate::cards::per_card_generated::e133::bonus_points_for_newborns(kept_newborns)
}

/// An item stored on E134 Omnifarmer (ばんのうのうか / Omnifarmer):
/// one harvested crop (grain, vegetable) or newborn animal
/// (E134.json effects[0] `allowed_types`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum E134Item {
    Grain,
    Vegetable,
    Sheep,
    Boar,
    Cattle,
}

impl From<Animal> for E134Item {
    fn from(animal: Animal) -> Self {
        match animal {
            Animal::Sheep => E134Item::Sheep,
            Animal::Boar => E134Item::Boar,
            Animal::Cattle => E134Item::Cattle,
        }
    }
}

/// E134 item placement (E134.json effects[0]): once per harvest the owner may
/// place 1 harvested crop or 1 newborn animal on this card permanently
/// (irretrievable). Items accumulate across harvests, so the same type may
/// appear multiple times; the once-per-harvest cap is the caller's
/// per-harvest bookkeeping.
pub fn e134_place_item(stored: &mut Vec<E134Item>, item: E134Item) {
    stored.push(item);
}

/// E134 exchange (E134.json effects[1]): once per game, at any time, the
/// owner exchanges the distinct types stored on this card for bonus points
/// (2/3/4/5 distinct types -> 3/5/7/9 points). Returns `None` when the
/// exchange was already used this game or fewer than 2 distinct types are
/// stored; otherwise returns the points and removes one item of each distinct
/// type (duplicates of an exchanged type stay on the card, irretrievable as
/// placed).
pub fn e134_exchange(stored: &mut Vec<E134Item>, already_used: bool) -> Option<i32> {
    if already_used {
        return None;
    }
    let mut distinct: Vec<E134Item> = Vec::new();
    for item in stored.iter() {
        if !distinct.contains(item) {
            distinct.push(*item);
        }
    }
    let points = match distinct.len() {
        2 => 3,
        3 => 5,
        4 => 7,
        5 => 9,
        _ => return None,
    };
    for item in distinct {
        if let Some(position) = stored.iter().position(|stored_item| *stored_item == item) {
            stored.remove(position);
        }
    }
    Some(points)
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
        assert_eq!(other.supply.get(Good::Food), 1);
    }

    #[test]
    fn e054_qualification_and_exchange() {
        assert!(!e054_qualifies_for_improvement(&[(Good::Food, 2)]));
        assert!(e054_qualifies_for_improvement(&[
            (Good::Clay, 1),
            (Good::Food, 1)
        ]));
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Clay, 1);
        let printed_cost = [(Good::Clay, 1), (Good::Food, 1)];
        // Wood is a building material but not in the printed cost.
        assert!(!e054_pay_resource_gain_food(
            &mut p,
            &printed_cost,
            Good::Wood
        ));
        assert!(e054_pay_resource_gain_food(
            &mut p,
            &printed_cost,
            Good::Clay
        ));
        assert_eq!(p.supply.get(Good::Clay), 0);
        assert_eq!(p.supply.get(Good::Food), 3);
        // Second payment fails: the clay is gone.
        assert!(!e054_pay_resource_gain_food(
            &mut p,
            &printed_cost,
            Good::Clay
        ));
    }

    #[test]
    fn e062_prerequisites_and_effect_condition() {
        assert!(!e062_play_prerequisites_met(2, true));
        assert!(!e062_play_prerequisites_met(3, false));
        assert!(e062_play_prerequisites_met(3, true));
        assert!(e062_all_players_have_unplaced_person(&[1, 2, 1]));
        assert!(!e062_all_players_have_unplaced_person(&[0, 2]));
        assert!(!e062_all_players_have_unplaced_person(&[]));
    }

    #[test]
    fn e081_prerequisites_and_action_space_use() {
        assert!(!e081_play_prerequisites_met(2));
        assert!(e081_play_prerequisites_met(3));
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
        assert_eq!(user.supply.get(Good::Reed), 0);
        // BQ-13 conservative reading: a user who cannot pay the food gains
        // nothing and the space is not used.
        let mut poor_owner = Player::new(0, 0);
        let mut poor_user = Player::new(1, 0);
        poor_user.supply.set(Good::Wood, 1);
        assert!(!e081_use_action_space(
            &mut poor_owner,
            false,
            Some(&mut poor_user)
        ));
        assert_eq!(poor_owner.supply.get(Good::Food), 0);
        assert_eq!(poor_user.supply.get(Good::Wood), 1);
    }

    #[test]
    fn e103_wolf_pile_moves_good_and_grants_boar() {
        let mut pile = e103_initial_pile();
        let mut owner = Player::new(0, 0);
        // Gaining a non-top good does not trigger.
        assert_eq!(
            e103_on_gain_good(&mut pile, Good::Wood, &mut owner.supply),
            None
        );
        assert_eq!(pile.len(), 3);
        let first = e103_on_gain_good(&mut pile, Good::Grain, &mut owner.supply);
        assert_eq!(
            first,
            Some(E103PileMatch {
                moved_good: Good::Grain,
                boar: 1
            })
        );
        assert_eq!(owner.supply.get(Good::Grain), 1);
        assert_eq!(pile.len(), 2);
        assert!(e103_on_gain_good(&mut pile, Good::Wood, &mut owner.supply).is_some());
        assert!(e103_on_gain_good(&mut pile, Good::Clay, &mut owner.supply).is_some());
        assert!(pile.is_empty());
        assert_eq!(
            e103_on_gain_good(&mut pile, Good::Grain, &mut owner.supply),
            None
        );
    }

    #[test]
    fn e123_resource_hoarder_consecutive_spend() {
        let mut pile = e123_initial_pile();
        let spent = e123_spend_from_top(&mut pile, 2);
        assert_eq!(spent, vec![Good::Clay, Good::Wood]);
        assert_eq!(pile.len(), 4);
        // Requesting more than the pile holds spends the whole pile.
        let rest = e123_spend_from_top(&mut pile, 9);
        assert_eq!(rest.len(), 4);
        assert!(pile.is_empty());
    }

    #[test]
    fn e133_tiered_bonus_per_breeding_phase() {
        assert_eq!(e133_breeding_bonus_points(0), 0);
        assert_eq!(e133_breeding_bonus_points(1), 0);
        assert_eq!(e133_breeding_bonus_points(2), 1);
        assert_eq!(e133_breeding_bonus_points(3), 2);
        // Four or more stays on the printed 3+ tier.
        assert_eq!(e133_breeding_bonus_points(4), 2);
    }

    #[test]
    fn e134_items_accumulate_and_exchange_once_per_game() {
        let mut stored = Vec::new();
        e134_place_item(&mut stored, E134Item::Grain);
        e134_place_item(&mut stored, E134Item::Grain);
        e134_place_item(&mut stored, E134Item::from(Animal::Sheep));
        e134_place_item(&mut stored, E134Item::Vegetable);
        assert_eq!(stored.len(), 4);
        // 3 distinct types (grain, sheep, vegetable) -> 5 points.
        let points = e134_exchange(&mut stored, false);
        assert_eq!(points, Some(5));
        // One item of each distinct type was removed; the duplicate grain
        // stays on the card.
        assert_eq!(stored, vec![E134Item::Grain]);
        // Once per game: a second exchange never fires.
        e134_place_item(&mut stored, E134Item::from(Animal::Cattle));
        assert_eq!(e134_exchange(&mut stored, true), None);
        assert_eq!(stored.len(), 2);
        // Fewer than 2 distinct types: no exchange.
        let mut single = vec![E134Item::Boar];
        assert_eq!(e134_exchange(&mut single, false), None);
        assert_eq!(single.len(), 1);
    }
}

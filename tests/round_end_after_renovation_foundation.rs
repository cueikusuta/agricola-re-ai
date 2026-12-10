//! Foundation tests for the `round_end` / `returning_home_phase` trigger and
//! the `after_renovation` placement trigger. Applied cards: D052, A045, A120,
//! A141.

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, RoundCard, RoundSpaceItem, Space};
use agricola_re_ai::{Config, Game};
use std::collections::BTreeMap;

fn all_band_cards() -> Vec<CardDefinition> {
    let mut all = Vec::new();
    all.extend(verified_band_a_cards());
    all.extend(verified_band_b_cards());
    all.extend(verified_band_c_cards());
    all.extend(verified_band_d_cards());
    all.extend(verified_band_e_cards());
    all
}

fn new_game_with_hand(card_ids: &[&str], round: u8) -> Game {
    let all = all_band_cards();
    let mut definitions = verified_basic_card_set(2).expect("base 2p set").definitions;
    for id in card_ids {
        if !definitions.iter().any(|d| d.id == *id) {
            let def = all
                .iter()
                .find(|d| d.id == *id)
                .unwrap_or_else(|| panic!("missing card definition {id}"))
                .clone();
            definitions.push(def);
        }
    }
    let mut hand0: Vec<String> = card_ids.iter().map(|s| (*s).to_string()).collect();
    let mut hand1: Vec<String> = Vec::new();
    let mut occ0 = hand0
        .iter()
        .filter(|id| {
            definitions
                .iter()
                .find(|d| &d.id == *id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .count();
    let mut min0 = hand0.len() - occ0;
    let mut occ1 = 0usize;
    let mut min1 = 0usize;
    for def in &definitions {
        if hand0.contains(&def.id) {
            continue;
        }
        match def.kind {
            CardKind::Occupation => {
                if occ0 < 7 {
                    hand0.push(def.id.clone());
                    occ0 += 1;
                } else if occ1 < 7 {
                    hand1.push(def.id.clone());
                    occ1 += 1;
                }
            }
            CardKind::MinorImprovement => {
                if min0 < 7 {
                    hand0.push(def.id.clone());
                    min0 += 1;
                } else if min1 < 7 {
                    hand1.push(def.id.clone());
                    min1 += 1;
                }
            }
        }
    }
    let set = CardSet { definitions };
    let mut g = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            ..Config::default()
        },
        set,
        vec![hand0, hand1],
    )
    .expect("new game");
    while g.public.round < round {
        g.start_round().expect("advance round");
    }
    g.public.active_player = 0;
    g.public.start_player = 0;
    g
}

fn mark_played_from_hand(g: &mut Game, card_id: &str) {
    g.cards.hands[0].retain(|c| c != card_id);
    g.public.players[0].played_cards.push(card_id.to_string());
}

fn deliveries_for(g: &Game, player: usize) -> BTreeMap<u8, Vec<RoundSpaceItem>> {
    let mut out: BTreeMap<u8, Vec<RoundSpaceItem>> = BTreeMap::new();
    for (&r, list) in &g.public.round_space_deliveries {
        let items: Vec<RoundSpaceItem> = list
            .iter()
            .filter(|d| d.player == player)
            .map(|d| d.item)
            .collect();
        if !items.is_empty() {
            out.insert(r, items);
        }
    }
    out
}

fn place(g: &mut Game, space: Space) {
    let id = g.public.active_player;
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|e| panic!("player {id} uses {space:?}: {e}"));
}

fn finish_round(g: &mut Game, spaces: [Space; 4]) {
    for space in spaces {
        place(g, space);
    }
}

fn reveal_house_redevelopment(g: &mut Game) {
    let index = g.public.round as usize - 1;
    let current = g.public.revealed[index];
    if current == RoundCard::HouseRedevelopment {
        return;
    }
    let pos = g
        .hidden_round_deck
        .iter()
        .position(|card| *card == RoundCard::HouseRedevelopment)
        .expect("House Redevelopment is in the hidden round deck");
    g.hidden_round_deck[pos] = current;
    g.public.revealed[index] = RoundCard::HouseRedevelopment;
}

#[test]
fn d052_grants_food_at_round_end_when_clay_exceeds_wood() {
    let mut g = new_game_with_hand(&["D052"], 5);
    mark_played_from_hand(&mut g, "D052");
    g.public.players[0].supply.food = 0;
    g.public.players[0].supply.wood = 0;
    g.public.players[0].supply.clay = 0;
    finish_round(
        &mut g,
        [
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::MeetingPlace,
        ],
    );
    assert!(g.public.players[0].supply.clay > g.public.players[0].supply.wood);
    assert_eq!(
        g.public.players[0].supply.food, 1,
        "D052 grants 1 food when clay > wood"
    );
}

#[test]
fn d052_does_not_grant_when_wood_is_at_least_clay() {
    let mut g = new_game_with_hand(&["D052"], 5);
    mark_played_from_hand(&mut g, "D052");
    g.public.players[0].supply.food = 0;
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.clay = 0;
    finish_round(
        &mut g,
        [
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::MeetingPlace,
        ],
    );
    assert!(g.public.players[0].supply.wood >= g.public.players[0].supply.clay);
    assert_eq!(
        g.public.players[0].supply.food, 0,
        "D052 must not grant when wood >= clay"
    );
}

#[test]
fn a141_grants_vegetable_when_both_required_spaces_were_used() {
    let mut g = new_game_with_hand(&["A141"], 5);
    mark_played_from_hand(&mut g, "A141");
    g.public.players[0].supply.vegetable = 0;
    finish_round(
        &mut g,
        [
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::ClayPit,
            Space::ReedBank,
        ],
    );
    assert_eq!(
        g.public.players[0].supply.vegetable, 1,
        "A141 grants 1 vegetable when Day Laborer and Grain Seeds were occupied"
    );
}

#[test]
fn a141_does_not_grant_when_one_required_space_was_unused() {
    let mut g = new_game_with_hand(&["A141"], 5);
    mark_played_from_hand(&mut g, "A141");
    g.public.players[0].supply.vegetable = 0;
    finish_round(
        &mut g,
        [
            Space::DayLaborer,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ],
    );
    assert_eq!(
        g.public.players[0].supply.vegetable, 0,
        "A141 needs both required spaces"
    );
}

#[test]
fn a045_schedules_food_after_renovation() {
    let mut g = new_game_with_hand(&["A045"], 6);
    mark_played_from_hand(&mut g, "A045");
    g.public.players[0].supply.clay = 2;
    g.public.players[0].supply.reed = 1;
    reveal_house_redevelopment(&mut g);
    g.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovate");
    let got = deliveries_for(&g, 0);
    let food = RoundSpaceItem::Good {
        good: Good::Food,
        amount: 1,
    };
    for round in 7..=12 {
        assert_eq!(got.get(&round), Some(&vec![food]), "round {round}");
    }
}

#[test]
fn a120_schedules_clay_after_renovation() {
    let mut g = new_game_with_hand(&["A120"], 6);
    mark_played_from_hand(&mut g, "A120");
    g.public.players[0].supply.clay = 2;
    g.public.players[0].supply.reed = 1;
    reveal_house_redevelopment(&mut g);
    g.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovate");
    let got = deliveries_for(&g, 0);
    let clay = RoundSpaceItem::Good {
        good: Good::Clay,
        amount: 2,
    };
    for round in 7..=11 {
        assert_eq!(got.get(&round), Some(&vec![clay]), "round {round}");
    }
}

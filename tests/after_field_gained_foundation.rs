//! Foundation tests for `trigger: after_field_gained` and reusable
//! `PendingKind::OptionalExchange`. Applied cards: A105, C080.

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};
use std::collections::BTreeSet;

fn all_band_cards() -> Vec<CardDefinition> {
    let mut all = Vec::new();
    all.extend(verified_band_a_cards());
    all.extend(verified_band_b_cards());
    all.extend(verified_band_c_cards());
    all.extend(verified_band_d_cards());
    all.extend(verified_band_e_cards());
    all
}

fn new_game_with_cards(card_ids: &[&str]) -> Game {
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
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
    let mut used = BTreeSet::new();
    for id in card_ids {
        hands[0].push((*id).to_string());
        used.insert((*id).to_string());
    }
    for hand in &mut hands {
        let mut occ = hand
            .iter()
            .filter(|id| {
                definitions
                    .iter()
                    .find(|d| &d.id == *id)
                    .is_some_and(|d| d.kind == CardKind::Occupation)
            })
            .count();
        let mut min = hand.len() - occ;
        for def in &definitions {
            if used.contains(&def.id) {
                continue;
            }
            match def.kind {
                CardKind::Occupation if occ < 7 => {
                    hand.push(def.id.clone());
                    used.insert(def.id.clone());
                    occ += 1;
                }
                CardKind::MinorImprovement if min < 7 => {
                    hand.push(def.id.clone());
                    used.insert(def.id.clone());
                    min += 1;
                }
                _ => {}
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
        hands,
    )
    .expect("new game");
    g.public.active_player = 0;
    g.public.start_player = 0;
    g
}

fn mark_played(g: &mut Game, card_id: &str) {
    g.cards.hands[0].retain(|c| c != card_id);
    if !g.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == card_id)
    {
        g.public.players[0].played_cards.push(card_id.to_string());
    }
}

#[test]
fn a105_grants_clay_and_food_on_field_gain_only() {
    let mut g = new_game_with_cards(&["A105"]);
    mark_played(&mut g, "A105");
    let clay0 = g.public.players[0].supply.clay;
    let food0 = g.public.players[0].supply.food;

    // Plowing 1 field via Farmland -> +1 clay, +1 food.
    g.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .expect("plow field");
    assert_eq!(g.public.players[0].supply.clay, clay0 + 1);
    assert_eq!(g.public.players[0].supply.food, food0 + 1);

    // Non-field space (Forest) does not trigger A105.
    let mut g2 = new_game_with_cards(&["A105"]);
    mark_played(&mut g2, "A105");
    let clay2 = g2.public.players[0].supply.clay;
    let food2 = g2.public.players[0].supply.food;
    g2.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("forest");
    assert_eq!(g2.public.players[0].supply.clay, clay2);
    assert_eq!(g2.public.players[0].supply.food, food2);
}

#[test]
fn c080_offers_optional_food_to_stone_exchange_on_field_gain() {
    // 1. Accept exchange: -1 food, +1 stone.
    let mut g = new_game_with_cards(&["C080"]);
    mark_played(&mut g, "C080");
    g.public.players[0].supply.food = 2;
    let stone0 = g.public.players[0].supply.stone;

    let tr = g
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pause for C080");
    match tr {
        Transition::Paused(p) => {
            assert_eq!(p.player, 0);
            assert!(matches!(
                p.kind,
                PendingKind::OptionalExchange {
                    pay_good: Good::Food,
                    pay_amount: 1,
                    gain_good: Good::Stone,
                    gain_amount: 1,
                    ..
                }
            ));
        }
        other => panic!("expected OptionalExchange pause for C080, got {other:?}"),
    }
    let done = g
        .resolve_pending_and_resume(PendingResolution::OptionalExchange { take: true })
        .expect("accept C080 exchange");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(g.public.players[0].supply.food, 1);
    assert_eq!(g.public.players[0].supply.stone, stone0 + 1);

    // 2. Decline exchange: food & stone unchanged.
    let mut g2 = new_game_with_cards(&["C080"]);
    mark_played(&mut g2, "C080");
    g2.public.players[0].supply.food = 2;
    let stone2 = g2.public.players[0].supply.stone;
    let tr2 = g2
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pause for C080 decline");
    assert!(matches!(tr2, Transition::Paused(_)));
    let done2 = g2
        .resolve_pending_and_resume(PendingResolution::OptionalExchange { take: false })
        .expect("decline C080 exchange");
    assert!(matches!(done2, Transition::Completed));
    assert_eq!(g2.public.players[0].supply.food, 2);
    assert_eq!(g2.public.players[0].supply.stone, stone2);

    // 3. No food -> no pause, completes immediately.
    let mut g3 = new_game_with_cards(&["C080"]);
    mark_played(&mut g3, "C080");
    g3.public.players[0].supply.food = 0;
    let tr3 = g3
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("no food skips C080");
    assert!(matches!(tr3, Transition::Completed));
}

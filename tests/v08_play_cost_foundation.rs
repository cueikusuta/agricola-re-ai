//! Integration tests for V08_PLAY_COST (alternative, round-dependent, animal,
//! and return-stable card play costs).

use agricola_re_ai::cards::{
    expand_play_cost_expr, raw_card_cost_options, CardDefinition, CardEffect, CardKind, CardSet,
    PassiveRule, PlayCostAtom, PlayCostExpr, PostPlayDestination, RoundCostBand,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, Pasture, Space};

fn minor_card(id: &str, expr: PlayCostExpr) -> CardDefinition {
    CardDefinition {
        id: id.into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![CardEffect::PlayCost { expr }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn dummy_card(id: &str, kind: CardKind) -> CardDefinition {
    CardDefinition {
        id: id.into(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

/// Build a 2-player game with `custom_cards` included in the card set and
/// `p0_target_ids` guaranteed to be in Player 0's hand.
fn game_with_hand(custom_cards: Vec<CardDefinition>, p0_target_ids: Vec<&str>) -> Game {
    let mut definitions = custom_cards;
    let occ_count = definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count();
    for i in occ_count..14 {
        definitions.push(dummy_card(&format!("DUM_OCC_{i}"), CardKind::Occupation));
    }
    let minor_count = definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count();
    for i in minor_count..14 {
        definitions.push(dummy_card(
            &format!("DUM_MIN_{i}"),
            CardKind::MinorImprovement,
        ));
    }

    let mut p0_occ = Vec::new();
    let mut p0_min = Vec::new();
    let mut p1_occ = Vec::new();
    let mut p1_min = Vec::new();

    for id in &p0_target_ids {
        let def = definitions
            .iter()
            .find(|c| c.id == *id)
            .expect("target card must exist");
        match def.kind {
            CardKind::Occupation => p0_occ.push(def.id.clone()),
            CardKind::MinorImprovement => p0_min.push(def.id.clone()),
            // MultiType rides the minor-improvement channel (D025 gate).
            CardKind::MultiType => p0_min.push(def.id.clone()),
        }
    }
    for def in &definitions {
        if p0_target_ids.contains(&def.id.as_str()) {
            continue;
        }
        match def.kind {
            CardKind::Occupation => {
                if p0_occ.len() < 7 {
                    p0_occ.push(def.id.clone());
                } else if p1_occ.len() < 7 {
                    p1_occ.push(def.id.clone());
                }
            }
            CardKind::MinorImprovement => {
                if p0_min.len() < 7 {
                    p0_min.push(def.id.clone());
                } else if p1_min.len() < 7 {
                    p1_min.push(def.id.clone());
                }
            }
            // MultiType rides the minor-improvement channel (D025 gate).
            CardKind::MultiType => {
                if p0_min.len() < 7 {
                    p0_min.push(def.id.clone());
                } else if p1_min.len() < 7 {
                    p1_min.push(def.id.clone());
                }
            }
        }
    }
    let mut h0 = p0_occ;
    h0.extend(p0_min);
    let mut h1 = p1_occ;
    h1.extend(p1_min);

    let set = CardSet { definitions };
    let cfg = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    Game::with_cards_and_hands(cfg, set, vec![h0, h1]).expect("with_cards_and_hands")
}

fn good_atom(good: Good, amount: u32) -> PlayCostExpr {
    PlayCostExpr::Item {
        item: PlayCostAtom::Good { good, amount },
    }
}

fn animal_atom(animal: Animal, amount: u32) -> PlayCostExpr {
    PlayCostExpr::Item {
        item: PlayCostAtom::Animal { animal, amount },
    }
}

fn return_stable_atom(amount: u32) -> PlayCostExpr {
    PlayCostExpr::Item {
        item: PlayCostAtom::ReturnStable { amount },
    }
}

#[test]
fn v08_one_of_explicit_option_selection_and_bounds() {
    // A004 shape: 2 Food OR 1 Grain
    let card = minor_card(
        "V08_A004",
        PlayCostExpr::OneOf {
            options: vec![good_atom(Good::Food, 2), good_atom(Good::Grain, 1)],
        },
    );

    // Choose option 1 (1 Grain) explicitly even when 2 Food is also affordable.
    let mut g = game_with_hand(vec![card.clone()], vec!["V08_A004"]);
    g.public.players[0].supply.food = 3;
    g.public.players[0].supply.grain = 2;

    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorCostOption {
            card_id: "V08_A004".into(),
            cost_option: 1,
        },
    })
    .expect("option 1 (1 grain) should succeed");

    assert_eq!(g.public.players[0].supply.food, 3);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert!(g.public.players[0]
        .played_cards
        .contains(&"V08_A004".to_string()));

    // Out-of-range option index fails closed.
    let mut g2 = game_with_hand(vec![card.clone()], vec!["V08_A004"]);
    g2.public.players[0].supply.food = 3;
    let err = g2
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorCostOption {
                card_id: "V08_A004".into(),
                cost_option: 2,
            },
        })
        .expect_err("out-of-range cost_option must fail closed");
    assert!(err.contains("cost option"), "unexpected error: {err}");

    // Plain PlayMinor picks the first affordable option (option 1 when food < 2).
    let mut g3 = game_with_hand(vec![card], vec!["V08_A004"]);
    g3.public.players[0].supply.food = 1;
    g3.public.players[0].supply.grain = 1;
    g3.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "V08_A004".into(),
        },
    })
    .expect("plain PlayMinor should pick affordable option 1");
    assert_eq!(g3.public.players[0].supply.food, 1);
    assert_eq!(g3.public.players[0].supply.grain, 0);
}

#[test]
fn v08_nested_all_of_one_of_cartesian_expansion() {
    // C044 shape: (2 Wood OR 2 Clay) + 1 Reed
    let card = minor_card(
        "V08_C044",
        PlayCostExpr::AllOf {
            items: vec![
                PlayCostExpr::OneOf {
                    options: vec![good_atom(Good::Wood, 2), good_atom(Good::Clay, 2)],
                },
                good_atom(Good::Reed, 1),
            ],
        },
    );

    let opts = raw_card_cost_options(&card, 1);
    assert_eq!(opts.len(), 2);
    assert_eq!(opts[0].goods.get(&Good::Wood).copied(), Some(2));
    assert_eq!(opts[0].goods.get(&Good::Reed).copied(), Some(1));
    assert_eq!(opts[1].goods.get(&Good::Clay).copied(), Some(2));
    assert_eq!(opts[1].goods.get(&Good::Reed).copied(), Some(1));

    let mut g = game_with_hand(vec![card], vec!["V08_C044"]);
    g.public.players[0].supply.wood = 2;
    g.public.players[0].supply.clay = 2;
    g.public.players[0].supply.reed = 1;

    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorCostOption {
            card_id: "V08_C044".into(),
            cost_option: 1,
        },
    })
    .expect("option 1 (2 clay + 1 reed) should succeed");
    assert_eq!(g.public.players[0].supply.wood, 2);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);
}

#[test]
fn v08_by_round_bands_and_unplayable_rounds_fail_closed() {
    // A020 shape: rounds 1..=3 -> 1 Grain, rounds 4..=5 -> 1 Grain + 1 Food, round 6+ -> unplayable
    let expr = PlayCostExpr::ByRound {
        bands: vec![
            RoundCostBand {
                min_round: 1,
                max_round: 3,
                cost: Box::new(good_atom(Good::Grain, 1)),
            },
            RoundCostBand {
                min_round: 4,
                max_round: 5,
                cost: Box::new(PlayCostExpr::AllOf {
                    items: vec![good_atom(Good::Grain, 1), good_atom(Good::Food, 1)],
                }),
            },
        ],
    };
    assert_eq!(expand_play_cost_expr(&expr, 1).len(), 1);
    assert_eq!(expand_play_cost_expr(&expr, 4).len(), 1);
    assert!(expand_play_cost_expr(&expr, 6).is_empty());

    let card = minor_card("V08_A020", expr);

    // Round 4: needs 1 grain + 1 food
    let mut g = game_with_hand(vec![card.clone()], vec!["V08_A020"]);
    g.public.round = 4;
    g.public.players[0].supply.grain = 1;
    g.public.players[0].supply.food = 0;
    assert!(
        g.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "V08_A020".into(),
            },
        })
        .is_err(),
        "round 4 without food must fail"
    );
    g.public.players[0].supply.food = 1;
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "V08_A020".into(),
        },
    })
    .expect("round 4 with 1 grain + 1 food should succeed");
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, 0);

    // Round 6: outside all bands -> unplayable
    let mut g6 = game_with_hand(vec![card], vec!["V08_A020"]);
    g6.public.round = 6;
    g6.public.players[0].supply.grain = 5;
    g6.public.players[0].supply.food = 5;
    assert!(
        g6.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "V08_A020".into(),
            },
        })
        .is_err(),
        "round 6 outside bands must fail closed"
    );
}

#[test]
fn v08_animal_cost_pays_from_pasture_without_deleting_empty_pasture() {
    // A009 shape: 1 Sheep
    let card = minor_card("V08_A009", animal_atom(Animal::Sheep, 1));
    let mut g = game_with_hand(vec![card], vec!["V08_A009"]);

    // Add a 1-cell fenced pasture at cell 2 holding 1 sheep.
    for edge in agricola_re_ai::model::cell_edges(2) {
        g.public.players[0].fences.insert(edge);
    }
    g.public.players[0].farm[2].tile = agricola_re_ai::model::Tile::Pasture { id: 0 };
    g.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: Some(Animal::Sheep),
        quantity: 1,
    });

    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "V08_A009".into(),
        },
    })
    .expect("playing 1-sheep card should succeed");

    // Sheep removed, pasture remains intact (empty).
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(g.public.players[0].pastures.len(), 1);
    assert_eq!(g.public.players[0].pastures[0].quantity, 0);
    assert_eq!(g.public.players[0].pastures[0].animal, None);
}

#[test]
fn v08_return_stable_succeeds_when_safe_and_fails_closed_when_orphaning_animal() {
    let card = minor_card("V08_STABLE", return_stable_atom(1));

    // Case 1: Empty unfenced stable at cell 1 -> can be returned cleanly.
    let mut g = game_with_hand(vec![card.clone()], vec!["V08_STABLE"]);
    g.public.players[0].farm[1].stable = true;

    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "V08_STABLE".into(),
        },
    })
    .expect("returning empty stable should succeed");
    assert!(!g.public.players[0].farm[1].stable);

    // Case 2: Unfenced stable holding a sheep -> removing it would orphan the animal -> fail closed.
    let mut g2 = game_with_hand(vec![card], vec!["V08_STABLE"]);
    g2.public.players[0].farm[1].stable = true;
    g2.public.players[0].farm[1].stable_animal = Some(Animal::Sheep);
    assert!(
        g2.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "V08_STABLE".into(),
            },
        })
        .is_err(),
        "returning an occupied stable must fail closed"
    );
    assert!(g2.public.players[0].farm[1].stable);
}

#[test]
fn v08_play_cost_respects_passive_wood_discount() {
    let discount_occ = CardDefinition {
        id: "V08_WOOD_DISC".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ImprovementWoodDiscount(1),
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let card = minor_card(
        "V08_WOOD_OR_CLAY",
        PlayCostExpr::OneOf {
            options: vec![good_atom(Good::Wood, 2), good_atom(Good::Clay, 2)],
        },
    );

    let mut g = game_with_hand(vec![discount_occ, card], vec!["V08_WOOD_OR_CLAY"]);
    g.public.players[0]
        .played_cards
        .push("V08_WOOD_DISC".into());
    g.public.players[0].improvement_wood_discount = 1;
    g.public.players[0].supply.wood = 1;
    g.public.players[0].supply.clay = 0;

    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorCostOption {
            card_id: "V08_WOOD_OR_CLAY".into(),
            cost_option: 0,
        },
    })
    .expect("wood discount should reduce option 0 from 2 wood to 1 wood");
    assert_eq!(g.public.players[0].supply.wood, 0);
}

#[test]
fn v08_play_cost_expr_serde_matches_bga_schema() {
    let json = r#"{
        "type": "by_round",
        "bands": [
            {
                "min_round": 1,
                "max_round": 3,
                "cost": {
                    "type": "one_of",
                    "options": [
                        { "type": "item", "item": { "kind": "good", "good": "grain", "amount": 1 } },
                        { "type": "item", "item": { "kind": "return_stable", "amount": 1 } }
                    ]
                }
            }
        ]
    }"#;
    let parsed: PlayCostExpr = serde_json::from_str(json).expect("deserialize PlayCostExpr");
    let opts = expand_play_cost_expr(&parsed, 2);
    assert_eq!(opts.len(), 2);
    assert_eq!(opts[0].goods.get(&Good::Grain).copied(), Some(1));
    assert_eq!(opts[1].return_stables, 1);
}

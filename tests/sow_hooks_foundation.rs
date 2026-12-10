//! Foundation tests for `before_sow`, `after_sow`, and `sow_unconditional`
//! hooks. Applied cards: A065, A079, A154, C073, E050, E071, E079.

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Crop, Good, Pasture, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn all_band_cards() -> Vec<CardDefinition> {
    let mut all = Vec::new();
    all.extend(verified_band_a_cards());
    all.extend(verified_band_b_cards());
    all.extend(verified_band_c_cards());
    all.extend(verified_band_d_cards());
    all.extend(verified_band_e_cards());
    all
}

fn new_game_with_cards(players: usize, card_ids: &[&str], round: u8) -> Game {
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
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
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
            players,
            seed: 42,
            ..Config::default()
        },
        set,
        hands,
    )
    .expect("new game");
    while g.public.round < round {
        g.start_round().expect("advance round");
    }
    if !g.public.revealed.contains(&RoundCard::GrainUtilization) {
        g.public.revealed.push(RoundCard::GrainUtilization);
    }
    g.public.active_player = 0;
    g.public.start_player = 0;
    g
}

fn mark_played(g: &mut Game, seat: usize, card_id: &str) {
    g.cards.hands[seat].retain(|c| c != card_id);
    if !g.public.players[seat]
        .played_cards
        .iter()
        .any(|c| c == card_id)
    {
        g.public.players[seat]
            .played_cards
            .push(card_id.to_string());
    }
}

fn add_empty_field(g: &mut Game, seat: usize, cell: usize) {
    g.public.players[seat].farm[cell].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
}

#[test]
fn a065_grants_grain_before_sow_and_unlocks_zero_grain_sow() {
    let mut g = new_game_with_cards(2, &["A065"], 1);
    mark_played(&mut g, 0, "A065");
    add_empty_field(&mut g, 0, 0);
    g.public.players[0].supply.grain = 0;
    g.public.players[0].supply.vegetable = 0;

    // A065 unlocks GrainUtilization even with 0 grain in supply.
    assert!(g.legal_spaces().contains(&Space::GrainUtilization));

    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 0,
                crop: Crop::Grain,
            }],
            bake: 0,
        },
    })
    .expect("sow with A065 grain");

    // 0 + 1 (A065) - 1 (sown) = 0 grain in supply; field has 3 grain.
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(
        g.public.players[0].farm[0].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
}

#[test]
fn a065_does_not_trigger_on_non_sow_space() {
    let mut g = new_game_with_cards(2, &["A065"], 1);
    mark_played(&mut g, 0, "A065");
    g.public.players[0].supply.grain = 0;

    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("forest");
    assert_eq!(g.public.players[0].supply.grain, 0);
}

#[test]
fn a079_triggers_on_unconditional_vegetable_sow_only() {
    // 1. Unconditional sow with vegetable -> +1 clay, +1 stone.
    let mut g = new_game_with_cards(2, &["A079"], 1);
    mark_played(&mut g, 0, "A079");
    add_empty_field(&mut g, 0, 0);
    g.public.players[0].supply.vegetable = 1;
    let clay0 = g.public.players[0].supply.clay;
    let stone0 = g.public.players[0].supply.stone;

    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 0,
                crop: Crop::Vegetable,
            }],
            bake: 0,
        },
    })
    .expect("sow veg");

    assert_eq!(g.public.players[0].supply.clay, clay0 + 1);
    assert_eq!(g.public.players[0].supply.stone, stone0 + 1);

    // 2. Grain-only sow -> does not trigger.
    let mut g2 = new_game_with_cards(2, &["A079"], 1);
    mark_played(&mut g2, 0, "A079");
    add_empty_field(&mut g2, 0, 0);
    g2.public.players[0].supply.grain = 1;
    let clay2 = g2.public.players[0].supply.clay;
    let stone2 = g2.public.players[0].supply.stone;

    g2.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 0,
                crop: Crop::Grain,
            }],
            bake: 0,
        },
    })
    .expect("sow grain");

    assert_eq!(g2.public.players[0].supply.clay, clay2);
    assert_eq!(g2.public.players[0].supply.stone, stone2);

    // 3. Conditional card-granted SowAction with vegetable -> does not trigger A079.
    let mut g3 = new_game_with_cards(2, &["A079"], 1);
    mark_played(&mut g3, 0, "A079");
    add_empty_field(&mut g3, 0, 0);
    g3.public.players[0].supply.vegetable = 1;
    let clay3 = g3.public.players[0].supply.clay;
    let stone3 = g3.public.players[0].supply.stone;
    let hash = g3.state_hash();
    g3.pending = Some(PendingDecision::new(
        1,
        0,
        PendingKind::SowAction {
            source_card: "A115".into(),
            valid_sites: vec![0],
        },
        hash,
        serde_json::json!({"card": "A115"}),
    ));
    g3.resolve_pending(PendingResolution::SowAction {
        plantings: vec![Plant {
            cell: 0,
            crop: Crop::Vegetable,
        }],
    })
    .expect("resolve conditional sow");

    assert_eq!(g3.public.players[0].supply.clay, clay3);
    assert_eq!(g3.public.players[0].supply.stone, stone3);
}

#[test]
fn a154_offers_grain_gift_before_other_player_sow() {
    // Accept gift: owner (seat 1) gives 1 grain to actor (seat 0) for +1 bonus point.
    let mut g = new_game_with_cards(2, &["A154"], 1);
    mark_played(&mut g, 1, "A154");
    add_empty_field(&mut g, 0, 0);
    g.public.players[0].supply.grain = 1;
    g.public.players[1].supply.grain = 1;
    let bp_before = g.public.players[1].bonus_points;

    let tr = g
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 0,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pause for A154");
    match tr {
        Transition::Paused(p) => {
            assert_eq!(p.player, 1);
            assert!(matches!(
                p.kind,
                PendingKind::BeforeOtherPlayerSowGift {
                    good: Good::Grain,
                    amount: 1,
                    bonus_points: 1,
                    ..
                }
            ));
        }
        other => panic!("expected Paused for A154, got {other:?}"),
    }

    let tr2 = g
        .resolve_pending_and_resume(PendingResolution::BeforeOtherPlayerSowGift { give: true })
        .expect("resume after A154 accept");
    assert!(matches!(tr2, Transition::Completed));
    assert_eq!(g.public.players[1].supply.grain, 0);
    assert_eq!(g.public.players[1].bonus_points, bp_before + 1);
    // Actor received +1 grain and spent 1 grain to sow -> net 1 grain remaining.
    assert_eq!(g.public.players[0].supply.grain, 1);
}

#[test]
fn c073_grants_grain_through_round_10_and_choice_from_round_11() {
    // Round 5: immediate +1 grain, no pause.
    let mut g = new_game_with_cards(2, &["C073"], 5);
    mark_played(&mut g, 0, "C073");
    add_empty_field(&mut g, 0, 0);
    g.public.players[0].supply.grain = 1;

    let tr = g
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 0,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("round 5 sow");
    assert!(matches!(tr, Transition::Completed));
    // 1 - 1 (sown) + 1 (C073) = 1 grain.
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.vegetable, 0);

    // Round 12: pauses on ChooseGain (1 grain OR 1 vegetable); choose vegetable.
    let mut g12 = new_game_with_cards(2, &["C073"], 12);
    mark_played(&mut g12, 0, "C073");
    add_empty_field(&mut g12, 0, 0);
    g12.public.players[0].supply.grain = 1;

    let tr12 = g12
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 0,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("round 12 sow");
    match tr12 {
        Transition::Paused(p) => {
            assert_eq!(p.player, 0);
            assert!(matches!(p.kind, PendingKind::ChooseGain { .. }));
        }
        other => panic!("expected ChooseGain pause for C073 in round 12, got {other:?}"),
    }

    let tr_done = g12
        .resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: agricola_re_ai::pending::GainOption {
                good: Good::Vegetable,
                amount: 1,
            },
        })
        .expect("choose vegetable");
    assert!(matches!(tr_done, Transition::Completed));
    assert_eq!(g12.public.players[0].supply.grain, 0);
    assert_eq!(g12.public.players[0].supply.vegetable, 1);
}

#[test]
fn e050_grants_food_per_distinct_crop_type_sown() {
    // One crop type (2 grain fields) -> +1 food.
    let mut g = new_game_with_cards(2, &["E050"], 1);
    mark_played(&mut g, 0, "E050");
    add_empty_field(&mut g, 0, 0);
    add_empty_field(&mut g, 0, 1);
    g.public.players[0].supply.grain = 2;
    let food0 = g.public.players[0].supply.food;

    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![
                Plant {
                    cell: 0,
                    crop: Crop::Grain,
                },
                Plant {
                    cell: 1,
                    crop: Crop::Grain,
                },
            ],
            bake: 0,
        },
    })
    .expect("sow grain only");
    assert_eq!(g.public.players[0].supply.food, food0 + 1);

    // Two crop types (grain + vegetable) -> +2 food.
    let mut g2 = new_game_with_cards(2, &["E050"], 1);
    mark_played(&mut g2, 0, "E050");
    add_empty_field(&mut g2, 0, 0);
    add_empty_field(&mut g2, 0, 1);
    g2.public.players[0].supply.grain = 1;
    g2.public.players[0].supply.vegetable = 1;
    let food2 = g2.public.players[0].supply.food;

    g2.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![
                Plant {
                    cell: 0,
                    crop: Crop::Grain,
                },
                Plant {
                    cell: 1,
                    crop: Crop::Vegetable,
                },
            ],
            bake: 0,
        },
    })
    .expect("sow both types");
    assert_eq!(g2.public.players[0].supply.food, food2 + 2);
}

#[test]
fn e071_adds_extra_good_only_to_fields_adjacent_to_pasture() {
    let mut g = new_game_with_cards(2, &["E071"], 1);
    mark_played(&mut g, 0, "E071");
    // Pasture at cell 12 (row 2, col 2) with legal border fences.
    // Connected fields at cell 7 (row 1, col 2: orthogonally adjacent to 12)
    // and cell 8 (row 1, col 3: adjacent to 7, NOT orthogonally adjacent to 12).
    g.public.players[0].farm[12].tile = Tile::Pasture { id: 0 };
    g.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![12],
        animal: None,
        quantity: 0,
    });
    g.public.players[0].fences = agricola_re_ai::model::pasture_border(&[12]);
    add_empty_field(&mut g, 0, 7);
    add_empty_field(&mut g, 0, 8);
    g.public.players[0].supply.grain = 2;

    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![
                Plant {
                    cell: 7,
                    crop: Crop::Grain,
                },
                Plant {
                    cell: 8,
                    crop: Crop::Grain,
                },
            ],
            bake: 0,
        },
    })
    .expect("sow adjacent and non-adjacent");

    // Cell 7 (adjacent to pasture) gets 3 + 1 = 4 grain; cell 8 gets standard 3 grain.
    assert_eq!(
        g.public.players[0].farm[7].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 4,
        }
    );
    assert_eq!(
        g.public.players[0].farm[8].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
}

#[test]
fn e079_grants_one_stone_after_sowing_at_least_one_field() {
    let mut g = new_game_with_cards(2, &["E079"], 1);
    mark_played(&mut g, 0, "E079");
    add_empty_field(&mut g, 0, 0);
    g.public.players[0].supply.grain = 1;
    let stone0 = g.public.players[0].supply.stone;

    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 0,
                crop: Crop::Grain,
            }],
            bake: 0,
        },
    })
    .expect("sow grain");
    assert_eq!(g.public.players[0].supply.stone, stone0 + 1);
}

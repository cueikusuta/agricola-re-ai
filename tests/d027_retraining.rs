//! Scenario tests for D027 再教育 (Retraining) and the shared
//! major-improvement identity exchange foundation.
//!
//! Printed rules (Agricola Revised Edition 2016 / BGA Wiki ?p=2894):
//! - Minor Improvement, cost 1 food, prerequisite 1 occupation, 1 point.
//! - At the end of each turn in which you renovate, you can exchange your
//!   Joinery for the Pottery or your Pottery for the Basketmaker's Workshop.
//! - Swaps the owned improvement with the market copy without paying cost and
//!   without firing `ImprovementPlayed`.

use agricola_re_ai::cards::{verified_band_d_cards, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Config, Game, Good, House, Improvement, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

const SEED: u64 = 0xD027_2026;

fn build_d027_game(revealed_round1: RoundCard) -> Game {
    let registry = build_default_registry().expect("default registry");
    let full_set = registry.to_card_set();
    let all_defs = &full_set.definitions;
    let mut minors: Vec<String> = vec!["D027".to_string()];
    let mut occs: Vec<String> = Vec::new();
    for def in all_defs {
        match def.kind {
            CardKind::MinorImprovement => {
                if def.id != "D027" && minors.len() < 14 {
                    minors.push(def.id.clone());
                }
            }
            CardKind::Occupation => {
                if occs.len() < 14 {
                    occs.push(def.id.clone());
                }
            }
        }
    }
    let hand0: Vec<String> = minors[0..7]
        .iter()
        .chain(occs[0..7].iter())
        .cloned()
        .collect();
    let hand1: Vec<String> = minors[7..14]
        .iter()
        .chain(occs[7..14].iter())
        .cloned()
        .collect();
    let defs: Vec<_> = hand0
        .iter()
        .chain(hand1.iter())
        .map(|id| {
            all_defs
                .iter()
                .find(|d| &d.id == id)
                .cloned()
                .expect("definition in registry")
        })
        .collect();
    let set = CardSet { definitions: defs };
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: SEED,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
        0,
    )
    .expect("game created");

    if game.public.revealed[0] != revealed_round1 {
        if let Some(idx) = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == revealed_round1)
        {
            let original = game.public.revealed[0];
            game.public.revealed[0] = revealed_round1;
            game.hidden_round_deck[idx] = original;
        }
    }
    game
}

fn give_one_occupation(game: &mut Game) {
    let occ = game.cards.hands[0]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .cloned()
        .unwrap();
    game.cards.hands[0].retain(|id| id != &occ);
    game.public.players[0].played_cards.push(occ);
}

fn play_d027(game: &mut Game) {
    give_one_occupation(game);
    game.public.players[0].supply.food = 1;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D027".to_string(),
        },
    })
    .expect("playing D027 with 1 food and 1 occupation must succeed");
    assert_eq!(game.public.players[0].card_points, 1);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("opponent acts");
}

fn give_major_to_player(game: &mut Game, player_idx: usize, imp: Improvement) {
    let pos = game
        .public
        .improvement_market
        .iter()
        .position(|&x| x == imp)
        .expect("improvement in market");
    let taken = game.public.improvement_market.remove(pos);
    game.public.players[player_idx].improvements.push(taken);
}

#[test]
fn d027_is_reachable_in_default_registry_and_band_d() {
    assert!(verified_band_d_cards().iter().any(|c| c.id == "D027"));
    let registry = build_default_registry().expect("default registry");
    let full_set = registry.to_card_set();
    let def = full_set
        .definitions
        .iter()
        .find(|c| c.id == "D027")
        .expect("D027 must be in default registry");
    assert_eq!(def.kind, CardKind::MinorImprovement);
    assert_eq!(def.cost, vec![(Good::Food, 1)]);
    assert_eq!(def.points, 1);
}

#[test]
fn d027_enforces_cost_and_occupation_prerequisite() {
    let mut game = build_d027_game(RoundCard::HouseRedevelopment);
    game.public.players[0].supply.food = 1;
    assert!(
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D027".to_string(),
            },
        })
        .is_err(),
        "D027 must require 1 occupation"
    );

    let mut game2 = build_d027_game(RoundCard::HouseRedevelopment);
    give_one_occupation(&mut game2);
    game2.public.players[0].supply.food = 0;
    assert!(
        game2
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "D027".to_string(),
                },
            })
            .is_err(),
        "D027 must cost 1 food"
    );
}

#[test]
fn d027_exchanges_joinery_for_pottery_after_renovation() {
    let mut game = build_d027_game(RoundCard::HouseRedevelopment);
    play_d027(&mut game);
    give_major_to_player(&mut game, 0, Improvement::Joinery);

    // Give resources for Wood -> Clay renovation (2 clay + 1 reed).
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    let transition = game
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovation succeeds");

    let Transition::Paused(pending) = transition else {
        panic!("D027 must pause after renovation, got {transition:?}");
    };
    let PendingKind::ExchangeImprovement {
        source_card,
        options,
    } = &pending.kind
    else {
        panic!("expected ExchangeImprovement, got {:?}", pending.kind);
    };
    assert_eq!(source_card, "D027");
    assert_eq!(options, &vec![(Improvement::Joinery, Improvement::Pottery)]);

    let outcome = game
        .resolve_pending_and_resume(PendingResolution::ExchangeImprovement { choice: Some(0) })
        .expect("resolving exchange succeeds");
    assert_eq!(outcome, Transition::Completed);

    let p = &game.public.players[0];
    assert_eq!(p.house, House::Clay);
    assert!(p.improvements.contains(&Improvement::Pottery));
    assert!(!p.improvements.contains(&Improvement::Joinery));
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Joinery));
    assert!(!game
        .public
        .improvement_market
        .contains(&Improvement::Pottery));
    game.validate()
        .expect("invariants hold after improvement exchange");
}

#[test]
fn d027_exchanges_pottery_for_basketry_and_allows_decline() {
    // 1. Accept Pottery -> Basketry on FarmRedevelopment
    let mut game = build_d027_game(RoundCard::FarmRedevelopment);
    play_d027(&mut game);
    give_major_to_player(&mut game, 0, Improvement::Pottery);
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    let Transition::Paused(pending) = game
        .apply_with_plans(
            Action {
                space: Space::FarmRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("FarmRedevelopment renovation succeeds")
    else {
        panic!("expected D027 pause");
    };
    let PendingKind::ExchangeImprovement { options, .. } = &pending.kind else {
        panic!("expected ExchangeImprovement");
    };
    assert_eq!(
        options,
        &vec![(Improvement::Pottery, Improvement::Basketry)]
    );
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::ExchangeImprovement { choice: Some(0) })
            .expect("Pottery -> Basketry succeeds"),
        Transition::Completed
    );
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Basketry));
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Pottery));

    // 2. Decline leaves Pottery owned and Basketry in market.
    let mut game2 = build_d027_game(RoundCard::HouseRedevelopment);
    play_d027(&mut game2);
    give_major_to_player(&mut game2, 0, Improvement::Pottery);
    game2.public.players[0].supply.clay = 2;
    game2.public.players[0].supply.reed = 1;
    let Transition::Paused(_) = game2
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovation succeeds")
    else {
        panic!("expected D027 pause");
    };
    assert_eq!(
        game2
            .resolve_pending_and_resume(PendingResolution::ExchangeImprovement { choice: None })
            .expect("declining succeeds"),
        Transition::Completed
    );
    assert!(game2.public.players[0]
        .improvements
        .contains(&Improvement::Pottery));
    assert!(game2
        .public
        .improvement_market
        .contains(&Improvement::Basketry));
}

#[test]
fn d027_fires_when_joinery_built_in_same_renovation_turn_and_skips_if_target_taken() {
    // 1. Renovate + build Joinery in the same HouseRedevelopment turn -> D027 offers Joinery -> Pottery at turn end.
    let mut game = build_d027_game(RoundCard::HouseRedevelopment);
    play_d027(&mut game);
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 2;

    let Transition::Paused(pending) = game
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: Some(Improvement::Joinery),
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovate + build Joinery succeeds")
    else {
        panic!(
            "D027 must fire at end of renovation turn even when Joinery was built in the same turn"
        );
    };
    let PendingKind::ExchangeImprovement { options, .. } = &pending.kind else {
        panic!("expected ExchangeImprovement");
    };
    assert_eq!(options, &vec![(Improvement::Joinery, Improvement::Pottery)]);
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::ExchangeImprovement { choice: Some(0) })
            .expect("exchange succeeds"),
        Transition::Completed
    );
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Pottery));

    // 2. If Pottery is already owned by the opponent, Joinery -> Pottery is unavailable -> no pause.
    let mut game2 = build_d027_game(RoundCard::HouseRedevelopment);
    play_d027(&mut game2);
    give_major_to_player(&mut game2, 0, Improvement::Joinery);
    give_major_to_player(&mut game2, 1, Improvement::Pottery);
    game2.public.players[0].supply.clay = 2;
    game2.public.players[0].supply.reed = 1;

    let t = game2
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovation succeeds");
    assert_eq!(
        t,
        Transition::Completed,
        "must not offer exchange when target improvement is already owned by another player"
    );
    assert!(game2.public.players[0]
        .improvements
        .contains(&Improvement::Joinery));
}

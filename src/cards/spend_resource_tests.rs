//! End-to-end tests for the reusable `operation: spend_resource` foundation
//! and its initial verified batch of 8 solo-unlock cards:
//! A030, A138, A147, A166, A168, C082, C098, D108.
use super::*;
use crate::breeding::BreedingPlan;
use crate::engine::{Action, Detail};
use crate::harvest::FeedingPlan;
use crate::model::{
    Animal, Config, Crop, Game, Good, Improvement, Pasture, Player, RoundCard, Space, Tile,
};
use crate::pending::{PendingKind, PendingResolution, Transition};
use crate::registry::build_default_registry;

fn card_def(id: &str) -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .chain(verified_band_c_cards())
        .chain(verified_band_d_cards())
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("card {id} must be defined in band pools"))
}

fn game_with_card(players: usize, card_id: &str) -> (Game, usize) {
    let def = card_def(card_id);
    let mut definitions = vec![def];
    // Pad with inert filler cards so CardSet::validate (7 occ + 7 minor per player)
    // and full save/load round-trips work end to end.
    let needed = players * 7 + 2;
    for i in 0..needed {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("PAD_OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("PAD_MIN_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };
    let mut hands = vec![vec![]; players];
    for (p, hand) in hands.iter_mut().enumerate().take(players) {
        for j in 0..7 {
            let idx = p * 7 + j;
            hand.push(format!("PAD_OCC_{idx}"));
            hand.push(format!("PAD_MIN_{idx}"));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.cards.undealt.retain(|c| c != card_id);
    game.public.players[0].played_cards.push(card_id.to_owned());
    game.public.players[0].card_points += card_def(card_id).points;
    (game, 0)
}

#[test]
fn registry_registers_all_eight_spend_resource_cards() {
    let registry = build_default_registry().expect("default registry must build");
    for id in [
        "A030", "A138", "A147", "A166", "A168", "C082", "C098", "D108",
    ] {
        assert!(
            registry.get_by_external(id).is_some(),
            "card {id} must be registered in default registry"
        );
    }
}

#[test]
fn c082_hardware_store_accept_decline_unaffordable_and_save_resume() {
    // Accept: DayLaborer grants +2 food, then C082 spends 2 food for 1 wood/clay/reed/stone.
    let (mut game, p0) = game_with_card(2, "C082");
    game.public.players[p0].supply.food = 0;
    let action = Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    };
    let transition = game.apply_with_decisions(action.clone()).unwrap();
    let Transition::Paused(decision) = transition else {
        panic!("expected PendingKind::SpendResource pause for C082");
    };
    match &decision.kind {
        PendingKind::SpendResource {
            source_card,
            options,
            optional,
        } => {
            assert_eq!(source_card, "C082");
            assert!(*optional);
            assert_eq!(options.len(), 1);
            assert_eq!(options[0].costs, vec![(Good::Food, 2)]);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    // Accept on a clone: spends 2 food, gains 1 wood/clay/reed/stone.
    let mut accepted = game.clone();
    assert_eq!(
        accepted
            .resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(0),
            })
            .unwrap(),
        Transition::Completed
    );
    let p = &accepted.public.players[p0];
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.supply.wood, 1);
    assert_eq!(p.supply.clay, 1);
    assert_eq!(p.supply.reed, 1);
    assert_eq!(p.supply.stone, 1);

    // Genuine end-to-end save_json/load_json/resume from turn 0 (no manual state mutation).
    let mut definitions = vec![card_def("C082")];
    for i in 0..16 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("SAVE_OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("SAVE_MIN_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let mut hands = vec![vec![], vec![]];
    hands[0].push("C082".to_owned());
    for j in 0..6 {
        hands[0].push(format!("SAVE_MIN_{j}"));
    }
    for j in 0..7 {
        hands[0].push(format!("SAVE_OCC_{j}"));
        hands[1].push(format!("SAVE_OCC_{}", j + 7));
        hands[1].push(format!("SAVE_MIN_{}", j + 7));
    }
    let mut e2e = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 99,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    // Round 1: P0 gathers wood (Forest) + clay (ClayPit); P1 takes GrainSeeds + Fishing.
    e2e.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    e2e.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    e2e.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    e2e.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();
    // Round 2: P0 plays C082 via MeetingPlace, P1 takes ReedBank, P0 takes DayLaborer -> pauses!
    e2e.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C082".to_owned(),
        },
    })
    .unwrap();
    e2e.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    let tr = e2e
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(tr, Transition::Paused(_)));
    let saved = e2e.save_json().unwrap();
    let mut restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.state_hash(), e2e.state_hash());
    assert_eq!(restored.integrity_hash(), e2e.integrity_hash());
    assert_eq!(
        restored
            .resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(0),
            })
            .unwrap(),
        Transition::Completed
    );
    assert_eq!(restored.public.players[0].supply.stone, 1);
    assert_eq!(restored.public.players[0].supply.reed, 1);

    // Decline on original paused game: keep the 2 food from DayLaborer, gain 0 building goods.
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
            .unwrap(),
        Transition::Completed
    );
    let p = &game.public.players[p0];
    assert_eq!(p.supply.food, 2);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.reed, 0);
    assert_eq!(p.supply.stone, 0);

    // One-shot headless `apply` uses default_resolution (decline) without stalling.
    let (mut headless, hp0) = game_with_card(2, "C082");
    headless.public.players[hp0].supply.food = 0;
    headless.apply(action).unwrap();
    assert!(!headless.has_pending());
    assert_eq!(headless.public.players[hp0].supply.food, 2);
    assert_eq!(headless.public.players[hp0].supply.wood, 0);
}

#[test]
fn a138_harpooner_scales_food_by_family_size_and_respects_wood_cost() {
    let (mut game, p0) = game_with_card(3, "A138");
    game.public.players[p0].family = 4;
    game.public.players[p0].supply.wood = 1;
    game.public.players[p0].supply.food = 0;
    game.public.players[p0].supply.reed = 0;
    let fishing_accum = *game.public.accumulations.get(&Space::Fishing).unwrap_or(&0);

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(tr, Transition::Paused(_)));
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
        })
        .unwrap(),
        Transition::Completed
    );
    let p = &game.public.players[p0];
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 1);
    assert_eq!(p.supply.food, fishing_accum + 4);

    // Without wood, Fishing completes immediately with no pending decision.
    let (mut no_wood, np0) = game_with_card(3, "A138");
    no_wood.public.players[np0].supply.wood = 0;
    let tr2 = no_wood
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(tr2, Transition::Completed);
    assert_eq!(no_wood.public.players[np0].supply.reed, 0);
}

#[test]
fn a147_animal_dealer_matches_each_market_species() {
    for (round_card, space, animal) in [
        (RoundCard::SheepMarket, Space::SheepMarket, Animal::Sheep),
        (RoundCard::PigMarket, Space::PigMarket, Animal::Boar),
        (RoundCard::CattleMarket, Space::CattleMarket, Animal::Cattle),
    ] {
        let (mut game, p0) = game_with_card(3, "A147");
        if !game.public.revealed.contains(&round_card) {
            game.public.revealed.push(round_card);
        }
        game.public.animal_accumulations.insert(space, 1);
        game.public.players[p0].supply.food = 1;
        // Provide 2 unfenced stables so both market + bonus animal fit cleanly
        // without violating fence/pasture farm invariants.
        game.public.players[p0].farm[2].stable = true;
        game.public.players[p0].farm[3].stable = true;
        let tr = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::Animals(crate::engine::AnimalPlan {
                    animal,
                    to_pastures: vec![],
                    to_stables: vec![2],
                    to_cards: vec![],
                    pet: false,
                    cook: 0,
                    discard: 0,
                }),
            })
            .unwrap();
        let Transition::Paused(decision) = tr else {
            panic!("expected SpendResource pause for A147 on {space:?}");
        };
        match &decision.kind {
            PendingKind::SpendResource {
                source_card,
                options,
                ..
            } => {
                assert_eq!(source_card, "A147");
                assert_eq!(options[0].gain_animal, Some((animal, 1)));
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(0),
            })
            .unwrap(),
            Transition::Completed
        );
        assert_eq!(game.public.players[p0].supply.food, 0);
        assert_eq!(game.public.players[p0].animal_count(animal), 2);
    }
}

#[test]
fn a168_animal_teacher_offers_only_affordable_tiers_on_lessons() {
    // With 1 food remaining after Lessons: sheep (0 food) and boar (1 food) are offered,
    // cattle (2 food) is not.
    let (mut game, p0) = game_with_card(4, "A168");
    game.public.players[p0].farm[2].stable = true;
    // Put a dummy occupation in hand so Lessons can be used.
    let dummy = CardDefinition {
        use_limit: None,
        id: "DUMMY_OCC".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut defs = game.card_set.definitions.clone();
    defs.push(dummy);
    game.card_set = std::sync::Arc::new(CardSet { definitions: defs });
    game.cards.hands[p0].push("DUMMY_OCC".to_owned());
    // A168 is already played, so playing a 2nd occupation on Lessons costs 1 food;
    // give 2 food so 1 food remains for A168.
    game.public.players[p0].supply.food = 2;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "DUMMY_OCC".to_owned(),
            },
        })
        .unwrap();
    let Transition::Paused(decision) = tr else {
        panic!("expected SpendResource pause for A168");
    };
    match &decision.kind {
        PendingKind::SpendResource { options, .. } => {
            assert_eq!(options.len(), 2, "0-food sheep and 1-food boar affordable");
            assert_eq!(options[0].gain_animal, Some((Animal::Sheep, 1)));
            assert_eq!(options[1].gain_animal, Some((Animal::Boar, 1)));
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(1),
        })
        .unwrap(),
        Transition::Completed
    );
    assert_eq!(game.public.players[p0].supply.food, 0);
    assert_eq!(game.public.players[p0].animal_count(Animal::Boar), 1);
}

#[test]
fn a030_baking_sheet_prerequisite_and_after_bake_trigger() {
    let set = CardSet {
        definitions: vec![card_def("A030")],
    };
    let a030 = &set.definitions[0];
    let mut p = Player::new(0, 0);
    // Empty farm / vegetable field / empty field all satisfy grain_field_count == 0.
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    assert!(can_play(&set, a030, &p, 1, 0));
    // Sowing a grain field blocks playing A030.
    p.farm[4].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    assert!(!can_play(&set, a030, &p, 1, 0));

    // After Bake Bread action: spend 1 extra grain -> +2 food, +1 bonus_points.
    let (mut game, p0) = game_with_card(2, "A030");
    game.public.players[p0]
        .improvements
        .push(Improvement::Fireplace2);
    game.public.players[p0].supply.grain = 2;
    game.public.players[p0].supply.food = 0;
    if !game.public.revealed.contains(&RoundCard::GrainUtilization) {
        game.public.revealed.push(RoundCard::GrainUtilization);
    }
    let tr = game
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .unwrap();
    let Transition::Paused(decision) = tr else {
        panic!("expected SpendResource pause for A030 after bake bread");
    };
    match &decision.kind {
        PendingKind::SpendResource {
            source_card,
            options,
            ..
        } => {
            assert_eq!(source_card, "A030");
            assert_eq!(options[0].costs, vec![(Good::Grain, 1)]);
            assert_eq!(options[0].gain_goods, vec![(Good::Food, 2)]);
            assert_eq!(options[0].gain_points, 1);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
        })
        .unwrap(),
        Transition::Completed
    );
    let p = &game.public.players[p0];
    assert_eq!(p.supply.grain, 0, "1 baked + 1 spent by A030");
    assert_eq!(p.supply.food, 4, "2 from Fireplace2 + 2 from A030");
    assert_eq!(p.bonus_points, 1);
}

#[test]
fn a166_haydryer_buys_cattle_at_harvest_start_with_pasture_discount() {
    // 2 pastures -> cost is max(0, 4 - 2) = 2 food.
    let (mut game, p0) = game_with_card(4, "A166");
    game.public.round = 4;
    game.public.players[p0].supply.food = 6;
    game.public.players[p0].pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: None,
        quantity: 0,
    });
    game.public.players[p0].pastures.push(Pasture {
        id: 1,
        cells: vec![3],
        animal: None,
        quantity: 0,
    });
    let mut plan0 = FeedingPlan::default();
    plan0.spend_choices.insert("A166".to_owned(), 0);
    let feeding = vec![
        plan0,
        FeedingPlan::default(),
        FeedingPlan::default(),
        FeedingPlan::default(),
    ];
    let breeding = (0..4)
        .map(|i| BreedingPlan::simple(&game.public.players[i]))
        .collect::<Vec<_>>();
    game.harvest(&feeding, &breeding).unwrap();
    // 6 food - 2 (A166) - 4 (feed 2 family) = 0 food, 1 cattle gained.
    assert_eq!(game.public.players[p0].animal_count(Animal::Cattle), 1);
    assert_eq!(game.public.players[p0].supply.food, 0);
    assert_eq!(game.public.players[p0].begging, 0);

    // 4 pastures -> cost floors at 0 food!
    let (mut free_game, fp0) = game_with_card(4, "A166");
    free_game.public.round = 4;
    free_game.public.players[fp0].supply.food = 4;
    for id in 0..4u8 {
        free_game.public.players[fp0].pastures.push(Pasture {
            id,
            cells: vec![usize::from(id) + 2],
            animal: None,
            quantity: 0,
        });
    }
    let mut fplan0 = FeedingPlan::default();
    fplan0.spend_choices.insert("A166".to_owned(), 0);
    let ffeeding = vec![
        fplan0,
        FeedingPlan::default(),
        FeedingPlan::default(),
        FeedingPlan::default(),
    ];
    let fbreeding = (0..4)
        .map(|i| BreedingPlan::simple(&free_game.public.players[i]))
        .collect::<Vec<_>>();
    free_game.harvest(&ffeeding, &fbreeding).unwrap();
    assert_eq!(
        free_game.public.players[fp0].animal_count(Animal::Cattle),
        1
    );
    assert_eq!(free_game.public.players[fp0].supply.food, 0);
    assert_eq!(free_game.public.players[fp0].begging, 0);
}

#[test]
fn c098_cube_cutter_on_play_wood_and_harvest_field_phase_spend() {
    let set = CardSet {
        definitions: vec![card_def("C098")],
    };
    let mut hand = vec!["C098".to_owned()];
    let mut p = Player::new(0, 0);
    play(&set, &mut hand, &mut p, "C098", CardKind::Occupation, 1, 0).unwrap();
    assert_eq!(p.supply.wood, 1, "C098 grants 1 wood on play");

    let (mut game, p0) = game_with_card(2, "C098");
    game.public.round = 4;
    game.public.players[p0].supply.wood = 1;
    game.public.players[p0].supply.food = 5;
    let mut plan0 = FeedingPlan::default();
    plan0
        .harvest_exchanges
        .push(crate::harvest::HarvestExchangeChoice {
            card_id: "C098".to_owned(),
            option_index: 0,
            times: 1,
        });
    let feeding = vec![plan0, FeedingPlan::default()];
    let breeding = vec![
        BreedingPlan::simple(&game.public.players[0]),
        BreedingPlan::simple(&game.public.players[1]),
    ];
    game.harvest(&feeding, &breeding).unwrap();
    assert_eq!(game.public.players[p0].supply.wood, 0);
    assert_eq!(
        game.public.players[p0].supply.food, 0,
        "1 spent by C098 + 4 fed"
    );
    assert_eq!(game.public.players[p0].bonus_points, 1);
    assert_eq!(game.public.players[p0].begging, 0);
}

#[test]
fn d108_stone_carver_converts_stone_to_food_before_feeding() {
    let (mut game, p0) = game_with_card(2, "D108");
    game.public.round = 4;
    game.public.players[p0].supply.stone = 2;
    game.public.players[p0].supply.food = 1;
    let mut plan0 = FeedingPlan::default();
    plan0
        .harvest_exchanges
        .push(crate::harvest::HarvestExchangeChoice {
            card_id: "D108".to_owned(),
            option_index: 0,
            times: 1,
        });
    let feeding = vec![plan0, FeedingPlan::default()];
    let breeding = vec![
        BreedingPlan::simple(&game.public.players[0]),
        BreedingPlan::simple(&game.public.players[1]),
    ];
    game.harvest(&feeding, &breeding).unwrap();
    // 1 stone -> 3 food, plus 1 existing food = 4 food to feed 2 family with 0 begging!
    assert_eq!(game.public.players[p0].supply.stone, 1);
    assert_eq!(game.public.players[p0].supply.food, 0);
    assert_eq!(game.public.players[p0].begging, 0);

    // Without stone, plan choice is a safe no-op.
    let (mut no_stone, np0) = game_with_card(2, "D108");
    no_stone.public.round = 4;
    no_stone.public.players[np0].supply.stone = 0;
    no_stone.public.players[np0].supply.food = 4;
    let mut nplan0 = FeedingPlan::default();
    nplan0
        .harvest_exchanges
        .push(crate::harvest::HarvestExchangeChoice {
            card_id: "D108".to_owned(),
            option_index: 0,
            times: 1,
        });
    let nfeeding = vec![nplan0, FeedingPlan::default()];
    let nbreeding = vec![
        BreedingPlan::simple(&no_stone.public.players[0]),
        BreedingPlan::simple(&no_stone.public.players[1]),
    ];
    no_stone.harvest(&nfeeding, &nbreeding).unwrap();
    assert_eq!(no_stone.public.players[np0].supply.stone, 0);
    assert_eq!(no_stone.public.players[np0].supply.food, 0);
    assert_eq!(no_stone.public.players[np0].begging, 0);
}

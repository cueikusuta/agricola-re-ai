//! End-to-end tests for the reusable `operation: spend_resource` foundation.
//!
//! The eight verified-batch cards (A030, A138, A147, A166, A168, C082, C098,
//! D108) ship their own mechanisms on `main`, so the trigger mechanics are
//! exercised through synthetic card definitions built from the same
//! `CardEffect::SpendResource` vocabulary the registry indexes, plus a
//! registry-completeness check over the verified batch itself.
use super::*;
use crate::breeding::BreedingPlan;
use crate::engine::{Action, Detail};
use crate::harvest::FeedingPlan;
use crate::model::{Animal, Config, Game, Good, Improvement, RoundCard, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};
use crate::registry::build_default_registry;

fn inert_pad(id: impl Into<String>, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn synthetic_card(id: &str, kind: CardKind, effects: Vec<CardEffect>) -> CardDefinition {
    let mut def = inert_pad(id, kind);
    def.effects = effects;
    def
}

/// Build a game whose card set contains exactly one real `card` (already in
/// player 0's played area) padded with inert filler so `CardSet::validate`
/// (7 occupations + 7 minors per player) and full save/load round-trips work
/// end to end.
fn game_with_card(players: usize, card: CardDefinition) -> (Game, usize) {
    let card_id = card.id.clone();
    let mut definitions = vec![card];
    let needed = players * 7 + 2;
    for i in 0..needed {
        definitions.push(inert_pad(format!("PAD_OCC_{i}"), CardKind::Occupation));
        definitions.push(inert_pad(
            format!("PAD_MIN_{i}"),
            CardKind::MinorImprovement,
        ));
    }
    let set = CardSet { definitions };
    let mut hands = vec![vec![]; players];
    for (p, hand) in hands.iter_mut().enumerate() {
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
    .expect("padded game setup");
    game.cards.undealt.retain(|c| c != &card_id);
    game.public.players[0].played_cards.push(card_id);
    (game, 0)
}

/// `AfterWorkerSpaces { DayLaborer }` spend: option 0 spends 2 food for
/// 1 wood/clay/reed/stone, option 1 spends 3 food for 2 wood + 1 bonus point.
fn day_laborer_spend_effects() -> Vec<CardEffect> {
    vec![CardEffect::SpendResource {
        trigger: SpendResourceTrigger::AfterWorkerSpaces {
            spaces: vec![Space::DayLaborer],
            match_market_animal: false,
        },
        options: vec![
            SpendResourceOption {
                costs: vec![(Good::Food, ResourceAmount::Fixed(2))],
                gain_goods: vec![
                    (Good::Wood, ResourceAmount::Fixed(1)),
                    (Good::Clay, ResourceAmount::Fixed(1)),
                    (Good::Reed, ResourceAmount::Fixed(1)),
                    (Good::Stone, ResourceAmount::Fixed(1)),
                ],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 0,
                    fence_cost: 0,
            },
            SpendResourceOption {
                costs: vec![(Good::Food, ResourceAmount::Fixed(3))],
                gain_goods: vec![(Good::Wood, ResourceAmount::Fixed(2))],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 1,
                    fence_cost: 0,
            },
        ],
        optional: true,
    }]
}

#[test]
fn registry_registers_all_eight_verified_batch_cards() {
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
fn work_phase_spend_pauses_filters_affordable_options_and_resolves() {
    let (mut game, p0) = game_with_card(
        2,
        synthetic_card(
            "SYNTH_WORK",
            CardKind::MinorImprovement,
            day_laborer_spend_effects(),
        ),
    );
    game.public.players[p0].supply.food = 0;

    // DayLaborer grants +2 food, so only the 2-food option is affordable
    // (the 3-food option is filtered out of the decision).
    let tr = game
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(decision) = tr else {
        panic!("expected PendingKind::SpendResource pause for SYNTH_WORK");
    };
    match &decision.kind {
        PendingKind::SpendResource {
            source_card,
            options,
            optional,
        } => {
            assert_eq!(source_card, "SYNTH_WORK");
            assert!(*optional);
            assert_eq!(options.len(), 1, "3-food option must be filtered out");
            assert_eq!(options[0].costs, vec![(Good::Food, 2)]);
            assert_eq!(
                options[0].gain_goods,
                vec![
                    (Good::Wood, 1),
                    (Good::Clay, 1),
                    (Good::Reed, 1),
                    (Good::Stone, 1),
                ]
            );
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

    // Decline on the original paused game: keep the 2 food, gain nothing.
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
    let (mut headless, hp0) = game_with_card(
        2,
        synthetic_card(
            "SYNTH_WORK",
            CardKind::MinorImprovement,
            day_laborer_spend_effects(),
        ),
    );
    headless.public.players[hp0].supply.food = 0;
    headless
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert!(!headless.has_pending());
    assert_eq!(headless.public.players[hp0].supply.food, 2);
    assert_eq!(headless.public.players[hp0].supply.wood, 0);
}

#[test]
fn work_phase_spend_unaffordable_completes_without_pause() {
    let expensive = vec![CardEffect::SpendResource {
        trigger: SpendResourceTrigger::AfterWorkerSpaces {
            spaces: vec![Space::DayLaborer],
            match_market_animal: false,
        },
        options: vec![SpendResourceOption {
            costs: vec![(Good::Food, ResourceAmount::Fixed(5))],
            gain_goods: vec![(Good::Wood, ResourceAmount::Fixed(3))],
            gain_animal: None,
            gain_animals: Vec::new(),
            gain_points: 0,
                    fence_cost: 0,
        }],
        optional: true,
    }];
    let (mut game, p0) = game_with_card(
        2,
        synthetic_card("SYNTH_EXPENSIVE", CardKind::MinorImprovement, expensive),
    );
    game.public.players[p0].supply.food = 0;
    let tr = game
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(
        tr,
        Transition::Completed,
        "no affordable option must complete immediately"
    );
    assert!(!game.has_pending());
    assert_eq!(game.public.players[p0].supply.food, 2);
    assert_eq!(game.public.players[p0].supply.wood, 0);
}

#[test]
fn work_phase_spend_save_json_roundtrip_resumes_identically() {
    // Genuine end-to-end save_json/load_json/resume: player 0 plays the
    // synthetic minor at MeetingPlace in round 1, then pauses on DayLaborer.
    let mut definitions = vec![synthetic_card(
        "SYNTH_WORK",
        CardKind::MinorImprovement,
        day_laborer_spend_effects(),
    )];
    for i in 0..16 {
        definitions.push(inert_pad(format!("SAVE_OCC_{i}"), CardKind::Occupation));
        definitions.push(inert_pad(
            format!("SAVE_MIN_{i}"),
            CardKind::MinorImprovement,
        ));
    }
    let mut hands = vec![vec![], vec![]];
    hands[0].push("SYNTH_WORK".to_owned());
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
    e2e.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "SYNTH_WORK".to_owned(),
        },
    })
    .unwrap();
    e2e.apply(Action {
        space: Space::Forest,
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
    assert!(e2e.has_pending());

    let saved = e2e.save_json().unwrap();
    let mut restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.state_hash(), e2e.state_hash());
    assert_eq!(restored.integrity_hash(), e2e.integrity_hash());
    assert!(restored.has_pending());
    assert_eq!(
        restored
            .resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(0),
            })
            .unwrap(),
        Transition::Completed
    );
    let p = &restored.public.players[0];
    assert_eq!(p.supply.food, 2);
    assert_eq!(p.supply.wood, 1);
    assert_eq!(p.supply.clay, 1);
    assert_eq!(p.supply.reed, 1);
    assert_eq!(p.supply.stone, 1);

    // Decline on the original paused game: keep starting + DayLaborer food.
    assert_eq!(
        e2e.resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
            .unwrap(),
        Transition::Completed
    );
    let p = &e2e.public.players[0];
    assert_eq!(p.supply.food, 4);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.reed, 0);
    assert_eq!(p.supply.stone, 0);
}

#[test]
fn after_bake_bread_spend_pauses_and_resolves() {
    let bake_effects = vec![CardEffect::SpendResource {
        trigger: SpendResourceTrigger::AfterBakeBread,
        options: vec![SpendResourceOption {
            costs: vec![(Good::Grain, ResourceAmount::Fixed(1))],
            gain_goods: vec![(Good::Food, ResourceAmount::Fixed(2))],
            gain_animal: None,
            gain_animals: Vec::new(),
            gain_points: 1,
                    fence_cost: 0,
        }],
        optional: true,
    }];
    let (mut game, p0) = game_with_card(
        2,
        synthetic_card("SYNTH_BAKE", CardKind::MinorImprovement, bake_effects),
    );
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
        panic!("expected SpendResource pause for SYNTH_BAKE after bake bread");
    };
    match &decision.kind {
        PendingKind::SpendResource {
            source_card,
            options,
            ..
        } => {
            assert_eq!(source_card, "SYNTH_BAKE");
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
    assert_eq!(p.supply.grain, 0, "1 baked + 1 spent by SYNTH_BAKE");
    assert_eq!(p.supply.food, 4, "2 from Fireplace2 + 2 from SYNTH_BAKE");
    assert_eq!(p.bonus_points, 1);
}

#[test]
fn match_market_animal_overrides_the_gain_species() {
    for (round_card, space, animal) in [
        (RoundCard::SheepMarket, Space::SheepMarket, Animal::Sheep),
        (RoundCard::PigMarket, Space::PigMarket, Animal::Boar),
        (RoundCard::CattleMarket, Space::CattleMarket, Animal::Cattle),
    ] {
        let market_effects = vec![CardEffect::SpendResource {
            trigger: SpendResourceTrigger::AfterWorkerSpaces {
                spaces: vec![Space::SheepMarket, Space::PigMarket, Space::CattleMarket],
                match_market_animal: true,
            },
            options: vec![SpendResourceOption {
                costs: vec![(Good::Food, ResourceAmount::Fixed(1))],
                gain_goods: vec![],
                gain_animal: Some((Animal::Sheep, 1)),
                gain_animals: Vec::new(),
                gain_points: 0,
                    fence_cost: 0,
            }],
            optional: true,
        }];
        let (mut game, p0) = game_with_card(
            3,
            synthetic_card("SYNTH_MARKET", CardKind::MinorImprovement, market_effects),
        );
        if !game.public.revealed.contains(&round_card) {
            game.public.revealed.push(round_card);
        }
        game.public.animal_accumulations.insert(space, 1);
        game.public.players[p0].supply.food = 1;
        // Provide 2 unfenced stables so both the market animal and the bonus
        // animal fit cleanly without violating farm invariants.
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
            panic!("expected SpendResource pause for SYNTH_MARKET on {space:?}");
        };
        match &decision.kind {
            PendingKind::SpendResource {
                source_card,
                options,
                ..
            } => {
                assert_eq!(source_card, "SYNTH_MARKET");
                assert_eq!(
                    options[0].gain_animal,
                    Some((animal, 1)),
                    "trigger species must override the declared sheep"
                );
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
fn harvest_spend_choices_chain_across_all_three_triggers() {
    let harvest_effects = vec![
        CardEffect::SpendResource {
            trigger: SpendResourceTrigger::HarvestStart,
            options: vec![SpendResourceOption {
                costs: vec![(Good::Food, ResourceAmount::Fixed(1))],
                gain_goods: vec![(Good::Wood, ResourceAmount::Fixed(2))],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 0,
                    fence_cost: 0,
            }],
            optional: true,
        },
        CardEffect::SpendResource {
            trigger: SpendResourceTrigger::HarvestFieldPhase,
            options: vec![SpendResourceOption {
                costs: vec![(Good::Wood, ResourceAmount::Fixed(2))],
                gain_goods: vec![(Good::Clay, ResourceAmount::Fixed(3))],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 0,
                    fence_cost: 0,
            }],
            optional: true,
        },
        CardEffect::SpendResource {
            trigger: SpendResourceTrigger::HarvestFeeding,
            options: vec![SpendResourceOption {
                costs: vec![(Good::Clay, ResourceAmount::Fixed(3))],
                gain_goods: vec![(Good::Food, ResourceAmount::Fixed(4))],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 0,
                    fence_cost: 0,
            }],
            optional: true,
        },
    ];
    let (mut game, p0) = game_with_card(
        2,
        synthetic_card(
            "SYNTH_HARVEST",
            CardKind::Occupation,
            harvest_effects.clone(),
        ),
    );
    game.public.round = 4;
    game.public.players[p0].supply.food = 1;
    game.public.players[1].supply.food = 4;

    let mut plan0 = FeedingPlan::default();
    plan0.spend_choices.insert("SYNTH_HARVEST".to_owned(), 0);
    let feeding = vec![plan0.clone(), plan0];
    let breeding = vec![
        BreedingPlan::simple(&game.public.players[0]),
        BreedingPlan::simple(&game.public.players[1]),
    ];
    game.harvest(&feeding, &breeding).unwrap();

    // Chain: 1 food -> 2 wood -> 3 clay -> 4 food, then feed 2 adults (4 food).
    let p = &game.public.players[p0];
    assert_eq!(p.supply.wood, 0, "wood spent by the field-phase option");
    assert_eq!(p.supply.clay, 0, "clay spent by the feeding option");
    assert_eq!(p.supply.food, 0, "4 gained - 4 fed (2 adults)");
    assert_eq!(p.begging, 0);

    let non_owner = &game.public.players[1];
    assert_eq!(non_owner.supply.wood, 0);
    assert_eq!(non_owner.supply.clay, 0);
    assert_eq!(non_owner.supply.food, 0);
    assert_eq!(non_owner.begging, 0);

    // Without spend_choices the same card declines every stage.
    let (mut declined, dp0) = game_with_card(
        2,
        synthetic_card(
            "SYNTH_HARVEST",
            CardKind::Occupation,
            harvest_effects.clone(),
        ),
    );
    declined.public.round = 4;
    declined.public.players[dp0].supply.food = 4;
    declined.public.players[1].supply.food = 4;
    let decline_feeding = vec![FeedingPlan::default(), FeedingPlan::default()];
    let decline_breeding = vec![
        BreedingPlan::simple(&declined.public.players[0]),
        BreedingPlan::simple(&declined.public.players[1]),
    ];
    declined
        .harvest(&decline_feeding, &decline_breeding)
        .unwrap();
    let p = &declined.public.players[dp0];
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.food, 0, "no spend, feeding 2 adults consumed 4");
    assert_eq!(p.begging, 0);

    // An out-of-range choice index declines safely instead of aborting.
    let (mut invalid, ip0) = game_with_card(
        2,
        synthetic_card("SYNTH_HARVEST", CardKind::Occupation, harvest_effects),
    );
    invalid.public.round = 4;
    invalid.public.players[ip0].supply.food = 4;
    invalid.public.players[1].supply.food = 4;
    let mut invalid_plan = FeedingPlan::default();
    invalid_plan
        .spend_choices
        .insert("SYNTH_HARVEST".to_owned(), 99);
    let invalid_feeding = vec![invalid_plan, FeedingPlan::default()];
    let invalid_breeding = vec![
        BreedingPlan::simple(&invalid.public.players[0]),
        BreedingPlan::simple(&invalid.public.players[1]),
    ];
    invalid
        .harvest(&invalid_feeding, &invalid_breeding)
        .unwrap();
    let p = &invalid.public.players[ip0];
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.begging, 0);
}

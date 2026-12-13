//! End-to-end tests for the `trigger: before_worker_space` foundation and its
//! verified solo-unlock cards:
//! - C112 脱穀者 (Thresher): before Grain Utilization / Farmland / Cultivation,
//!   may pay 1 food to gain 1 grain (data/bga-card-specs/C112.json).
//! - D016 木製ホエイ桶 (Wooden Whey Bucket): before Sheep Market, may build 1
//!   stable for 1 wood; before Cattle Market, may build 1 stable at no cost
//!   (data/bga-card-specs/D016.json).

use agricola_re_ai::cards::{
    verified_after_worker_space_cards, verified_band_c_cards, verified_band_d_cards,
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, RoundCard, Space, Tile,
};
use agricola_re_ai::pending::{
    ChainStep, Continuation, PendingKind, PendingResolution, Transition,
};
use agricola_re_ai::registry::{build_default_registry, EventKind};

fn before_worker_card_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("2p verified pool");
    set.definitions.push(
        verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C112")
            .expect("C112 must exist in verified_band_c_cards"),
    );
    set.definitions.push(
        verified_band_d_cards()
            .into_iter()
            .find(|c| c.id == "D016")
            .expect("D016 must exist in verified_band_d_cards"),
    );
    set.definitions.push(
        verified_after_worker_space_cards()
            .into_iter()
            .find(|c| c.id == "A024")
            .expect("A024 must exist in verified_after_worker_space_cards"),
    );
    set
}

fn game_with_cards(set: CardSet) -> Game {
    let cfg = Config {
        seed: 42,
        ..Config::default()
    };
    let mut game = Game::with_cards(cfg, set).expect("game with cards");
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.grain = 0;
    game
}

fn reveal_round_card(game: &mut Game, card: RoundCard) {
    if !game.public.revealed.contains(&card) {
        game.public.revealed.push(card);
    }
}

#[test]
fn registry_indexes_c112_and_d016_under_before_worker_space() {
    let registry = build_default_registry().expect("default registry should build");
    let candidates = registry.event_candidates(EventKind::BeforeWorkerSpace);
    let c112_id = registry.card_id("C112").expect("C112 must be registered");
    let d016_id = registry.card_id("D016").expect("D016 must be registered");
    assert!(
        candidates.contains(&c112_id),
        "C112 must be indexed under EventKind::BeforeWorkerSpace"
    );
    assert!(
        candidates.contains(&d016_id),
        "D016 must be indexed under EventKind::BeforeWorkerSpace"
    );

    // Neither card belongs to the 2p verified_basic_card_set preset.
    let basic = verified_basic_card_set(2).expect("2p verified pool");
    assert!(basic.definition("C112").is_none());
    assert!(basic.definition("D016").is_none());
}

#[test]
fn c112_thresher_buys_grain_before_grain_utilization_and_sows_it_immediately() {
    let mut game = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game, RoundCard::GrainUtilization);
    game.public.players[0].played_cards.push("C112".to_string());
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.grain = 0;
    // Give player 0 an empty field at cell 2.
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };

    let action = Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    };
    let transition = game
        .apply_with_decisions(action)
        .expect("apply_with_decisions should pause before GrainUtilization");
    let Transition::Paused(pending) = transition else {
        panic!("expected BeforeWorker pause for C112");
    };
    assert!(matches!(
        pending.kind,
        PendingKind::BeforeWorkerSpaceExchange {
            ref source_card,
            give: Good::Food,
            give_amount: 1,
            receive: Good::Grain,
            receive_amount: 1,
            trigger_space: Space::GrainUtilization,
        } if source_card == "C112"
    ));
    assert!(matches!(
        &pending.continuation,
        Continuation::PostWork { resume, .. } if resume.step == ChainStep::BeforeWorker && !resume.space_applied
    ));
    // Core action has NOT run yet: field is still empty, space is not yet used.
    assert!(!game.public.used.contains(&Space::GrainUtilization));
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );

    let done = game
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerSpaceExchange {
            confirmed: true,
        })
        .expect("confirming C112 should buy 1 grain and sow it");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert!(game.public.used.contains(&Space::GrainUtilization));
    assert_eq!(game.public.workers_placed[0], 1);
}

#[test]
fn c112_thresher_decline_on_farmland_and_cultivation_and_non_trigger() {
    // 1. Decline on Farmland: plows field without exchanging food for grain.
    let mut game = game_with_cards(before_worker_card_set());
    game.public.players[0].played_cards.push("C112".to_string());
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.grain = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .expect("Farmland should pause for C112");
    assert!(matches!(transition, Transition::Paused(_)));
    let done = game
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerSpaceExchange {
            confirmed: false,
        })
        .expect("declining C112 should still plow cell 2");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );

    // 2. Cultivation: buy 1 grain before action, plow cell 2 and sow it in the same action.
    let mut game2 = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game2, RoundCard::Cultivation);
    game2.public.players[0]
        .played_cards
        .push("C112".to_string());
    game2.public.players[0].supply.food = 1;
    game2.public.players[0].supply.grain = 0;

    let transition = game2
        .apply_with_decisions(Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(2),
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
            },
        })
        .expect("Cultivation should pause for C112");
    assert!(matches!(transition, Transition::Paused(_)));
    let done = game2
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerSpaceExchange {
            confirmed: true,
        })
        .expect("confirming C112 should allow plowing and sowing newly bought grain");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game2.public.players[0].supply.food, 0);
    assert_eq!(game2.public.players[0].supply.grain, 0);
    assert_eq!(
        game2.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );

    // 3. Non-triggering space (Forest): does NOT pause and leaves food/grain untouched.
    let mut game3 = game_with_cards(before_worker_card_set());
    game3.public.players[0]
        .played_cards
        .push("C112".to_string());
    game3.public.players[0].supply.food = 2;
    game3.public.players[0].supply.grain = 0;
    let done = game3
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest must not pause for C112");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game3.public.players[0].supply.food, 2);
    assert_eq!(game3.public.players[0].supply.grain, 0);

    // 4. Unaffordable (0 food): Farmland completes without pausing.
    let mut game4 = game_with_cards(before_worker_card_set());
    game4.public.players[0]
        .played_cards
        .push("C112".to_string());
    game4.public.players[0].supply.food = 0;
    let done = game4
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .expect("Farmland with 0 food must not pause");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game4.public.players[0].supply.grain, 0);
}

#[test]
fn c112_thresher_one_shot_apply_and_replay_integrity() {
    let cfg = Config {
        seed: 42,
        ..Config::default()
    };
    let set = before_worker_card_set();
    let mut seed_game = Game::with_cards(cfg.clone(), set.clone()).expect("game with cards");
    if !seed_game.cards.hands[0].iter().any(|id| id == "C112") {
        let occ_pos = seed_game.cards.hands[0]
            .iter()
            .position(|id| {
                set.definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .expect("seat 0 has an occupation");
        seed_game.cards.hands[0][occ_pos] = "C112".to_string();
    }
    let hands = seed_game.cards.hands.clone();
    let mut game = Game::replay_with_setup(cfg.clone(), set.clone(), Some(hands.clone()), &[])
        .expect("init game with explicit hands");

    // Player 0 plays C112 on Lessons (free first occupation).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C112".to_string(),
        },
    })
    .expect("play C112");
    // Player 1 takes Forest.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("p1 Forest");
    // Player 0 takes Farmland (pauses on C112, one-shot apply accepts default: 1 food -> 1 grain).
    let farmland = Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    };
    game.validate_action(&farmland)
        .expect("validate_action should succeed with C112");
    game.apply(farmland)
        .expect("one-shot apply should resolve C112 default and plow");
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.food, 1);

    // Replay the recorded log from scratch and verify exact hash parity.
    let replayed = Game::replay_with_setup(cfg, set, Some(hands), &game.log.events)
        .expect("replay of BeforeWorker work + pending_resolution must succeed");
    assert_eq!(replayed.state_hash(), game.state_hash());
}

#[test]
fn d016_wooden_whey_bucket_builds_stable_before_sheep_and_cattle_market() {
    // 1. Sheep Market: pay 1 wood to build 1 stable, then house the taken sheep in it.
    let mut game = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game, RoundCard::SheepMarket);
    game.public
        .animal_accumulations
        .insert(Space::SheepMarket, 1);
    game.public.players[0].played_cards.push("D016".to_string());
    game.public.players[0].supply.wood = 1;
    // Occupy the house pet slot so the sheep can ONLY fit in the newly built stable.
    game.public.players[0].pet = Some(Animal::Boar);

    let action = Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![2],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }),
    };
    let transition = game
        .apply_with_decisions(action)
        .expect("SheepMarket should pause for D016");
    let Transition::Paused(pending) = transition else {
        panic!("expected BeforeWorker BuildStable pause for D016");
    };
    let site_pos = match &pending.kind {
        PendingKind::BuildStable {
            source_card,
            valid_sites,
            wood_cost,
            trigger_space,
        } => {
            assert_eq!(source_card, "D016");
            assert_eq!(*wood_cost, 1);
            assert_eq!(*trigger_space, Space::SheepMarket);
            valid_sites
                .iter()
                .position(|&c| c == 2)
                .expect("cell 2 must be an offered stable site")
        }
        other => panic!("unexpected pending kind: {other:?}"),
    };
    assert!(!game.public.players[0].farm[2].stable);

    let done = game
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(site_pos),
        })
        .expect("building stable at cell 2 should allow housing sheep there");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0].farm[2].stable);
    assert_eq!(
        game.public.players[0].farm[2].stable_animal,
        Some(Animal::Sheep)
    );
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);

    // 2. Sheep Market with existing 1-cell pasture: build stable inside the pasture
    // to double its capacity from 2 to 4 and house 3 sheep immediately!
    let mut game_pasture = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game_pasture, RoundCard::Fencing);
    reveal_round_card(&mut game_pasture, RoundCard::SheepMarket);
    game_pasture.public.players[0].supply.wood = 5;
    game_pasture
        .apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2]],
            },
        })
        .expect("p0 builds real 1-cell pasture at cell 2");
    game_pasture
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("p1 takes DayLaborer");
    game_pasture
        .public
        .animal_accumulations
        .insert(Space::SheepMarket, 3);
    game_pasture.public.players[0]
        .played_cards
        .push("D016".to_string());
    game_pasture.public.players[0].pet = Some(Animal::Boar);
    let pasture_id = game_pasture.public.players[0].pastures[0].id;

    let transition = game_pasture
        .apply_with_decisions(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![(pasture_id, 3)],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .expect("SheepMarket should pause for D016 with pasture");
    let Transition::Paused(pending) = transition else {
        panic!("expected pause");
    };
    let pasture_pos = match &pending.kind {
        PendingKind::BuildStable { valid_sites, .. } => valid_sites
            .iter()
            .position(|&c| c == 2)
            .expect("pasture cell 2 must be a valid stable site"),
        other => panic!("unexpected pending kind: {other:?}"),
    };
    let done = game_pasture
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(pasture_pos),
        })
        .expect("stable in pasture should double capacity to 4 and fit 3 sheep");
    assert_eq!(done, Transition::Completed);
    assert!(game_pasture.public.players[0].farm[2].stable);
    assert_eq!(
        game_pasture.public.players[0].animal_count(Animal::Sheep),
        3
    );

    // 3. Cattle Market: free stable (wood_cost == 0) with 0 wood, houses cattle immediately.
    let mut game_cattle = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game_cattle, RoundCard::CattleMarket);
    game_cattle
        .public
        .animal_accumulations
        .insert(Space::CattleMarket, 1);
    game_cattle.public.players[0]
        .played_cards
        .push("D016".to_string());
    game_cattle.public.players[0].supply.wood = 0;
    game_cattle.public.players[0].pet = Some(Animal::Sheep);

    let transition = game_cattle
        .apply_with_decisions(Action {
            space: Space::CattleMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Cattle,
                to_pastures: vec![],
                to_stables: vec![2],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .expect("CattleMarket should pause for D016 free stable");
    let Transition::Paused(pending) = transition else {
        panic!("expected pause for D016 on CattleMarket");
    };
    let pos = match &pending.kind {
        PendingKind::BuildStable {
            source_card,
            valid_sites,
            wood_cost,
            trigger_space,
        } => {
            assert_eq!(source_card, "D016");
            assert_eq!(*wood_cost, 0);
            assert_eq!(*trigger_space, Space::CattleMarket);
            valid_sites.iter().position(|&c| c == 2).unwrap()
        }
        other => panic!("unexpected pending kind: {other:?}"),
    };
    let done = game_cattle
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(pos),
        })
        .expect("free stable should house taken cattle");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game_cattle.public.players[0].supply.wood, 0);
    assert!(game_cattle.public.players[0].farm[2].stable);
    assert_eq!(
        game_cattle.public.players[0].animal_count(Animal::Cattle),
        1
    );
}

#[test]
fn d016_decline_unaffordable_and_non_triggering_spaces() {
    // Decline on CattleMarket: 0 stables built, cattle kept as pet.
    let mut game = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game, RoundCard::CattleMarket);
    game.public
        .animal_accumulations
        .insert(Space::CattleMarket, 1);
    game.public.players[0].played_cards.push("D016".to_string());
    let transition = game
        .apply_with_decisions(Action {
            space: Space::CattleMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Cattle,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .expect("CattleMarket should pause for D016");
    assert!(matches!(transition, Transition::Paused(_)));
    let done = game
        .resolve_pending_and_resume(PendingResolution::BuildStable { site_index: None })
        .expect("declining D016 should still take cattle as pet");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game.public.players[0].stables_committed(), 0);
    assert_eq!(game.public.players[0].pet, Some(Animal::Cattle));

    // Unaffordable on SheepMarket (0 wood): does NOT pause.
    let mut game2 = game_with_cards(before_worker_card_set());
    reveal_round_card(&mut game2, RoundCard::SheepMarket);
    game2
        .public
        .animal_accumulations
        .insert(Space::SheepMarket, 1);
    game2.public.players[0]
        .played_cards
        .push("D016".to_string());
    game2.public.players[0].supply.wood = 0;
    let done = game2
        .apply_with_decisions(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .expect("SheepMarket with 0 wood must not pause");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game2.public.players[0].stables_committed(), 0);

    // Non-triggering space (Forest): does NOT pause.
    let mut game3 = game_with_cards(before_worker_card_set());
    game3.public.players[0]
        .played_cards
        .push("D016".to_string());
    game3.public.players[0].supply.wood = 2;
    let done = game3
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest must not pause for D016");
    assert_eq!(done, Transition::Completed);
    assert_eq!(game3.public.players[0].stables_committed(), 0);
}

#[test]
fn mandatory_before_worker_gain_and_chained_before_plus_after_worker_pauses() {
    // 1. Mandatory BeforeWorkerSpaceGain executes before execute_work with no pause.
    let synthetic = CardDefinition {
        id: "TEST_PRE_GRAIN".to_string(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::BeforeWorkerSpaceGain {
            spaces: vec![Space::GrainUtilization],
            good: Good::Grain,
            amount: 1,
        }],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut syn_set = verified_basic_card_set(2).expect("2p verified pool");
    syn_set.definitions.push(synthetic);
    let mut game = game_with_cards(syn_set);
    reveal_round_card(&mut game, RoundCard::GrainUtilization);
    game.public.players[0]
        .played_cards
        .push("TEST_PRE_GRAIN".to_string());
    game.public.players[0].supply.grain = 0;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let done = game
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .expect("mandatory BeforeWorkerSpaceGain should supply grain before Sow");
    assert_eq!(done, Transition::Completed);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );

    // 2. Chained BeforeWorker (C112) + AfterWorker (A024 Threshing Board) on Farmland:
    // buy 1 grain before Farmland -> plow cell 2 -> pause after Farmland to bake that grain!
    let mut chained = game_with_cards(before_worker_card_set());
    chained.public.players[0]
        .played_cards
        .push("C112".to_string());
    chained.public.players[0]
        .played_cards
        .push("A024".to_string());
    chained.public.players[0].supply.food = 1;
    chained.public.players[0].supply.grain = 0;
    chained.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);

    let first = chained
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .expect("Farmland should pause first on C112");
    assert!(matches!(
        first,
        Transition::Paused(ref p)
            if matches!(p.kind, PendingKind::BeforeWorkerSpaceExchange { ref source_card, .. } if source_card == "C112")
    ));

    let second = chained
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerSpaceExchange {
            confirmed: true,
        })
        .expect("resuming C112 should run Farmland and pause on A024");
    assert!(matches!(
        second,
        Transition::Paused(ref p)
            if matches!(p.kind, PendingKind::BakeBread { ref source_card, .. } if source_card == "A024")
    ));
    // Farmland already plowed cell 2, and C112 already exchanged 1 food -> 1 grain.
    assert_eq!(chained.public.players[0].supply.food, 0);
    assert_eq!(chained.public.players[0].supply.grain, 1);
    assert_eq!(
        chained.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );

    let final_t = chained
        .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
        .expect("confirming A024 should bake the grain bought by C112");
    assert_eq!(final_t, Transition::Completed);
    // Fireplace2 bakes 1 grain -> 2 food.
    assert_eq!(chained.public.players[0].supply.grain, 0);
    assert_eq!(chained.public.players[0].supply.food, 2);
    assert!(chained.public.used.contains(&Space::Farmland));
    assert_eq!(chained.public.workers_placed[0], 1);
}

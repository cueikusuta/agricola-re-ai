//! V09 Future-Round Deliveries Foundation integration tests
//! (`docs/vocab-design/future-round-deliveries.md`, §1.3 & §4).

use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    RoundCountSource, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    schedule_round_space_deliveries, Animal, Config, Game, Good, House, Pasture, Player, RoundCard,
    RoundSpacePayload, RoundSpacePayloads, Space,
};

fn game_with_fixtures(seed: u64, extras: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_basic_card_set(2)
        .expect("two-player base set")
        .definitions;
    definitions.extend(extras);
    let card_set = CardSet { definitions };
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, card_set).expect("fixture engine setup")
}

#[test]
fn next_n_positional_alignment_discards_round_14_overflow_without_shifting() {
    let mut player = Player::new(0, 0);
    // B046 pattern: next 5 rounds -> [Food(1), Food(1), Food(1), Food(1), Stone(1)].
    // Played at R11 -> R12, R13, R14 get Food(1); R15 (Food(1)) & R16 (Stone(1))
    // are discarded and Stone(1) must NOT shift into R14.
    let targets = RoundSpaceTargets::NextN(5);
    assert_eq!(
        targets.resolve(11, &player),
        vec![Some(12), Some(13), Some(14), None, None]
    );
    let payloads = RoundSpacePayloads::Positional(vec![
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
        RoundSpacePayload::Good {
            good: Good::Stone,
            amount: 1,
        },
    ]);
    let count = schedule_round_space_deliveries(&mut player, 11, "FIX_B046", &targets, &payloads);
    assert_eq!(count, 3);
    assert_eq!(
        player
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![12, 13, 14]
    );
    for r in [12u8, 13, 14] {
        assert_eq!(player.round_space_deliveries[&r].len(), 1);
        assert_eq!(
            player.round_space_deliveries[&r][0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            },
            "round {r} must receive food, never shifted stone"
        );
    }

    // Playing at R14 schedules 0 deliveries and never errors.
    let mut r14_player = Player::new(0, 0);
    let r14_count =
        schedule_round_space_deliveries(&mut r14_player, 14, "FIX_B046", &targets, &payloads);
    assert_eq!(r14_count, 0);
    assert!(r14_player.round_space_deliveries.is_empty());
}

#[test]
fn target_extensions_and_alternating_sequence_resolve_accurately() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 5;
    player.pet = Some(Animal::Sheep);
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![1],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });

    // NextNFromSet (D067 pattern: {4,7,9,11,13,14} take 3, unsorted + duplicate input)
    let set_target = RoundSpaceTargets::NextNFromSet {
        rounds: vec![14, 9, 4, 11, 7, 13, 9],
        count: 3,
    };
    assert_eq!(
        set_target.resolve(5, &player),
        vec![Some(7), Some(9), Some(11)]
    );
    assert_eq!(
        set_target.resolve(10, &player),
        vec![Some(11), Some(13), Some(14)]
    );
    assert_eq!(set_target.resolve(12, &player), vec![Some(13), Some(14)]);
    assert_eq!(set_target.resolve(14, &player), vec![]);

    // RemainingAll, RemainingEven, RemainingOdd
    assert_eq!(
        RoundSpaceTargets::RemainingAll.resolve(11, &player),
        vec![Some(12), Some(13), Some(14)]
    );
    assert_eq!(
        RoundSpaceTargets::RemainingEven.resolve(9, &player),
        vec![Some(10), Some(12), Some(14)]
    );
    assert_eq!(
        RoundSpaceTargets::RemainingOdd.resolve(9, &player),
        vec![Some(11), Some(13)]
    );

    // DynamicNextN: WoodInSupply (5 wood at R11 -> R12..R14 + None, None)
    let wood_target = RoundSpaceTargets::DynamicNextN {
        source: RoundCountSource::WoodInSupply,
    };
    assert_eq!(
        wood_target.resolve(11, &player),
        vec![Some(12), Some(13), Some(14), None, None]
    );

    // DynamicNextN: SheepOwned (1 pet + 2 pasture = 3 sheep at R4 -> R5, R6, R7)
    let sheep_target = RoundSpaceTargets::DynamicNextN {
        source: RoundCountSource::SheepOwned,
    };
    assert_eq!(
        sheep_target.resolve(4, &player),
        vec![Some(5), Some(6), Some(7)]
    );

    // Fixed-order Alternating sequence across NextN(6) at R11:
    // R12=Wood(1), R13=Clay(1), R14=Wood(1), R15..R17 discarded.
    let alt = RoundSpacePayloads::Alternating(vec![
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1,
        },
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1,
        },
    ]);
    let scheduled = schedule_round_space_deliveries(
        &mut player,
        11,
        "FIX_E120",
        &RoundSpaceTargets::NextN(6),
        &alt,
    );
    assert_eq!(scheduled, 3);
    assert_eq!(
        player.round_space_deliveries[&12][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1,
        }
    );
    assert_eq!(
        player.round_space_deliveries[&13][0].payload,
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1,
        }
    );
    assert_eq!(
        player.round_space_deliveries[&14][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1,
        }
    );
    assert!(!player.round_space_deliveries.contains_key(&15));
}

#[test]
fn after_worker_space_stacks_deliveries_across_rounds() {
    // D147 pattern: DayLaborer -> NextN(3) with [Food(1), Food(1), Boar(1)].
    let trapper = CardDefinition {
        id: "FIX_D147".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
            spaces: vec![Space::DayLaborer],
            targets: RoundSpaceTargets::NextN(3),
            payloads: vec![
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
                RoundSpacePayload::Animal {
                    animal: Animal::Boar,
                    amount: 1,
                },
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let mut game = game_with_fixtures(7, vec![trapper]);
    let seat = game.public.active_player;
    game.public.players[seat]
        .played_cards
        .push("FIX_D147".to_owned());
    // Give active seat a stable on cell 1 so an arriving boar can be accommodated cleanly.
    game.public.players[seat].farm[1].stable = true;

    // R1: uses DayLaborer -> schedules R2:Food1, R3:Food1, R4:Boar1.
    assert_eq!(game.public.round, 1);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("R1 DayLaborer");
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&2].len(),
        1
    );
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&3].len(),
        1
    );
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&4].len(),
        1
    );

    // Start R2: collects R2 Food(1).
    let food_before_r2 = game.public.players[seat].supply.food;
    game.start_round().expect("start R2");
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[seat].supply.food, food_before_r2 + 1);
    assert!(!game.public.players[seat]
        .round_space_deliveries
        .contains_key(&2));

    // R2: uses DayLaborer again -> schedules R3:Food1, R4:Food1, R5:Boar1.
    // R3 now stacks 2x Food(1); R4 stacks Boar(1) + Food(1).
    if game.public.active_player != seat {
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("other player takes Forest");
    }
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("R2 DayLaborer");
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&3].len(),
        2
    );
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&4].len(),
        2
    );
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&5].len(),
        1
    );

    // Start R3: stacked 2x Food(1) -> +2 food.
    let food_before_r3 = game.public.players[seat].supply.food;
    game.start_round().expect("start R3");
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[seat].supply.food, food_before_r3 + 2);
    assert!(!game.public.players[seat]
        .round_space_deliveries
        .contains_key(&3));

    // Start R4: stacked Boar(1) + Food(1) -> +1 food and +1 boar.
    let food_before_r4 = game.public.players[seat].supply.food;
    let boar_before_r4 = game.public.players[seat].animal_count(Animal::Boar);
    game.start_round().expect("start R4");
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[seat].supply.food, food_before_r4 + 1);
    assert_eq!(
        game.public.players[seat].animal_count(Animal::Boar),
        boar_before_r4 + 1
    );
    assert!(!game.public.players[seat]
        .round_space_deliveries
        .contains_key(&4));
}

#[test]
fn after_renovation_stacking_fires_on_both_renovations() {
    // D111 pattern: every renovation schedules NextN(6) Food(1) and stacks.
    let decorator = CardDefinition {
        id: "FIX_D111".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterRenovationPlaceOnRoundSpacesStacking {
            targets: RoundSpaceTargets::NextN(6),
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }],
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let mut game = game_with_fixtures(11, vec![decorator]);
    let seat = game.public.active_player;
    game.public.players[seat]
        .played_cards
        .push("FIX_D111".to_owned());
    game.public.players[seat].supply.clay = 10;
    game.public.players[seat].supply.stone = 10;
    game.public.players[seat].supply.reed = 10;
    // Make Renovation space available immediately in R1 for fixture testing.
    game.public.revealed.push(RoundCard::HouseRedevelopment);

    // Renovation 1 (Wood -> Clay) in R1: schedules R2..R7.
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovate wood -> clay");
    assert_eq!(game.public.players[seat].house, House::Clay);
    for r in 2u8..=7 {
        assert_eq!(
            game.public.players[seat].round_space_deliveries[&r].len(),
            1
        );
    }

    game.start_round().expect("start R2");
    if game.public.active_player != seat {
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("other player takes Forest");
    }

    // Renovation 2 (Clay -> Stone) in R2: schedules R3..R8, stacking on R3..R7!
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovate clay -> stone");
    assert_eq!(game.public.players[seat].house, House::Stone);
    for r in 3u8..=7 {
        assert_eq!(
            game.public.players[seat].round_space_deliveries[&r].len(),
            2,
            "round {r} should have 2 stacked deliveries"
        );
    }
    assert_eq!(
        game.public.players[seat].round_space_deliveries[&8].len(),
        1
    );

    let food_before_r3 = game.public.players[seat].supply.food;
    game.start_round().expect("start R3");
    assert_eq!(game.public.players[seat].supply.food, food_before_r3 + 2);
}

#[test]
fn ledger_driven_auto_collection_works_without_played_card_and_never_double_collects() {
    // Card 1: left-neighbor-passed card (no StartRoundCollectOwnRoundSpace, leaves played_cards).
    let passed_card = CardDefinition {
        id: "FIX_PASSED".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::NextN(2),
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Food,
                amount: 2,
            }],
            action: None,
            from_supply: false,
        }],
        post_play: PostPlayDestination::LeftNeighborHand,
        use_limit: None,
    };
    // Card 2: legacy card staying in played_cards WITH StartRoundCollectOwnRoundSpace.
    let legacy_card = CardDefinition {
        id: "FIX_LEGACY".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
                action: None,
                from_supply: false,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };

    let mut game = game_with_fixtures(19, vec![passed_card, legacy_card]);
    game.public.players[0].supply.food = 0;
    game.public.players[1].supply.food = 0;
    // Simulate FIX_PASSED having been played in R1 and passed to seat 1's hand:
    // it is NOT in seat 0's played_cards, yet its deliveries are in seat 0's ledger.
    schedule_round_space_deliveries(
        &mut game.public.players[0],
        1,
        "FIX_PASSED",
        &RoundSpaceTargets::NextN(2),
        &RoundSpacePayloads::Uniform(RoundSpacePayload::Good {
            good: Good::Food,
            amount: 2,
        }),
    );
    // Simulate FIX_LEGACY being in seat 0's played_cards with its own R2/R3 deliveries.
    game.public.players[0]
        .played_cards
        .push("FIX_LEGACY".to_owned());
    schedule_round_space_deliveries(
        &mut game.public.players[0],
        1,
        "FIX_LEGACY",
        &RoundSpaceTargets::Offsets(vec![1, 2]),
        &RoundSpacePayloads::Uniform(RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }),
    );

    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "FIX_PASSED"));

    // Advance to R2: FIX_LEGACY collects +1 once (no double collection) AND
    // FIX_PASSED collects +2 via ledger-driven collection -> total +3 for seat 0, 0 for seat 1.
    game.start_round().expect("start R2");
    assert_eq!(game.public.players[0].supply.food, 3);
    assert_eq!(game.public.players[1].supply.food, 0);
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&2));

    // Advance to R3: again +3 for seat 0, 0 for seat 1.
    game.start_round().expect("start R3");
    assert_eq!(game.public.players[0].supply.food, 6);
    assert_eq!(game.public.players[1].supply.food, 0);
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&3));
}

#[test]
fn c045_ordinary_deliveries_stack_and_match_logged_replay() {
    use agricola_re_ai::cards::card_set_for_game;

    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["C045".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut remaining = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C045");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let filled = if seat == 0 && kind == CardKind::MinorImprovement {
                1
            } else {
                0
            };
            hand.extend(
                remaining
                    .by_ref()
                    .take(7 - filled)
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 45,
            ..Config::default()
        },
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let work = |game: &mut Game, actor, space, detail| {
        assert_eq!(game.public.active_player, actor);
        game.apply(Action { space, detail }).unwrap();
    };
    let due_food = |game: &Game, round| -> u32 {
        game.public.players[0]
            .round_space_deliveries
            .get(&round)
            .into_iter()
            .flatten()
            .filter_map(|entry| match entry.payload {
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount,
                } if entry.card_id == "C045" && entry.action.is_none() => Some(amount),
                _ => None,
            })
            .sum()
    };
    let check_replay = |game: &Game| {
        let replayed = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(replayed.public, game.public);
        assert_eq!(restored.public, game.public);
        assert_eq!(replayed.integrity_hash(), game.integrity_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    };

    work(&mut game, 0, Space::ClayPit, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C045".to_owned(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);

    for (round, arriving) in [(2, 1), (3, 2)] {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert_eq!(due_food(&game, round + 1), arriving);
        check_replay(&game);

        let mut inconsistent = game.clone();
        inconsistent.public.players[0]
            .round_space_deliveries
            .remove(&(round + 1));
        let error = Game::load_json(&inconsistent.save_json().unwrap())
            .err()
            .expect("a reservation missing from the snapshot must not load");
        assert_eq!(
            error,
            "saved worker-triggered deliveries differ from logged action replay"
        );

        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        let food_before = game.public.players[0].supply.food;
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, round + 1);
        assert_eq!(due_food(&game, round + 1), 0);
        assert_eq!(game.public.players[0].supply.food, food_before + arriving);
        check_replay(&game);
    }
}

#[test]
fn save_load_replay_and_v5_state_hash_invariance() {
    let trapper = CardDefinition {
        id: "FIX_D147".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
            spaces: vec![Space::DayLaborer],
            targets: RoundSpaceTargets::NextN(3),
            payloads: vec![
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
                RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let mut game = game_with_fixtures(23, vec![trapper]);
    let without_deliveries = game.clone();
    schedule_round_space_deliveries(
        &mut game.public.players[0],
        1,
        "FIX_D147",
        &RoundSpaceTargets::NextN(3),
        &RoundSpacePayloads::Uniform(RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }),
    );
    // LOG_VERSION=5 state_hash must remain invariant when round_space_deliveries changes.
    assert_eq!(
        game.state_hash(),
        without_deliveries.state_hash(),
        "LOG_VERSION=5 state_hash must exclude round_space_deliveries"
    );

    // Tampered save with modified round_space_deliveries must be rejected via integrity_hash.
    let saved_with_deliveries = game.save_json().expect("serialize game with deliveries");
    let mut value: serde_json::Value =
        serde_json::from_str(&saved_with_deliveries).expect("parse saved json");
    value["public"]["players"][0]["round_space_deliveries"]["2"][0]["payload"]["good"]["amount"] =
        serde_json::json!(9);
    let tampered_json = serde_json::to_string(&value).expect("serialize tampered json");
    assert!(
        Game::load_json(&tampered_json).is_err(),
        "load_json must reject tampered round_space_deliveries"
    );

    // Clean save/load round-trip with logged DayLaborer action succeeds and matches state_hash.
    let mut clean_game = game_with_fixtures(23, vec![]);
    clean_game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("logged DayLaborer");
    let saved = clean_game.save_json().expect("save clean game");
    let loaded = Game::load_json(&saved).expect("load clean game");
    assert_eq!(loaded.state_hash(), clean_game.state_hash());
}

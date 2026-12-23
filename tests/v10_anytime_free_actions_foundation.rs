use agricola_re_ai::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CardSet, CommitBoundary, PostPlayDestination,
    RoundSpaceTargets,
};
use agricola_re_ai::engine::{
    Action, ActionWindow, AnytimePayload, Detail, FreeAction, MAX_FREE_ACTIONS_PER_TURN,
};
use agricola_re_ai::model::{
    Config, Game, Good, House, Improvement, RoundCard, RoundSpacePayload, Space,
};
<<<<<<< HEAD
use agricola_re_ai::model::{Animal, Config, Game, Good, House, Improvement, RoundSpacePayload};
=======
>>>>>>> origin/main
use agricola_re_ai::pending::Transition;

fn make_card(id: &str, effects: Vec<CardEffect>) -> CardDefinition {
    CardDefinition {
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects,
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn game_with_cards(seed: u64, players: usize, mut defs: Vec<CardDefinition>) -> Game {
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
    let mut pad_idx = 0usize;
    for hand in &mut hands {
        for _ in 0..7 {
            let id = format!("PAD_OCC_{pad_idx}");
            pad_idx += 1;
            defs.push(CardDefinition {
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            });
            hand.push(id);
        }
        for _ in 0..7 {
            let id = format!("PAD_MIN_{pad_idx}");
            pad_idx += 1;
            defs.push(make_card(&id, vec![]));
            hand.push(id);
        }
    }
    let card_set = CardSet { definitions: defs };
    let config = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards_and_hands_with_start_player(config, card_set, hands, 0)
        .expect("create game with custom card set")
}

fn give_played_card(game: &mut Game, player: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    if !game.public.players[player]
        .played_cards
        .iter()
        .any(|id| id == card_id)
    {
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
    }
}

fn c139_style_card() -> CardDefinition {
    make_card(
        "V10_C139",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
                AnytimeWindowKind::HarvestFeeding,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::Exchange {
                rates: vec![AnytimeExchangeRate {
                    cost: vec![(Good::Reed, 1)],
                    gain: vec![(Good::Food, 2)],
                }],
                allow_batch_quantity: true,
            },
        })],
    )
}

fn d122_style_card() -> CardDefinition {
    make_card(
        "V10_D122",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::OncePerRound,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::Exchange {
                rates: vec![AnytimeExchangeRate {
                    cost: vec![(Good::Food, 1)],
                    gain: vec![(Good::Clay, 1)],
                }],
                allow_batch_quantity: false,
            },
        })],
    )
}

fn d162_style_card() -> CardDefinition {
    make_card(
        "V10_D162",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::Exchange {
                rates: vec![
                    AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 2)],
                        gain: vec![(Good::Stone, 1)],
                    },
                    AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 3)],
                        gain: vec![(Good::Stone, 2)],
                    },
                ],
                allow_batch_quantity: true,
            },
        })],
    )
}

fn b069_style_card() -> CardDefinition {
    make_card(
        "V10_B069",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::PlaceOnFutureRoundSpaces {
                cost: vec![(Good::Clay, 1), (Good::Food, 1)],
                payload: RoundSpacePayload::Good {
                    good: Good::Vegetable,
                    amount: 1,
                },
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                allow_batch_quantity: false,
            },
        })],
    )
}

fn e027_style_card() -> CardDefinition {
    make_card(
        "V10_E027",
        vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::DepositToCard {
                    good: Good::Food,
                    allow_batch_quantity: true,
                },
            }),
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::SpendCardCounterForMajorImprovement { cost: 6 },
            }),
        ],
    )
}

fn d013_style_card() -> CardDefinition {
    make_card(
        "V10_D013",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::OncePerGame,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::RenovateToStone { extra_cost: vec![] },
        })],
    )
}

/// B157 塩作り style card: pay 1 animal (Sheep/Boar/Cattle) to place 1 Food on
/// future round spaces at offsets 3, 5, 7.
fn b157_style_card() -> CardDefinition {
    make_card(
        "V10_B157",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                animal_choices: vec![Animal::Sheep, Animal::Boar, Animal::Cattle],
                payload: RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
                targets: RoundSpaceTargets::Offsets(vec![3, 5, 7]),
                allow_batch_quantity: false,
            },
        })],
    )
}

#[test]
fn v10_action_window_rejects_non_active_player() {
    let mut game = game_with_cards(1, 2, vec![c139_style_card()]);
    let active = game.public.active_player;
    let other = 1 - active;
    give_played_card(&mut game, other, "V10_C139");
    game.public.players[other].supply.reed = 3;

    assert_eq!(
        game.current_action_window(active),
        ActionWindow::OwnTurnBeforeWork
    );
    assert_eq!(game.current_action_window(other), ActionWindow::Closed);
    assert!(game.legal_anytime_actions(other).is_empty());

    let before_hash = game.state_hash();
    let before_events = game.log.events.len();
    let res = game.apply_free_with_transition(
        other,
        FreeAction::CardAnytime {
            card_id: "V10_C139".into(),
            effect_index: 0,
            payload: AnytimePayload::Quantity(1),
        },
    );
    assert!(res.is_err(), "non-active player must be rejected");
    assert_eq!(game.state_hash(), before_hash);
    assert_eq!(game.log.events.len(), before_events);
}

#[test]
fn v10_single_and_batch_exchange_c139_pattern() {
    let mut game = game_with_cards(2, 2, vec![c139_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_C139");
    game.public.players[p].supply.reed = 3;
    let start_food = game.public.players[p].supply.food;

    let free = FreeAction::CardAnytime {
        card_id: "V10_C139".into(),
        effect_index: 0,
        payload: AnytimePayload::Quantity(2),
    };
    assert!(!game.is_hard_commit(&free));
    assert_eq!(
        game.apply_free_with_transition(p, free).unwrap(),
        Transition::Completed
    );
    assert_eq!(game.public.players[p].supply.reed, 1);
    assert_eq!(game.public.players[p].supply.food, start_food + 4);

    // Quantity(0) must be rejected with full rollback.
    let hash_before_err = game.state_hash();
    assert!(game
        .apply_free(
            p,
            FreeAction::CardAnytime {
                card_id: "V10_C139".into(),
                effect_index: 0,
                payload: AnytimePayload::Quantity(0),
            }
        )
        .is_err());
    // Insufficient reed must also be rejected with full rollback.
    assert!(game
        .apply_free(
            p,
            FreeAction::CardAnytime {
                card_id: "V10_C139".into(),
                effect_index: 0,
                payload: AnytimePayload::Quantity(2),
            }
        )
        .is_err());
    assert_eq!(game.state_hash(), hash_before_err);
}

#[test]
fn v10_once_per_round_frequency_d122_pattern() {
    let mut game = game_with_cards(3, 2, vec![d122_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_D122");
    game.public.players[p].supply.food = 5;

    let action = FreeAction::CardAnytime {
        card_id: "V10_D122".into(),
        effect_index: 0,
        payload: AnytimePayload::Simple,
    };
    game.apply_free(p, action.clone()).unwrap();
    assert_eq!(game.public.players[p].supply.clay, 1);

    // Second use in the same round must be rejected.
    assert!(game.apply_free(p, action.clone()).is_err());
    assert!(game.legal_anytime_actions(p).is_empty());

    // Starting the next round unlocks OncePerRound again.
    game.start_round().unwrap();
    let p_next = game.public.active_player;
    game.public.active_player = p;
    let _ = p_next;
    assert_eq!(game.legal_anytime_actions(p).len(), 1);
    game.apply_free(p, action).unwrap();
    assert_eq!(game.public.players[p].supply.clay, 2);
}

#[test]
fn v10_multi_rate_mix_d162_pattern() {
    let mut game = game_with_cards(4, 2, vec![d162_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_D162");
    game.public.players[p].supply.clay = 5;

    // Duplicate rate index rejected.
    assert!(game
        .apply_free(
            p,
            FreeAction::CardAnytime {
                card_id: "V10_D162".into(),
                effect_index: 0,
                payload: AnytimePayload::RateMix(vec![(0, 1), (0, 1)]),
            }
        )
        .is_err());

    // Combined 2:1 + 3:2 => 5 clay -> 3 stone.
    game.apply_free(
        p,
        FreeAction::CardAnytime {
            card_id: "V10_D162".into(),
            effect_index: 0,
            payload: AnytimePayload::RateMix(vec![(0, 1), (1, 1)]),
        },
    )
    .unwrap();
    assert_eq!(game.public.players[p].supply.clay, 0);
    assert_eq!(game.public.players[p].supply.stone, 3);
}

#[test]
fn v10_future_round_space_placement_b069_pattern_and_r13_r14_caps() {
    let mut game = game_with_cards(5, 2, vec![b069_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_B069");
    game.public.players[p].supply.clay = 4;
    game.public.players[p].supply.food = 4;
    while game.public.round < 13 {
        game.start_round().unwrap();
    }

    let action = FreeAction::CardAnytime {
        card_id: "V10_B069".into(),
        effect_index: 0,
        payload: AnytimePayload::Simple,
    };
    assert!(game.is_hard_commit(&action));

    // In round 13, offsets [1, 2] place only on round 14 (no round 15).
    game.apply_free(p, action.clone()).unwrap();
    assert!(game.public.players[p]
        .round_space_deliveries
        .contains_key(&14));
    assert!(!game.public.players[p]
        .round_space_deliveries
        .contains_key(&15));

    // In round 14, no future round spaces remain -> rejected.
    game.start_round().unwrap();
    assert!(game.apply_free(p, action).is_err());
}

#[test]
fn v10_deposit_and_free_major_improvement_e027_pattern() {
    let mut game = game_with_cards(6, 2, vec![e027_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_E027");
    game.public.players[p].supply.food = 8;

    let deposit = FreeAction::CardAnytime {
        card_id: "V10_E027".into(),
        effect_index: 0,
        payload: AnytimePayload::Quantity(5),
    };
    assert!(game.is_hard_commit(&deposit));
    game.apply_free(p, deposit).unwrap();

    // 5 stored food is insufficient to buy (needs 6).
    let target_imp = game.public.improvement_market[0];
    let buy = FreeAction::CardAnytime {
        card_id: "V10_E027".into(),
        effect_index: 1,
        payload: AnytimePayload::ActionDetail(Box::new(Detail::Buy {
            improvement: target_imp,
            instant_bake: 0,
        })),
    };
    assert!(game.apply_free(p, buy.clone()).is_err());

    // Deposit 1 more food (total 6) and acquire the major improvement for free.
    game.apply_free(
        p,
        FreeAction::CardAnytime {
            card_id: "V10_E027".into(),
            effect_index: 0,
            payload: AnytimePayload::Quantity(1),
        },
    )
    .unwrap();
    let market_before = game.public.improvement_market.len();
    game.apply_free(p, buy).unwrap();
    assert_eq!(game.public.improvement_market.len(), market_before - 1);
    assert!(game.public.players[p].improvements.contains(&target_imp));
    assert!(game.public.card_accumulations.is_empty());
}

#[test]
fn v10_anytime_renovate_to_stone_d013_pattern() {
    let mut game = game_with_cards(7, 2, vec![d013_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_D013");
    game.public.players[p].supply.reed = 1;
    game.public.players[p].supply.stone = 1; // needs 2 for 2 rooms

    let action = FreeAction::CardAnytime {
        card_id: "V10_D013".into(),
        effect_index: 0,
        payload: AnytimePayload::Simple,
    };
    assert!(game.apply_free(p, action.clone()).is_err());
    assert_eq!(game.public.players[p].house, House::Wood);

    game.public.players[p].supply.stone = 2;
    game.apply_free(p, action.clone()).unwrap();
    assert_eq!(game.public.players[p].house, House::Stone);
    assert_eq!(game.public.players[p].supply.reed, 0);
    assert_eq!(game.public.players[p].supply.stone, 0);

    // Already Stone & OncePerGame -> rejected.
    assert!(game.apply_free(p, action).is_err());
}

#[test]
fn v10_per_turn_cap_enforced_and_resets_on_new_round() {
    let mut game = game_with_cards(8, 2, vec![c139_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_C139");
    game.public.players[p].supply.reed = u32::from(MAX_FREE_ACTIONS_PER_TURN) + 5;

    let action = FreeAction::CardAnytime {
        card_id: "V10_C139".into(),
        effect_index: 0,
        payload: AnytimePayload::Quantity(1),
    };
    for _ in 0..MAX_FREE_ACTIONS_PER_TURN {
        game.apply_free(p, action.clone()).unwrap();
    }
    assert!(game.legal_anytime_actions(p).is_empty());
    assert!(game.apply_free(p, action.clone()).is_err());

    // Starting a new round resets the per-turn counter.
    game.start_round().unwrap();
    game.public.active_player = p;
    game.apply_free(p, action).unwrap();
}

#[test]
fn v10_legal_anytime_actions_is_observation_independent() {
    let mut game = game_with_cards(9, 2, vec![c139_style_card(), d162_style_card()]);
    let p = game.public.active_player;
    let other = 1 - p;
    give_played_card(&mut game, p, "V10_C139");
    give_played_card(&mut game, p, "V10_D162");
    game.public.players[p].supply.reed = 2;
    game.public.players[p].supply.clay = 3;

    let baseline = game.legal_anytime_actions(p);
    assert_eq!(baseline.len(), 3);

    // Perturbing hidden state (opponent hand + hidden round deck) must not change legal_anytime_actions.
    game.cards.hands[other].push("HIDDEN_CARD".into());
    game.hidden_round_deck.reverse();
    let after_hidden_mutation = game.legal_anytime_actions(p);
    assert_eq!(baseline, after_hidden_mutation);
}

#[test]
fn v10_save_load_preserves_state_hash_and_integrity_hash() {
    let mut game = game_with_cards(10, 2, vec![c139_style_card(), e027_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_C139");
    give_played_card(&mut game, p, "V10_E027");
    game.public.players[p].supply.reed = 2;
    game.public.players[p].supply.food = 6;

    // Reset log after test-only setup? Save/load checks integrity_hash directly,
    // so test save_json -> load_json round-trip on a fresh state with no hand setup.
    let _ = Improvement::Fireplace2;
    game.apply_free(
        p,
        FreeAction::CardAnytime {
            card_id: "V10_C139".into(),
            effect_index: 0,
            payload: AnytimePayload::Quantity(1),
        },
    )
    .unwrap();
    game.apply_free(
        p,
        FreeAction::CardAnytime {
            card_id: "V10_E027".into(),
            effect_index: 0,
            payload: AnytimePayload::Quantity(3),
        },
    )
    .unwrap();

    let json = game.save_json().expect("save_json");
    let parsed: Game = serde_json::from_str(&json).expect("deserialize saved game");
    assert_eq!(parsed.state_hash(), game.state_hash());
    assert_eq!(parsed.integrity_hash(), game.integrity_hash());
}

#[test]
<<<<<<< HEAD
fn v10_future_round_space_placement_animal_cost_b157_pattern() {
    let mut game = game_with_cards(11, 2, vec![b157_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_B157");
    // Give the player 1 sheep, 1 boar, 1 cattle using stables (simpler than pastures)
    // Stable at cell 1 (adjacent to room at cell 0)
    game.public.players[p].farm[1].stable = true;
    game.public.players[p].farm[1].stable_animal = Some(Animal::Sheep);
    // Stable at cell 6 (adjacent to room at cell 5)
    game.public.players[p].farm[6].stable = true;
    game.public.players[p].farm[6].stable_animal = Some(Animal::Boar);
    // Stable at cell 11
    game.public.players[p].farm[11].stable = true;
    game.public.players[p].farm[11].stable_animal = Some(Animal::Cattle);

    // In round 1, offsets [3, 5, 7] place on rounds 4, 6, 8
    let legal = game.legal_anytime_actions(p);
    assert_eq!(legal.len(), 3); // One action per animal choice
    for action in &legal {
        if let FreeAction::CardAnytime { payload, .. } = action {
            if let AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost { animal } = payload {
                assert!([Animal::Sheep, Animal::Boar, Animal::Cattle].contains(animal));
            } else {
                panic!("expected PlaceOnFutureRoundSpacesAnimalCost payload");
            }
        } else {
            panic!("expected CardAnytime action");
        }
    }

    // Execute with Sheep
    let sheep_action = FreeAction::CardAnytime {
        card_id: "V10_B157".into(),
        effect_index: 0,
        payload: AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost {
            animal: Animal::Sheep,
        },
    };
    assert!(game.is_hard_commit(&sheep_action));
    game.apply_free(p, sheep_action).unwrap();

    // Sheep should be gone, food placed on rounds 4, 6, 8
    assert_eq!(game.public.players[p].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[p].animal_count(Animal::Boar), 1);
    assert_eq!(game.public.players[p].animal_count(Animal::Cattle), 1);
    assert!(game.public.players[p]
        .round_space_deliveries
        .contains_key(&4));
    assert!(game.public.players[p]
        .round_space_deliveries
        .contains_key(&6));
    assert!(game.public.players[p]
        .round_space_deliveries
        .contains_key(&8));
    for round in [4, 6, 8] {
        let deliveries = &game.public.players[p].round_space_deliveries[&round];
        assert_eq!(deliveries.len(), 1);
        assert!(matches!(
            deliveries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1
            }
        ));
    }

    // Now try with Boar
    let boar_action = FreeAction::CardAnytime {
        card_id: "V10_B157".into(),
        effect_index: 0,
        payload: AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost {
            animal: Animal::Boar,
        },
    };
    game.apply_free(p, boar_action).unwrap();
    assert_eq!(game.public.players[p].animal_count(Animal::Boar), 0);

    // Cattle should still be available
    let cattle_action = FreeAction::CardAnytime {
        card_id: "V10_B157".into(),
        effect_index: 0,
        payload: AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost {
            animal: Animal::Cattle,
        },
    };
    game.apply_free(p, cattle_action).unwrap();
    assert_eq!(game.public.players[p].animal_count(Animal::Cattle), 0);

    // No animals left -> no legal actions
    assert!(game.legal_anytime_actions(p).is_empty());
}

#[test]
fn v10_future_round_space_placement_animal_cost_rejected_when_no_animals() {
    let mut game = game_with_cards(12, 2, vec![b157_style_card()]);
    let p = game.public.active_player;
    give_played_card(&mut game, p, "V10_B157");
    // No animals on farm
    assert!(game.legal_anytime_actions(p).is_empty());
=======
fn e124_blocks_only_its_owners_voluntary_discard_not_exchange() {
    let e124 = agricola_re_ai::cards::verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E124")
        .expect("E124 definition");
    let exchange = make_card(
        "E124_TEST_EXCHANGE",
        vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::Exchange {
                rates: vec![AnytimeExchangeRate {
                    cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
                    gain: vec![(Good::Food, 1)],
                }],
                allow_batch_quantity: false,
            },
        })],
    );
    let mut game = game_with_cards(124, 2, vec![e124, exchange]);
    let owner = game.public.active_player;
    let other = (owner + 1) % 2;
    give_played_card(&mut game, owner, "E124_TEST_EXCHANGE");
    for player in &mut game.public.players {
        player.supply.wood = 3;
        player.supply.stone = 3;
        player.supply.clay = 1;
    }
    let discard = |good| FreeAction::DiscardGood { good, quantity: 1 };
    // Merely having the card defined does not restrict anyone.
    assert!(game.validate_free(owner, &discard(Good::Wood)).is_ok());
    give_played_card(&mut game, owner, "E124");
    let before = game.state_hash();
    let log_len = game.log.events.len();
    for good in [Good::Wood, Good::Stone] {
        assert!(game.validate_free(owner, &discard(good)).is_err());
        assert!(game
            .apply_free(owner, discard(good))
            .unwrap_err()
            .contains("E124"));
    }
    assert_eq!(game.state_hash(), before);
    assert_eq!(game.log.events.len(), log_len);

    game.apply_free(owner, discard(Good::Clay)).unwrap();
    game.apply_free(
        owner,
        FreeAction::CardAnytime {
            card_id: "E124_TEST_EXCHANGE".into(),
            effect_index: 0,
            payload: AnytimePayload::Quantity(1),
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.clay, 0);
    assert_eq!(game.public.players[owner].supply.wood, 2);
    assert_eq!(game.public.players[owner].supply.stone, 2);

    for good in [Good::Wood, Good::Stone] {
        game.apply_free(other, discard(good)).unwrap();
    }
    assert_eq!(game.public.players[other].supply.wood, 2);
    assert_eq!(game.public.players[other].supply.stone, 2);
}

#[test]
fn e124_normal_lessons_joinery_payment_and_save_replay() {
    let e124 = agricola_re_ai::cards::verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E124")
        .expect("E124 definition");
    let fixture = game_with_cards(124, 2, vec![e124]);
    let mut hands = fixture.cards.hands.clone();
    let occupation = hands[0]
        .iter_mut()
        .find(|id| id.as_str() == "PAD_OCC_0")
        .expect("seat 0 has its first filler occupation");
    *occupation = "E124".to_owned();
    let mut game = (1..=32)
        .map(|seed| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                fixture.card_set.as_ref().clone(),
                hands.clone(),
                0,
            )
            .expect("legal initial hands with E124")
        })
        .find(|game| game.public.revealed.contains(&RoundCard::MajorImprovement))
        .expect("Major Improvement is revealed in at least one first round");

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E124".to_owned(),
        },
    })
    .expect("E124 can be played through ordinary Lessons");
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.stone, 2);
    let discard = FreeAction::DiscardGood {
        good: Good::Stone,
        quantity: 1,
    };
    assert!(game.apply_free(0, discard).is_err());

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("the other seat takes a normal action");
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Joinery,
            instant_bake: 0,
        },
    })
    .expect("Joinery can still be bought with 2 wood and 2 stone");
    let player = &game.public.players[0];
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.supply.stone, 0);
    assert!(player.improvements.contains(&Improvement::Joinery));

    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert!(restored.public.players[0]
        .improvements
        .contains(&Improvement::Joinery));
>>>>>>> origin/main
}

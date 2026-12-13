//! End-to-end tests for the `trigger: anytime` foundation (`CardEffect::AnytimeExchange`,
//! `FreeAction::CardExchange`, `Game::available_card_free_actions`) and B080 硬磁器
//! (Hard Porcelain).

use agricola_re_ai::card_pool::{CardReview, Eligibility, ReviewStatus};
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_b_cards, verified_basic_card_set, AnytimeExchangeOption,
    AnytimeFrequency, AnytimeReserve, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, FreeAction};
use agricola_re_ai::model::{Animal, Good, Space, Tile};
use agricola_re_ai::registry::{build_default_registry, CardRegistryBuilder};
use agricola_re_ai::validation::check_replay;
use agricola_re_ai::{Config, Game};

fn b080_definition() -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|c| c.id == "B080")
        .expect("B080 must be defined in verified_band_b_cards")
}

fn card_set_with_extra(extra: Vec<CardDefinition>) -> CardSet {
    let mut set = verified_basic_card_set(2).expect("verified_basic_card_set(2) must build");
    for card in extra {
        if set.definition(&card.id).is_none() {
            set.definitions.push(card);
        }
    }
    set
}

fn game_with_extra_cards(extra: Vec<CardDefinition>) -> Game {
    let set = card_set_with_extra(extra);
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, set).expect("game creation with extended card set must succeed")
}

fn test_review(card_id: &str) -> CardReview {
    CardReview {
        card_id: card_id.to_owned(),
        review_status: ReviewStatus::Unverified,
        eligible_at_2: Eligibility::Yes,
        eligible_at_3: Eligibility::Yes,
        eligible_at_4: Eligibility::Yes,
    }
}

#[test]
fn b080_is_registered_in_default_registry_and_card_set_for_game() {
    let registry = build_default_registry().expect("default registry must freeze");
    let entry = registry
        .get_by_external("B080")
        .expect("B080 must be present in default CardRegistry");
    assert_eq!(entry.kind, CardKind::MinorImprovement);
    assert_eq!(entry.cost, vec![(Good::Clay, 1)]);
    assert_eq!(entry.points, 0);

    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition("B080").is_some(),
            "B080 must be present in card_set_for_game({players}, true)"
        );
        assert!(set.validate(players).is_ok());
    }
}

#[test]
fn b080_all_three_exchange_rates_work_and_are_repeatable() {
    let mut game = game_with_extra_cards(vec![b080_definition()]);
    game.public.players[0].played_cards.push("B080".to_owned());
    game.public.players[0].supply.clay = 9;
    game.public.players[0].supply.stone = 0;

    // All three rates (2->1, 3->2, 4->3) are available when holding 9 clay.
    let available = game.available_card_free_actions(0);
    assert_eq!(
        available,
        vec![
            FreeAction::CardExchange {
                card_id: "B080".to_owned(),
                option: 0,
            },
            FreeAction::CardExchange {
                card_id: "B080".to_owned(),
                option: 1,
            },
            FreeAction::CardExchange {
                card_id: "B080".to_owned(),
                option: 2,
            },
        ]
    );

    // B080-exchange-4: 4 clay -> 3 stone
    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "B080".to_owned(),
            option: 2,
        },
    )
    .expect("4 clay -> 3 stone must succeed");
    assert_eq!(game.public.players[0].supply.clay, 5);
    assert_eq!(game.public.players[0].supply.stone, 3);

    // B080-exchange-3: 3 clay -> 2 stone (repeatable in same round)
    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "B080".to_owned(),
            option: 1,
        },
    )
    .expect("3 clay -> 2 stone must succeed");
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.stone, 5);

    // With 2 clay remaining, only option 0 (2->1) is available.
    assert_eq!(
        game.available_card_free_actions(0),
        vec![FreeAction::CardExchange {
            card_id: "B080".to_owned(),
            option: 0,
        }]
    );

    // B080-exchange-2: 2 clay -> 1 stone
    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "B080".to_owned(),
            option: 0,
        },
    )
    .expect("2 clay -> 1 stone must succeed");
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.stone, 6);

    // No clay left: no options available and apply_free rejects.
    assert!(game.available_card_free_actions(0).is_empty());
    assert!(game
        .apply_free(
            0,
            FreeAction::CardExchange {
                card_id: "B080".to_owned(),
                option: 0,
            },
        )
        .is_err());
}

#[test]
fn b080_rejects_unplayed_card_and_invalid_option() {
    let mut game = game_with_extra_cards(vec![b080_definition()]);
    game.public.players[0].supply.clay = 10;

    // Not played yet -> unavailable and rejected.
    assert!(game.available_card_free_actions(0).is_empty());
    assert!(game
        .validate_free(
            0,
            &FreeAction::CardExchange {
                card_id: "B080".to_owned(),
                option: 0,
            },
        )
        .is_err());

    // Play card, then test out-of-bounds option index.
    game.public.players[0].played_cards.push("B080".to_owned());
    assert!(game
        .apply_free(
            0,
            FreeAction::CardExchange {
                card_id: "B080".to_owned(),
                option: 3,
            },
        )
        .is_err());
    // Failed call must not mutate supply.
    assert_eq!(game.public.players[0].supply.clay, 10);
}

#[test]
fn b080_free_action_preserves_replay_and_save_load_integrity() {
    let config = Config {
        players: 2,
        seed: 77,
        additional_action_space_enabled: false,
    };
    let set = card_set_with_extra(vec![b080_definition()]);
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .take(14)
        .map(|c| c.id.clone())
        .collect();
    let other_minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B080")
        .take(13)
        .map(|c| c.id.clone())
        .collect();
    let mut hand0 = Vec::with_capacity(14);
    hand0.extend_from_slice(&occs[0..7]);
    hand0.push("B080".to_owned());
    hand0.extend_from_slice(&other_minors[0..6]);
    let mut hand1 = Vec::with_capacity(14);
    hand1.extend_from_slice(&occs[7..14]);
    hand1.extend_from_slice(&other_minors[6..13]);

    let mut game =
        Game::with_cards_and_hands(config, set, vec![hand0, hand1]).expect("game with hands");

    // Round 1: P0 -> ClayPit (1 clay), P1 -> Forest, P0 -> MeetingPlace (play B080, pays 1 clay),
    // P1 -> DayLaborer.
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B080".to_owned(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Round 2: P0 -> ClayPit (1 clay), P1 -> Forest, P0 -> ReedBank, P1 -> Fishing.
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();

    // Round 3: P0 -> ClayPit (now P0 has 2 clay!), then trigger B080 2 clay -> 1 stone.
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.stone, 0);

    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "B080".to_owned(),
            option: 0,
        },
    )
    .expect("B080 free exchange must succeed");
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.stone, 1);

    check_replay(&game).expect("replay and save/load round-trip must succeed after CardExchange");
}

#[test]
fn anytime_exchange_validation_accepts_animal_only_receive_and_rejects_malformed() {
    // Regression test for PR #631: animal-only receive (like C050: sheep + boar -> cattle)
    // must pass both CardSet::validate and CardRegistryBuilder::freeze.
    let animal_exchange = CardDefinition {
        use_limit: None,
        id: "C050".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AnytimeExchange {
            frequency: AnytimeFrequency::EachTime,
            options: vec![AnytimeExchangeOption {
                give: vec![],
                give_animals: vec![Animal::Sheep, Animal::Boar],
                receive: vec![],
                receive_animals: vec![Animal::Cattle],
                points: 0,
                reserve: None,
            }],
        }],
        post_play: PostPlayDestination::PlayedArea,
    };

    let set = card_set_with_extra(vec![animal_exchange.clone()]);
    assert!(
        set.validate(2).is_ok(),
        "CardSet::validate must accept animal-only receive option"
    );

    let builder = CardRegistryBuilder::new().add_card(
        animal_exchange.id.clone(),
        animal_exchange.kind,
        animal_exchange.cost.clone(),
        animal_exchange.points,
        animal_exchange.effects.clone(),
        animal_exchange.use_limit,
        animal_exchange.post_play,
        test_review("C050"),
    );
    assert!(
        builder.and_then(|b| b.freeze()).is_ok(),
        "CardRegistryBuilder::freeze must accept animal-only receive option"
    );

    // Execute the animal-only exchange end-to-end: 1 sheep + 1 boar -> 1 cattle.
    let mut game = game_with_extra_cards(vec![animal_exchange]);
    let p = &mut game.public.players[0];
    p.played_cards.push("C050".to_owned());
    p.pet = Some(Animal::Sheep);
    p.farm[3].tile = Tile::Empty;
    p.farm[3].stable = true;
    p.farm[3].stable_animal = Some(Animal::Boar);

    assert_eq!(game.available_card_free_actions(0).len(), 1);
    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "C050".to_owned(),
            option: 0,
        },
    )
    .expect("sheep + boar -> cattle exchange must succeed");

    let p = &game.public.players[0];
    assert_eq!(p.pet, None);
    assert_eq!(p.farm[3].stable_animal, Some(Animal::Cattle));

    // Malformed option (no payment) must be rejected by both validators.
    let no_payment = CardDefinition {
        use_limit: None,
        id: "E168".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AnytimeExchange {
            frequency: AnytimeFrequency::EachTime,
            options: vec![AnytimeExchangeOption {
                give: vec![],
                give_animals: vec![],
                receive: vec![(Good::Food, 1)],
                receive_animals: vec![],
                points: 0,
                reserve: None,
            }],
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    assert!(card_set_with_extra(vec![no_payment.clone()])
        .validate(2)
        .is_err());
    let bad_builder = CardRegistryBuilder::new().add_card(
        no_payment.id.clone(),
        no_payment.kind,
        no_payment.cost.clone(),
        no_payment.points,
        no_payment.effects.clone(),
        no_payment.use_limit,
        no_payment.post_play,
        test_review("E168"),
    );
    assert!(bad_builder.and_then(|b| b.freeze()).is_err());
}

#[test]
fn anytime_frequency_once_per_round_once_per_game_points_and_reserve() {
    let round_card = CardDefinition {
        use_limit: None,
        id: "TEST_ROUND".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AnytimeExchange {
            frequency: AnytimeFrequency::OncePerRound,
            options: vec![AnytimeExchangeOption {
                give: vec![(Good::Grain, 1)],
                give_animals: vec![],
                receive: vec![(Good::Food, 2)],
                receive_animals: vec![],
                points: 1,
                reserve: Some(AnytimeReserve {
                    good: Good::Vegetable,
                    amount: 1,
                    offsets: vec![1, 2],
                }),
            }],
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let game_card = CardDefinition {
        use_limit: None,
        id: "TEST_GAME".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AnytimeExchange {
            frequency: AnytimeFrequency::OncePerGame,
            options: vec![AnytimeExchangeOption {
                give: vec![(Good::Wood, 1)],
                give_animals: vec![],
                receive: vec![(Good::Stone, 1)],
                receive_animals: vec![],
                points: 0,
                reserve: None,
            }],
        }],
        post_play: PostPlayDestination::PlayedArea,
    };

    let mut game = game_with_extra_cards(vec![round_card, game_card]);
    game.public.players[0]
        .played_cards
        .extend(["TEST_ROUND".to_owned(), "TEST_GAME".to_owned()]);
    game.public.players[0].supply.grain = 3;
    game.public.players[0].supply.wood = 3;
    let initial_food = game.public.players[0].supply.food;

    // Trigger OncePerRound card: gains food, bonus_points, and schedules vegetable on rounds 2 & 3.
    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "TEST_ROUND".to_owned(),
            option: 0,
        },
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.food, initial_food + 2);
    assert_eq!(game.public.players[0].bonus_points, 1);
    assert!(game.public.players[0]
        .round_space_deliveries
        .contains_key(&2));
    assert!(game.public.players[0]
        .round_space_deliveries
        .contains_key(&3));

    // Second use in same round must fail.
    assert!(game
        .apply_free(
            0,
            FreeAction::CardExchange {
                card_id: "TEST_ROUND".to_owned(),
                option: 0,
            },
        )
        .is_err());

    // Trigger OncePerGame card.
    game.apply_free(
        0,
        FreeAction::CardExchange {
            card_id: "TEST_GAME".to_owned(),
            option: 0,
        },
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.stone, 1);
    assert!(game
        .apply_free(
            0,
            FreeAction::CardExchange {
                card_id: "TEST_GAME".to_owned(),
                option: 0,
            },
        )
        .is_err());

    // Simulate round transition clearing per-round card_uses (card_uses_game persists).
    game.public.card_uses.clear();
    game.public.round = 2;

    // OncePerRound resets; OncePerGame stays exhausted.
    assert_eq!(
        game.available_card_free_actions(0),
        vec![FreeAction::CardExchange {
            card_id: "TEST_ROUND".to_owned(),
            option: 0,
        }]
    );
    assert!(game
        .apply_free(
            0,
            FreeAction::CardExchange {
                card_id: "TEST_ROUND".to_owned(),
                option: 0,
            },
        )
        .is_ok());
    assert!(game
        .apply_free(
            0,
            FreeAction::CardExchange {
                card_id: "TEST_GAME".to_owned(),
                option: 0,
            },
        )
        .is_err());
}

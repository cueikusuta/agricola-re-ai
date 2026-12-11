use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, CardSet, HomeStage, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn game(effects_for_card: Vec<CardEffect>) -> Game {
    let mut definitions = Vec::new();
    let mut hands = vec![Vec::new(), Vec::new()];
    for (player, hand) in hands.iter_mut().enumerate() {
        for (kind, prefix) in [
            (CardKind::Occupation, "O"),
            (CardKind::MinorImprovement, "M"),
        ] {
            for index in 0..7 {
                let id = format!("{prefix}{player}_{index}");
                let effects = if id == "M0_0" {
                    effects_for_card.clone()
                } else {
                    vec![]
                };
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects,
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config::default(),
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn home_sites_run_once_and_replay_round_end() {
    let mut game = game(vec![
        CardEffect::HomeGain {
            stage: HomeStage::Start,
            round: None,
            good: Good::Stone,
            amount: 1,
        },
        CardEffect::HomeGain {
            stage: HomeStage::Return,
            round: None,
            good: Good::Reed,
            amount: 2,
        },
        CardEffect::HomeGain {
            stage: HomeStage::AfterReturn,
            round: None,
            good: Good::Grain,
            amount: 3,
        },
        CardEffect::HomeGain {
            stage: HomeStage::AfterHome,
            round: None,
            good: Good::Vegetable,
            amount: 4,
        },
        CardEffect::HomeGain {
            stage: HomeStage::RoundEnd,
            round: None,
            good: Good::Food,
            amount: 5,
        },
    ]);
    let food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "M0_0".into(),
        },
    })
    .unwrap();
    for space in [Space::Forest, Space::ClayPit, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 2);
    let supply = &game.public.players[0].supply;
    assert_eq!(
        (
            supply.stone,
            supply.reed,
            supply.grain,
            supply.vegetable,
            supply.food
        ),
        (1, 2, 3, 4, food + 5)
    );
    let saved = game.save_json().unwrap();
    let loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.public.players[0].supply, *supply);
}

#[test]
fn home_gain_is_available_when_automatic_feeding_is_planned() {
    let mut game = game(vec![CardEffect::HomeGain {
        stage: HomeStage::Start,
        round: None,
        good: Good::Food,
        amount: 2,
    }]);
    for _ in 0..3 {
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.food, 2);
    for space in [Space::Forest, Space::ClayPit] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "M0_0".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].begging, 0);
    assert_eq!(game.public.players[0].supply.food, 0);
    Game::load_json(&game.save_json().unwrap()).unwrap();
}

#[test]
fn round_end_gain_occurs_after_harvest_feeding() {
    let mut game = game(vec![CardEffect::HomeGain {
        stage: HomeStage::RoundEnd,
        round: None,
        good: Good::Food,
        amount: 2,
    }]);
    for _ in 0..3 {
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    for space in [Space::Forest, Space::ClayPit] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "M0_0".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].begging, 2);
    assert_eq!(game.public.players[0].supply.food, 2);
}

#[test]
fn round_end_effect_can_target_one_round() {
    let mut game = game(vec![CardEffect::HomeGain {
        stage: HomeStage::RoundEnd,
        round: Some(2),
        good: Good::Food,
        amount: 3,
    }]);
    let initial_food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "M0_0".into(),
        },
    })
    .unwrap();
    for space in [Space::Forest, Space::ClayPit, Space::GrainSeeds] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.players[0].supply.food, initial_food);
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.food, initial_food + 3);
    Game::load_json(&game.save_json().unwrap()).unwrap();
}

use super::*;

fn b167_web_game(seed: u64, players: usize) -> Game {
    use crate::cards::{
        verified_band_b_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
    };

    let actual = verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B167")
        .expect("B167 definition in band B");
    let mut definitions = vec![actual];
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B167".to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let num = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..num {
                let id = format!("B167_WEB_{kind:?}_{seat}_{index}");
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

/// Four-player game reached through legal actions only: seat 0 plays a setup
/// occupation for 20 food and 12 wood, builds two one-cell pastures with
/// Fencing, and both rounds' actions are recorded so save/replay validation
/// covers the B167 decision.
fn b167_actual_game(seed: u64) -> Game {
    use crate::cards::{
        verified_band_b_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};

    let b167 = verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B167")
        .expect("B167 definition in band B");
    let setup = CardDefinition {
        id: "B167_SETUP".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 20,
            },
            CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: 12,
            },
        ],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut definitions = vec![b167, setup];
    let mut hands = vec![
        vec!["B167_SETUP".to_owned(), "B167".to_owned()],
        vec![],
        vec![],
        vec![],
    ];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let num = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..num {
                let id = format!("B167_ACT_{kind:?}_{seat}_{index}");
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    let quiet = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::ResourceMarket,
    ];
    super::a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "B167_SETUP".to_owned(),
        },
    );
    let other_round = |game: &mut Game| {
        for seat in 1..=3 {
            let space = quiet
                .iter()
                .copied()
                .find(|space| game.available_spaces().contains(space))
                .expect("a quiet action space for the opponent");
            super::a129_use_space(game, seat, space, Detail::None);
        }
        assert_eq!(game.public.active_player, 0);
    };
    other_round(&mut game);
    assert_eq!(game.public.round, 1);
    super::a129_use_space(
        &mut game,
        0,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![1], vec![2]],
        },
    );
    other_round(&mut game);
    assert_eq!(game.public.round, 2);
    assert!(!game.public.finished);
    game
}

fn play_b167(game: &mut Game) -> Result<crate::pending::Transition, String> {
    use crate::engine::{Action, Detail};

    game.public.active_player = 0;
    game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B167".to_owned(),
        },
    })
}

#[test]
fn b167_play_offers_optional_pay_two_food_bundle() {
    use super::replay::assert_session_replay;
    use crate::engine::Detail;
    use crate::model::{Animal, Good};

    let game = b167_actual_game(167);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "B167".to_owned() },
        }))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "b167_stable_master");
    assert_eq!(decision["food_cost"], 2);
    let id = decision["decision_id"].as_u64().unwrap();

    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"]["type"], "b167_stable_master");

    let before = session.game.save_json().unwrap();
    for input in [
        json!({"decision_id": id + 1, "confirmed": true}),
        json!({"decision_id": id}),
        json!({"decision_id": id, "confirmed": "yes"}),
    ] {
        assert!(session.resolve_decision(&input).is_err());
        assert_eq!(session.game.save_json().unwrap(), before);
    }

    let food_before = session.game.public.players[0].supply.get(Good::Food);
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Food), food_before - 2);
    assert_eq!(player.animal_count(Animal::Sheep), 1);
    assert_eq!(player.animal_count(Animal::Boar), 1);
    assert_eq!(player.animal_count(Animal::Cattle), 1);
    assert!(!session.game.has_pending());
    assert_session_replay(&mut session);
}

#[test]
fn b167_decline_keeps_food_and_grants_nothing() {
    use super::replay::assert_session_replay;
    use crate::engine::Detail;
    use crate::model::{Animal, Good};

    let game = b167_actual_game(168);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "B167".to_owned() },
        }))
        .unwrap();
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"]["type"], "b167_stable_master");
    let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
    let food_before = session.game.public.players[0].supply.get(Good::Food);
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Food), food_before);
    assert_eq!(player.animal_count(Animal::Sheep), 0);
    assert_eq!(player.animal_count(Animal::Boar), 0);
    assert_eq!(player.animal_count(Animal::Cattle), 0);
    assert!(!session.game.has_pending());
    assert_session_replay(&mut session);
}

#[test]
fn b167_is_rejected_below_four_players() {
    for players in [2, 3] {
        let mut game = b167_web_game(167, players);
        assert!(
            play_b167(&mut game).is_err(),
            "B167 must not be playable with {players} players"
        );
    }
}

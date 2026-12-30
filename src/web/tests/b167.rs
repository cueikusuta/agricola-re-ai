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

fn seed_b167_housing(game: &mut Game) {
    use crate::model::Good;

    let player = &mut game.public.players[0];
    player.supply.set(Good::Food, 20);
    for cell in player.farm.iter_mut().take(4).skip(1) {
        cell.stable = true;
    }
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
    use crate::model::{Animal, Good};
    use crate::pending::Transition;

    let mut game = b167_web_game(167, 4);
    seed_b167_housing(&mut game);
    let transition = play_b167(&mut game).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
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

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Food), 18);
    assert_eq!(player.animal_count(Animal::Sheep), 1);
    assert_eq!(player.animal_count(Animal::Boar), 1);
    assert_eq!(player.animal_count(Animal::Cattle), 1);
    assert!(!session.game.has_pending());
    assert_session_replay(&mut session);
}

#[test]
fn b167_decline_keeps_food_and_grants_nothing() {
    use super::replay::assert_session_replay;
    use crate::model::{Animal, Good};
    use crate::pending::Transition;

    let mut game = b167_web_game(168, 4);
    seed_b167_housing(&mut game);
    assert!(matches!(play_b167(&mut game), Ok(Transition::Paused(_))));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"]["type"], "b167_stable_master");
    let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Food), 20);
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
        seed_b167_housing(&mut game);
        assert!(
            play_b167(&mut game).is_err(),
            "B167 must not be playable with {players} players"
        );
    }
}

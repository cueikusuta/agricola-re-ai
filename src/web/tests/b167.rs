use super::*;

fn b167_web_game(seed: u64) -> Game {
    use crate::cards::{
        verified_band_b_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
    };

    let actual = verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B167")
        .expect("B167 definition in band B");
    let mut definitions = vec![actual];
    let mut hands = vec![vec!["B167".to_owned()], Vec::new()];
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
            players: 2,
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
    use crate::model::{Good, Pasture, Tile};

    let player = &mut game.public.players[0];
    player.supply.set(Good::Food, 20);
    for (id, cell) in [(1u8, 1usize), (2u8, 2usize)] {
        player.farm[cell].tile = Tile::Pasture { id };
        player.pastures.push(Pasture {
            id,
            cells: vec![cell],
            animal: None,
            quantity: 0,
        });
    }
}

fn play_b167(game: &mut Game) -> crate::pending::Transition {
    use crate::engine::{Action, Detail};

    game.public.active_player = 0;
    game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B167".to_owned(),
        },
    })
    .unwrap()
}

#[test]
fn b167_play_offers_optional_pay_two_food_bundle() {
    use crate::model::{Animal, Good};
    use crate::pending::Transition;

    let mut game = b167_web_game(167);
    seed_b167_housing(&mut game);
    let transition = play_b167(&mut game);
    assert!(matches!(transition, Transition::Paused(_)));

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "b167_stable_master");
    assert_eq!(decision["food_cost"], 2);
    let id = decision["decision_id"].as_u64().unwrap();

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
}

#[test]
fn b167_decline_keeps_food_and_grants_nothing() {
    use crate::model::{Animal, Good};
    use crate::pending::Transition;

    let mut game = b167_web_game(168);
    seed_b167_housing(&mut game);
    assert!(matches!(play_b167(&mut game), Transition::Paused(_)));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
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
}

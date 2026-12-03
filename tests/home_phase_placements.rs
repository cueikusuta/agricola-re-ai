use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space, WorkerPlacement};

#[test]
fn placements_record_each_owner_and_survive_observation_and_save() {
    let mut game = Game::new(Config::default());
    let first = game.public.active_player;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let second = game.public.active_player;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    let expected = vec![
        WorkerPlacement {
            player: first,
            space: Space::Forest,
            newborns: 0,
        },
        WorkerPlacement {
            player: second,
            space: Space::ClayPit,
            newborns: 0,
        },
    ];
    assert_eq!(game.public.worker_placements, expected);
    assert_eq!(
        game.observation(first).unwrap().public.worker_placements,
        expected
    );
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.public.worker_placements, expected);
}

#[test]
fn modified_placement_is_rejected_on_load() {
    let mut game = Game::new(Config::default());
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let mut saved: serde_json::Value = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    saved["public"]["worker_placements"][0]["player"] =
        serde_json::json!(1 - game.public.worker_placements[0].player);
    assert!(Game::load_json(&saved.to_string()).is_err());
}

#[test]
fn round_start_clears_placement_history() {
    let mut game = Game::new(Config::default());
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.worker_placements.len(), 1);
    game.start_round().unwrap();
    assert!(game.public.worker_placements.is_empty());
}

#[test]
fn newborn_returns_from_the_family_growth_space() {
    use agricola_re_ai::model::{RoundCard, Tile};
    let mut game = Game::new(Config::default());
    let player = game.public.active_player;
    let index = game
        .hidden_round_deck
        .iter()
        .position(|card| *card == RoundCard::FamilyGrowthWithRoom)
        .unwrap();
    game.hidden_round_deck[index] = game.public.revealed[0];
    game.public.revealed[0] = RoundCard::FamilyGrowthWithRoom;
    game.public.players[player].farm[1].tile = Tile::Room;
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(
        game.public.worker_placements,
        vec![WorkerPlacement {
            player,
            space: Space::FamilyGrowthWithRoom,
            newborns: 1
        }]
    );
}

#[test]
fn legacy_save_reconstructs_placements_from_replay() {
    let mut game = Game::new(Config::default());
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let expected = game.public.worker_placements.clone();
    let mut old_game = game.clone();
    old_game.public.worker_placements.clear();
    let mut saved: serde_json::Value =
        serde_json::from_str(&old_game.save_json().unwrap()).unwrap();
    saved["public"]
        .as_object_mut()
        .unwrap()
        .remove("worker_placements");
    let restored = Game::load_json(&saved.to_string()).unwrap();
    assert_eq!(restored.public.worker_placements, expected);
    Game::load_json(&restored.save_json().unwrap()).unwrap();
}

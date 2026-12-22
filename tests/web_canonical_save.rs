//! Browser save compatibility with the engine's canonical bookkeeping stamp.
use agricola_re_ai::cards::{card_set_for_game, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::web::Session;
use serde_json::{json, Value};

const EXPERIMENTAL: &str = "D066";

fn fixture(experimental: bool) -> (Game, Action) {
    let players = if experimental { 3 } else { 2 };
    let cards = if experimental {
        let cards = card_set_for_game(players, true);
        assert!(cards.definition(EXPERIMENTAL).is_some());
        cards
    } else {
        CardSet::default()
    };
    let game = (0..4096)
        .find_map(|seed| {
            let config = Config {
                players,
                seed,
                ..Config::default()
            };
            let game = Game::with_cards(config, cards.clone()).unwrap();
            (game.public.active_player == 0
                && (!experimental || game.cards.hands[0].iter().any(|id| id == EXPERIMENTAL)))
            .then_some(game)
        })
        .expect("fixture starts on the human seat with the requested card");
    let action = if experimental {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: EXPERIMENTAL.into(),
            },
        }
    } else {
        Action {
            space: Space::Forest,
            detail: Detail::None,
        }
    };
    (game, action)
}

fn envelope(game: Value) -> Value {
    json!({
        "format": "agricola-web-save",
        "schema_version": 1,
        "session": { "mcts": false, "budget": 8 },
        "game": game,
    })
}

fn load_engine(engine_value: &Value) -> Game {
    Game::load_json(&serde_json::to_string(engine_value).unwrap()).unwrap()
}

fn open(game: &Game, save: &Value) -> Session {
    let mut session = Session::new(game.config.clone()).unwrap();
    session.import_save(save).unwrap();
    session
}

fn assert_canonical_stamp(save: &Value, expected: &Game) {
    let game = load_engine(&save["game"]);
    assert_eq!(game.state_hash(), expected.state_hash());
    assert_eq!(game.log.events, expected.log.events);
    assert_eq!(game.log.integrity_hash, Some(game.integrity_hash()));
}

#[test]
fn older_ordinary_web_saves_can_still_be_loaded_and_exported() {
    let (game, _) = fixture(false);
    // The previous Web exporter serialized the Game directly, without a stamp
    // for fresh games. Keep the legacy input accepted.
    let legacy = envelope(serde_json::to_value(&game).unwrap());
    assert!(legacy["game"]["log"].get("integrity_hash").is_none());
    let session = open(&game, &legacy);
    let canonical = session.export_save().unwrap();
    assert_eq!(canonical["schema_version"], legacy["schema_version"]);
    assert_eq!(canonical["session"], legacy["session"]);
    assert_canonical_stamp(&canonical, &game);
    assert_eq!(open(&game, &canonical).view(), session.view());
}

fn assert_refresh_after_work(experimental: bool) {
    let (game, action) = fixture(experimental);
    let sealed = envelope(serde_json::from_str(&game.save_json().unwrap()).unwrap());
    let previous_stamp = sealed["game"]["log"]["integrity_hash"].clone();
    let mut session = open(&game, &sealed);
    session
        .play(&json!({"space": action.space, "detail": action.detail}))
        .unwrap();
    let save = session.export_save().unwrap();
    assert_eq!(save["schema_version"], sealed["schema_version"]);
    assert_eq!(save["session"], sealed["session"]);
    assert_ne!(save["game"]["log"]["integrity_hash"], previous_stamp);
    let persisted = load_engine(&save["game"]);
    assert_eq!(
        persisted.log.integrity_hash,
        Some(persisted.integrity_hash())
    );
    assert_ne!(persisted.state_hash(), game.state_hash());
    assert!(persisted.log.events.len() > game.log.events.len());
    if experimental {
        assert!(persisted.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == EXPERIMENTAL));
    }
    let restored = open(&game, &save);
    assert_eq!(restored.view(), session.view());
    let reexported = restored.export_save().unwrap();
    assert_canonical_stamp(&reexported, &persisted);
    assert_eq!(reexported, save);
}

#[test]
fn normal_work_refreshes_an_imported_engine_stamp() {
    assert_refresh_after_work(false);
}

#[test]
fn experimental_card_work_refreshes_an_imported_engine_stamp() {
    assert_refresh_after_work(true);
}

#[test]
fn a_corrupt_stamp_still_cannot_replace_a_running_web_game() {
    let (game, _) = fixture(false);
    let sealed = envelope(serde_json::from_str(&game.save_json().unwrap()).unwrap());
    let mut session = open(&game, &sealed);
    let before = session.export_save().unwrap();
    let mut corrupt = sealed;
    corrupt["game"]["log"]["integrity_hash"] = json!("0".repeat(64));
    assert!(session.import_save(&corrupt).is_err());
    assert_eq!(session.export_save().unwrap(), before);
}

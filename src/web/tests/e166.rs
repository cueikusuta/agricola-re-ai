// E166 肉焼き名人 (Roastmaster) web wiring: after the owner uses Fishing or
// Traveling Players with at least 1 food on the space before collection, the
// Web must present an accept/decline `e166_roastmaster` decision, reject
// malformed answers without touching the save, resolve the acceptance
// atomically (food payment, cattle placement, paired-space addition), leave a
// decline unchanged, and keep an empty space from offering anything. The
// scripted setup turns run on `session.game` directly so they never interfere
// with the Session's automatic CPU advancing; only the verified turns go
// through `Session::play` / `Session::resolve_decision`.

use super::replay::assert_session_replay;
use super::*;

use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::Space;

/// A genuine four-player deal: the real registered E166 definition plus
/// effect-less filler occupations/minor improvements dealt by the engine's
/// own hand constructor. E166 is then played through the ordinary Lessons
/// action, never injected into a played list.
fn e166_web_game() -> Game {
    let actual = card_set_for_game(4, true)
        .definition("E166")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![vec!["E166".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let need = if kind == CardKind::Occupation && seat == 0 {
                6 // E166 already occupies one seat-0 occupation slot
            } else {
                7
            };
            for index in 0..need {
                let id = format!("E166_WEB_{kind:?}_{seat}_{index}");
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
            players: 4,
            seed: 0xE166,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

/// Seat 0 plays E166 at Lessons (a first occupation, free), seats 1-3 park on
/// harmless accumulation spaces, and the seat-0 turn returns with Fishing
/// still holding its round-1 food. No MeetingPlace use: the round-2 start
/// player stays seat 0 without relying on the start-marker action, and the
/// E166 trigger itself needs no round boundary.
fn play_e166_and_park_rivals(game: &mut Game) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E166".into(),
        },
    })
    .expect("seat 0 plays E166 at Lessons");
    for space in [Space::ClayPit, Space::ReedBank, Space::Copse] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|err| panic!("rival placement on {space:?}: {err}"));
    }
    assert_eq!(game.public.active_player, 0, "the seat-0 turn returns");
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing),
        Some(&1),
        "round 1 leaves Fishing with its natural food"
    );
    assert_eq!(
        game.public.accumulations.get(&Space::TravelingPlayers),
        Some(&1),
        "the paired accumulation holds its natural food"
    );
}

fn e166_session() -> Session {
    let mut game = e166_web_game();
    play_e166_and_park_rivals(&mut game);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
}

#[test]
fn e166_web_presents_roastmaster_offer_and_accept_applies_atomically() {
    use crate::model::{Animal, Good};

    let mut session = e166_session();
    session
        .play(&json!({"space": Space::Fishing, "detail": "None"}))
        .expect("using Fishing must succeed");
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "e166_roastmaster");
    assert_eq!(decision["source_card"], "E166");
    assert_eq!(decision["space"], "fishing");
    assert_eq!(decision["other_space"], "traveling_players");
    assert_eq!(decision["cost_good"], "food");
    assert_eq!(decision["cost_amount"], 1);
    assert_eq!(decision["animal"], "cattle");
    assert_eq!(decision["animal_amount"], 1);
    assert!(
        decision["plan"].is_object(),
        "the offer shows the derived cattle placement plan"
    );
    let id = decision["decision_id"].as_u64().unwrap();

    let food_at_pause = session.game.public.players[0].supply.get(Good::Food);
    // The placement may sit either side of a round boundary (the automatic
    // CPU advance completes the round and refills the paired accumulation),
    // so the paired-space expectations are relative to the pause state.
    let tp_at_pause = session
        .game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);

    // Rejected answers leave the offer and the board untouched.
    let before = session.export_save().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "confirmed": true}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "confirmed": "yes"}))
        .is_err());
    assert_eq!(
        session.export_save().unwrap(),
        before,
        "rejected answers change nothing"
    );

    // Accept: the collected food pays, one food lands on the paired
    // accumulation and the cattle is placed in the same atomic step.
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .expect("accept must succeed");
    let owner = &session.game.public.players[0];
    assert_eq!(
        owner.supply.get(Good::Food),
        food_at_pause - 1,
        "collected 1, paid 1, keeps one less"
    );
    // `resolve_decision` advances the CPU through the rest of the round, so the
    // round boundary refills TravelingPlayers once in addition to the E166 food
    // moved onto it.
    assert_eq!(
        session
            .game
            .public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied()
            .unwrap_or(0),
        tp_at_pause + 2,
        "E166 moves 1 food plus the round refill"
    );
    assert_eq!(owner.animal_count(Animal::Cattle), 1, "1 cattle gained");
    assert!(!session.game.has_pending());
    assert_session_replay(&mut session);
}

#[test]
fn e166_web_decline_changes_nothing() {
    use crate::model::{Animal, Good};

    let mut session = e166_session();
    session
        .play(&json!({"space": Space::Fishing, "detail": "None"}))
        .expect("using Fishing must succeed");
    assert_eq!(session.view()["decision"]["type"], "e166_roastmaster");
    let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
    let food_at_pause = session.game.public.players[0].supply.get(Good::Food);
    let tp_at_pause = session
        .game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .expect("decline must succeed");
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        food_at_pause,
        "a decline keeps the collected food"
    );
    // `resolve_decision` advances the CPU through the rest of the round, so the
    // round boundary refills TravelingPlayers once. A decline moves no E166
    // food, so the paired accumulation holds only the round refill.
    assert_eq!(
        session
            .game
            .public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied()
            .unwrap_or(0),
        tp_at_pause + 1,
        "a decline moves nothing (round refill only)"
    );
    assert_eq!(
        session.game.public.players[0].animal_count(Animal::Cattle),
        0,
        "a decline grants no cattle"
    );
    assert!(!session.game.has_pending());
    assert_session_replay(&mut session);
}

#[test]
fn e166_web_empty_space_offers_no_choice() {
    let mut game = e166_web_game();
    play_e166_and_park_rivals(&mut game);
    // Fishing is emptied without marking the space used this round: a space
    // may be worked only once per round, so draining it via
    // `game.apply(Fishing)` would consume Fishing and make the later
    // `session.play(Fishing)` illegal ("illegal space Fishing"). Emptying the
    // accumulation directly leaves Fishing unused and available for seat 0.
    game.public.accumulations.remove(&Space::Fishing);
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing),
        None,
        "Fishing holds nothing before seat 0's use"
    );
    assert_eq!(game.public.active_player, 0, "seat 0's turn");

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Fishing, "detail": "None"}))
        .expect("using empty Fishing must succeed");
    assert!(
        !session.game.has_pending(),
        "empty Fishing must not offer the E166 choice"
    );
    assert!(
        session.view()["decision"].is_null(),
        "the Web view shows no decision for an empty space"
    );
}

// E166 肉焼き名人 (Roastmaster) web wiring: after the owner uses Fishing or
// Traveling Players with at least 1 food on the space before collection, the
// Web must present an accept/decline `e166_roastmaster` decision, resolve the
// acceptance atomically (food payment, cattle placement, paired-space
// addition), leave a decline unchanged, and survive save/replay. This covers
// the previously unverified `web_test_status=not_run` path.

use super::*;
use super::replay::assert_session_replay;

fn e166_web_game() -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};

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

// Round 1 opens with a two-worker quota per seat (family size 2). Turns
// interleave seats, so seat 0's two workers are separated by seats 1-3. Seat
// 0 plays E166 at Lessons on its first turn and works Forest on its second;
// every other seat places two workers on distinct spaces so round 1 closes
// and round 2 opens with seat 0 active.
fn open_round_two_with_e166(game: &mut Game) {
    use crate::engine::{Action, Detail};
    use crate::model::Space;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E166".into(),
        },
    })
    .expect("seat 0 plays E166");
    for space in [Space::ClayPit, Space::GrainSeeds, Space::MeetingPlace] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|err| panic!("round 1 pass 1: {err}"));
    }
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 0 second worker");
    for space in [Space::ReedBank, Space::DayLaborer, Space::Farmland] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|err| panic!("round 1 pass 2: {err}"));
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
}

#[test]
fn e166_web_presents_roastmaster_offer_and_accept_applies_atomically() {
    use crate::engine::{Action, Detail};
    use crate::model::{Good, Space};

    let mut game = e166_web_game();
    open_round_two_with_e166(&mut game);
    game.public.accumulations.insert(Space::Fishing, 2);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({ "space": Space::Fishing, "detail": "None" }))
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
    let id = decision["decision_id"].as_u64().unwrap();

    let food_at_pause = session.game.public.players[0].supply.food;

    // Rejected answers leave the offer and the board untouched.
    let before = session.export_save().unwrap();
    assert!(session
        .resolve_decision(&json!({ "decision_id": id + 1, "confirmed": true }))
        .is_err());
    assert!(session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": "yes" }))
        .is_err());
    assert_eq!(session.export_save().unwrap(), before);

    // Accept: keep N-1 food, move 1 food to Traveling Players, gain 1 cattle.
    session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .expect("accept must succeed");
    let owner = &session.game.public.players[0];
    assert_eq!(
        owner.supply.get(Good::Food),
        food_at_pause - 1,
        "collected 2, paid 1, keeps N-1"
    );
    assert_eq!(
        session.game.public.accumulations.get(&Space::TravelingPlayers).copied(),
        Some(1),
        "1 food moved to the paired space"
    );
    assert_eq!(
        owner.animal_count(crate::model::Animal::Cattle),
        1,
        "1 cattle gained"
    );
    assert!(!session.game.has_pending());
    assert_session_replay(&mut session);
}

#[test]
fn e166_web_decline_changes_nothing() {
    use crate::model::Space;

    let mut game = e166_web_game();
    open_round_two_with_e166(&mut game);
    game.public.accumulations.insert(Space::Fishing, 2);
    let food_before = game.public.players[0].supply.food;

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({ "space": Space::Fishing, "detail": "None" }))
        .expect("using Fishing must succeed");
    assert_eq!(session.view()["decision"]["type"], "e166_roastmaster");
    let id = session.view()["decision"]["decision_id"].as_u64().unwrap();

    session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": false }))
        .expect("decline must succeed");
    assert_eq!(
        session.game.public.players[0].supply.food,
        food_before + 2,
        "a decline keeps the collected food"
    );
    assert_eq!(
        session.game.public.accumulations.get(&Space::TravelingPlayers).copied().unwrap_or(0),
        0,
        "a decline moves nothing"
    );
    assert_eq!(
        session.game.public.players[0].animal_count(crate::model::Animal::Cattle),
        0,
        "a decline grants no cattle"
    );
    assert!(!session.game.has_pending());
}

#[test]
fn e166_web_empty_space_offers_no_choice() {
    use crate::model::Space;

    let mut game = e166_web_game();
    open_round_two_with_e166(&mut game);
    game.public.accumulations.insert(Space::Fishing, 0);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({ "space": Space::Fishing, "detail": "None" }))
        .expect("using empty Fishing must succeed");
    assert!(
        session.game.pending().is_none(),
        "empty Fishing must not offer the E166 choice"
    );
}

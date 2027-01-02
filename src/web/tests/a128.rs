//! A128 岸辺の建築士 (Riparian Builder) canonical Web verification on a
//! controlled 4-player supplemental test deal. The normal implemented pool
//! still excludes A128 (`has_unwired_gameplay_effect` hold is untouched);
//! these tests add exactly the registered A128 definition to the test CardSet
//! and deal it legally through
//! `Game::with_cards_and_hands_with_start_player`, gather the wood-room price
//! through ordinary logged placements, then drive the real Web `Session`
//! view/answer/resume/replay paths: a CPU seat uses Reed Bank, the human
//! owner is offered the discounted room cells (or declines), and the saved
//! game replays identically.

use super::replay::assert_session_replay;
use super::*;
use crate::cards::{card_definition, card_set_for_game, CardKind};

fn a128_web_game() -> Game {
    let mut set = card_set_for_game(4, true);
    // The pool hold remains in force; only this test deal adds A128.
    assert!(
        set.definition("A128").is_none(),
        "A128 stays out of the normal 4-player deal pool"
    );
    set.definitions.push(card_definition("A128").unwrap());

    let mut hands = vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    hands[0].push("A128".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A128");
        for hand in hands.iter_mut() {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|def| def.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 128,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

/// Filler placements must never take Reed Bank (that would fire the A128
/// trigger early or drain the pile saved for the acting seat) nor the
/// card-play spaces that need a choice.
const FILLER_AVOID: &[Space] = &[
    Space::ReedBank,
    Space::Lessons,
    Space::ExtraLessons,
    Space::MeetingPlace,
];

/// Plays one filler placement for the active seat: the first legal space
/// that is not in `avoid` and that the engine accepts with `Detail::None`.
fn fill_one(game: &mut Game, avoid: &[Space]) {
    for space in game.legal_spaces() {
        if avoid.contains(&space) {
            continue;
        }
        let mut trial = game.clone();
        if trial
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .is_ok()
        {
            *game = trial;
            return;
        }
    }
    panic!("no filler placement for seat {}", game.public.active_player);
}

/// Drive filler turns until `seat` is active, then stop.
fn until_active(game: &mut Game, seat: usize) {
    for _ in 0..400 {
        if game.public.active_player == seat {
            return;
        }
        fill_one(game, FILLER_AVOID);
    }
    panic!("seat {seat} never became active");
}

/// Seat 0 takes `space` as soon as it is their turn.
fn owner_take(game: &mut Game, space: Space, detail: Detail) {
    for _ in 0..400 {
        if game.public.active_player == 0 && game.legal_spaces().contains(&space) {
            break;
        }
        fill_one(game, FILLER_AVOID);
    }
    assert_eq!(game.public.active_player, 0);
    assert!(
        game.legal_spaces().contains(&space),
        "{space:?} must be legal for seat 0"
    );
    game.apply(Action { space, detail }).unwrap();
}

/// Owner seat 0 plays A128 and gathers the wood-room price (5 wood + 2 reed)
/// through ordinary logged takes; the drive ends with seat 1 to act.
fn a128_ready(game: &mut Game) {
    owner_take(
        game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A128".into(),
        },
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A128"));
    while game.public.players[0].supply.get(Good::Wood) < 5 {
        owner_take(game, Space::Forest, Detail::None);
    }
    while game.public.players[0].supply.get(Good::Reed) < 2 {
        owner_take(game, Space::ReedBank, Detail::None);
    }
    let owner = &game.public.players[0];
    assert_eq!(owner.house, crate::model::House::Wood);
    assert_eq!(owner.rooms(), 2);
    until_active(game, 1);
    assert_eq!(game.public.active_player, 1, "seat 1 acts next");
}

#[test]
fn a128_web_four_player_owner_cell_choice_decline_rejections_and_replay() {
    let mut game = a128_web_game();
    a128_ready(&mut game);
    // The owner's own Reed Bank takes may have just emptied the pile; drive
    // fillers (never Reed Bank) until seat 1 acts with a reed waiting.
    for _ in 0..400 {
        let pile_now = game
            .public
            .accumulations
            .get(&Space::ReedBank)
            .copied()
            .unwrap_or(0);
        if game.public.active_player == 1 && pile_now >= 1 {
            break;
        }
        fill_one(&mut game, FILLER_AVOID);
    }
    let owner_before = game.public.players[0].supply.clone();
    let rooms_before = game.public.players[0].rooms();
    let actor_reed_before = game.public.players[1].supply.get(Good::Reed);
    let pile = game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .copied()
        .unwrap_or(0);
    assert!(pile >= 1, "the Reed Bank pile waits for the acting seat");

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ReedBank,
        detail: Detail::None,
    }));
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a128_riparian_builder");
    assert_eq!(decision["source_card"], "A128");
    assert_eq!(decision["player"], 0);
    assert_eq!(decision["actor"], 1);
    assert_eq!(decision["space"], json!(Space::ReedBank));
    assert_eq!(
        decision["cost"],
        json!([["wood", 5], ["reed", 2]]),
        "a wood room keeps the full printed price"
    );
    let valid_cells: Vec<u64> = decision["valid_cells"]
        .as_array()
        .expect("the offer advertises the legal cells")
        .iter()
        .map(|cell| cell.as_u64().unwrap())
        .collect();
    assert!(
        valid_cells.len() >= 2,
        "the owner must have a real choice: {valid_cells:?}"
    );
    let id = decision["decision_id"].as_u64().unwrap();
    assert_eq!(session.game.pending().unwrap().player, 0);
    assert_eq!(
        session.game.public.players[1].supply.get(Good::Reed),
        actor_reed_before + pile,
        "the acting seat collects the Reed Bank pile before the offer"
    );

    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], decision);

    // Wrong decision id, extra field, non-numeric cell, unoffered cell and
    // cancel are rejected without touching the saved state.
    let unoffered = (0..15u64).find(|cell| !valid_cells.contains(cell)).unwrap();
    for bad in [
        json!({"decision_id": id + 1, "cell": valid_cells[0]}),
        json!({"decision_id": id, "cell": valid_cells[0], "actor": 2}),
        json!({"decision_id": id, "cell": "1"}),
        json!({"decision_id": id, "cell": unoffered}),
        json!({"decision_id": id, "cancel": true}),
    ] {
        assert!(restored.resolve_decision(&bad).is_err(), "reject {bad}");
        assert_eq!(restored.export_save().unwrap(), saved);
    }

    // Decline branch: nothing is built or paid, the actor keeps the reed.
    let mut declined = restored.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "cell": null}))
        .unwrap();
    assert_eq!(declined.game.public.players[0].rooms(), rooms_before);
    // The decline's contract is on the build: no room and no building
    // resources paid. (Resuming and the CPU advance may legitimately close
    // the round, where food/crops can move at the boundary.)
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            declined.game.public.players[0].supply.get(good),
            owner_before.get(good),
            "a decline pays no {good:?}"
        );
    }
    assert_eq!(
        declined.game.public.players[1].supply.get(Good::Reed),
        actor_reed_before + pile
    );
    assert_session_replay(&mut declined);

    // Accept branch: the owner-chosen last cell takes the room at full price.
    let chosen = *valid_cells.last().unwrap();
    let mut accepted = restored;
    accepted
        .resolve_decision(&json!({"decision_id": id, "cell": chosen}))
        .unwrap();
    let players = &accepted.game.public.players;
    assert_eq!(players[0].rooms(), rooms_before + 1);
    assert!(matches!(
        players[0].farm[chosen as usize].tile,
        crate::model::Tile::Room
    ));
    assert_eq!(
        players[0].supply.get(Good::Wood),
        owner_before.get(Good::Wood) - 5
    );
    assert_eq!(
        players[0].supply.get(Good::Reed),
        owner_before.get(Good::Reed) - 2
    );
    assert_eq!(
        players[1].supply.get(Good::Reed),
        actor_reed_before + pile,
        "accepting does not divert the acting seat's reed"
    );
    assert_session_replay(&mut accepted);
}

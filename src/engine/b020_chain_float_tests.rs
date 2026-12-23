//! B020 鎖状農具 (Chain Float) round-start plow choice (Issue #2610).
//!
//! The card reserves one field tile on each of the rounds +7/+8/+9. At the
//! start of each of those rounds the owner may plow it for free onto a legal
//! farm cell, or decline; that round's reservation is consumed exactly once
//! either way and the other rounds keep theirs. These tests pin the accepted,
//! declined and outside-the-marked-rounds cases, plus the headless, save/load
//! and Web paths of the same choice. Before #2610 the tiles were action-less
//! and plowed automatically, without an owner choice.

use super::*;
use crate::cards::CardKind;
use crate::model::Config;
use crate::pending::{PendingKind, PendingResolution};
use crate::web::Session;
use serde_json::json;

const FILLERS: [Space; 9] = [
    Space::DayLaborer,
    Space::Fishing,
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::GrainSeeds,
    Space::Copse,
    Space::Grove,
    Space::TravelingPlayers,
];

/// A two-player game in which `owner` starts and holds `cards` next to filler
/// cards that are never played.
fn game_with(owner: usize, seed: u64, cards: &[&str]) -> Game {
    let set = crate::cards::card_set_for_game(2, true);
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut fillers: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !cards.contains(&card.id.as_str()))
            .map(|card| card.id.clone())
            .collect();
        fillers.sort();
        let mut fillers = fillers.into_iter();
        for (seat, hand) in hands.iter_mut().enumerate() {
            let mut dealt: Vec<String> = cards
                .iter()
                .filter(|id| {
                    seat == owner && set.definition(id).expect("card is implemented").kind == kind
                })
                .map(|id| (*id).to_owned())
                .collect();
            let missing = 7 - dealt.len();
            dealt.extend(fillers.by_ref().take(missing));
            hand.append(&mut dealt);
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            ..Config::default()
        },
        set,
        hands,
        owner,
    )
    .unwrap()
}

fn filler_action(game: &Game) -> Action {
    let legal = game.legal_spaces();
    Action {
        space: FILLERS
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("filler space"),
        detail: Detail::None,
    }
}

/// Fill neutrally until `owner` is to move, then apply `action`.
fn play(game: &mut Game, owner: usize, space: Space, detail: Detail) {
    while game.public.active_player != owner {
        let action = filler_action(game);
        game.apply(action).expect("filler placement is legal");
    }
    game.apply(Action { space, detail })
        .unwrap_or_else(|err| panic!("{space:?}: {err}"));
}

fn play_minor(game: &mut Game, owner: usize, card_id: &str) {
    let detail = Detail::PlayMinor {
        card_id: card_id.into(),
    };
    play(game, owner, Space::MeetingPlace, detail);
}

/// Fill neutrally up to the start of round `target`. With `interactive`, the
/// move that closes the previous round uses `apply_with_decisions`, so the
/// round boundary pauses instead of draining through the headless defaults.
fn advance(game: &mut Game, target: u8, interactive: bool) {
    let mut moves = 0;
    while game.public.round < target {
        moves += 1;
        assert!(moves < 240, "filler loop did not converge");
        let quota: u8 = game.public.work_quota.iter().sum();
        let last_move = game.public.round + 1 == target
            && game.public.workers_placed.iter().sum::<u8>() + 1 == quota;
        let action = filler_action(game);
        if interactive && last_move {
            game.apply_with_decisions(action)
                .expect("closing placement is legal");
        } else {
            game.apply(action).expect("filler placement is legal");
        }
    }
    assert_eq!(game.public.round, target);
}

/// B020 played in round 1 with the Forest's 3 wood: rounds 8, 9 and 10.
fn game_with_reservations(owner: usize, seed: u64) -> Game {
    let mut game = game_with(owner, seed, &["B020"]);
    play(&mut game, owner, Space::Forest, Detail::None);
    play_minor(&mut game, owner, "B020");
    assert_eq!(game.public.round, 1);
    assert_eq!(reserved_rounds(&game, owner), [8, 9, 10]);
    game
}

fn reserved_rounds(game: &Game, owner: usize) -> Vec<u8> {
    game.public.players[owner]
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == "B020"))
        .map(|(round, _)| *round)
        .collect()
}

fn legal_plow_cells(game: &Game, owner: usize) -> Vec<usize> {
    let player = &game.public.players[owner];
    (0..FARM_CELLS)
        .filter(|&cell| plow_at(&mut player.clone(), cell, true).is_ok())
        .collect()
}

fn auto_cell(game: &Game, owner: usize) -> usize {
    place_auto_fields(&mut game.public.players[owner].clone(), 1, true)
        .expect("auto planning never errors")
        .remove(0)
}

/// The cards offered by the current round-space decision, in entry order.
fn offered_cards(game: &Game, owner: usize) -> Vec<String> {
    let pending = game.pending().expect("the marked round pauses");
    assert_eq!(pending.player, owner);
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        panic!("expected a round-space reservation choice");
    };
    assert_eq!(*round, game.public.round);
    entries.iter().map(|entry| entry.card_id.clone()).collect()
}

fn resolve(game: &mut Game, entry: usize, cell: Option<usize>) {
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry,
        detail: cell.map(|cell| Detail::Plow { cell }),
    })
    .expect("the reservation choice resolves");
}

fn is_field(game: &Game, owner: usize, cell: usize) -> bool {
    matches!(
        game.public.players[owner].farm[cell].tile,
        Tile::Field { .. }
    )
}

#[test]
fn b020_reserves_a_free_plow_choice_on_each_marked_round() {
    let game = game_with_reservations(0, 41);
    for round in [8, 9, 10] {
        let entries = &game.public.players[0].round_space_deliveries[&round];
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].payload, RoundSpacePayload::FieldTile);
        assert_eq!(
            entries[0].action,
            Some(RoundSpaceAction::Plow { food_cost: 0 })
        );
    }
}

/// Accepting: the owner picks the cell in every marked round, including cells
/// the deterministic auto-placement would not have chosen.
#[test]
fn b020_owner_plows_a_chosen_cell_in_each_marked_round() {
    let mut game = game_with_reservations(0, 43);
    let marked_rounds = [(8_u8, vec![9_u8, 10]), (9, vec![10]), (10, vec![])];
    for (index, (round, left)) in marked_rounds.into_iter().enumerate() {
        advance(&mut game, round, true);
        assert_eq!(offered_cards(&game, 0), ["B020"]);
        assert_eq!(
            game.public.players[0].fields(),
            index,
            "nothing is plowed before the owner answers"
        );
        let auto = auto_cell(&game, 0);
        let cell = legal_plow_cells(&game, 0)
            .into_iter()
            .find(|&cell| cell != auto)
            .expect("at least one non-auto legal cell");
        let food = game.public.players[0].supply.food;
        resolve(&mut game, 0, Some(cell));
        assert!(!game.has_pending(), "one answer settles round {round}");
        assert!(is_field(&game, 0, cell));
        assert_eq!(game.public.players[0].fields(), index + 1);
        assert_eq!(game.public.players[0].supply.food, food, "free plow");
        assert_eq!(
            reserved_rounds(&game, 0),
            left,
            "only round {round} is consumed"
        );
    }

    advance(&mut game, 11, true);
    assert!(!game.has_pending(), "round +10 is not marked");
    assert_eq!(game.public.players[0].fields(), 3);
}

/// Declining places nothing, consumes only that round's tile and leaves the
/// later rounds' choices intact.
#[test]
fn b020_decline_consumes_only_that_round() {
    let mut game = game_with_reservations(0, 47);
    advance(&mut game, 8, true);
    assert_eq!(offered_cards(&game, 0), ["B020"]);
    resolve(&mut game, 0, None);
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].fields(), 0, "nothing is plowed");
    assert_eq!(reserved_rounds(&game, 0), [9, 10]);

    advance(&mut game, 9, true);
    assert_eq!(offered_cards(&game, 0), ["B020"], "the next round asks");
    let cell = legal_plow_cells(&game, 0)[0];
    resolve(&mut game, 0, Some(cell));
    assert_eq!(game.public.players[0].fields(), 1);
    assert_eq!(reserved_rounds(&game, 0), [10]);

    advance(&mut game, 10, true);
    assert_eq!(offered_cards(&game, 0), ["B020"]);
    resolve(&mut game, 0, None);
    assert_eq!(game.public.players[0].fields(), 1);
    assert!(reserved_rounds(&game, 0).is_empty());

    advance(&mut game, 11, true);
    assert!(!game.has_pending(), "a declined tile is not offered again");
    assert_eq!(game.public.players[0].fields(), 1);
}

/// Outside the marked rounds nothing is offered, plowed or consumed.
#[test]
fn b020_offers_nothing_outside_the_marked_rounds() {
    let mut game = game_with_reservations(0, 53);
    for round in 2..=7 {
        advance(&mut game, round, true);
        assert!(!game.has_pending(), "round {round} is not marked");
        assert_eq!(game.public.players[0].fields(), 0);
        assert_eq!(reserved_rounds(&game, 0), [8, 9, 10]);
    }
    advance(&mut game, 10, false);
    let fields = game.public.players[0].fields();
    assert!(reserved_rounds(&game, 0).is_empty());
    for round in 11..=12 {
        advance(&mut game, round, true);
        assert!(!game.has_pending(), "round {round} is not marked");
        assert_eq!(game.public.players[0].fields(), fields);
    }
}

/// An illegal cell is rejected without consuming the reservation.
#[test]
fn b020_rejects_an_illegal_cell_and_keeps_the_choice() {
    let mut game = game_with_reservations(0, 59);
    advance(&mut game, 8, true);
    let before = game.state_hash();
    // Cell 0 holds a room of the starting house.
    assert!(game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Plow { cell: 0 }),
        })
        .is_err());
    assert_eq!(game.state_hash(), before);
    assert_eq!(offered_cards(&game, 0), ["B020"]);
    assert_eq!(reserved_rounds(&game, 0), [8, 9, 10]);
}

/// Without a legal cell the reservation is still consumed once, interactively
/// by a decline and headlessly without an error.
#[test]
fn b020_without_legal_cells_consumes_the_reservations() {
    for interactive in [true, false] {
        let mut game = game_with_reservations(0, 61);
        // Test-only full farm: every cell except the two rooms is a field.
        for cell in 0..FARM_CELLS {
            if matches!(game.public.players[0].farm[cell].tile, Tile::Empty) {
                plow_at(&mut game.public.players[0], cell, false)
                    .unwrap_or_else(|err| panic!("cell {cell} plows: {err}"));
            }
        }
        let fields = game.public.players[0].fields();
        for round in [8, 9, 10] {
            advance(&mut game, round, interactive);
            if interactive {
                assert_eq!(offered_cards(&game, 0), ["B020"]);
                assert!(legal_plow_cells(&game, 0).is_empty());
                resolve(&mut game, 0, None);
            }
            assert!(!game.has_pending());
            assert_eq!(game.public.players[0].fields(), fields);
            assert!(!reserved_rounds(&game, 0).contains(&round));
        }
        assert!(reserved_rounds(&game, 0).is_empty());
    }
}

/// One-shot `apply` (AI and simulations) cannot pause: it keeps plowing the
/// first legal cell, the same cell the former automatic delivery used.
#[test]
fn b020_headless_apply_keeps_the_first_legal_cell() {
    let mut game = game_with_reservations(0, 67);
    for (index, round) in [8, 9, 10].into_iter().enumerate() {
        let expected = auto_cell(&game, 0);
        advance(&mut game, round, false);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].fields(), index + 1);
        assert!(is_field(&game, 0, expected), "round {round}: {expected}");
        assert!(!reserved_rounds(&game, 0).contains(&round));
    }
    let restored = Game::load_json(&game.save_json().unwrap()).expect("the log replays");
    assert_eq!(restored.state_hash(), game.state_hash());
}

/// A game saved while the choice is open restores it, and both answers stay
/// replayable afterwards.
#[test]
fn b020_choice_survives_save_restore() {
    let mut game = game_with_reservations(0, 71);
    advance(&mut game, 8, true);
    let saved = game.save_json().expect("save while paused");
    let cell = legal_plow_cells(&game, 0)[1];
    for choice in [Some(cell), None] {
        let mut restored = Game::load_json(&saved).expect("load while paused");
        assert_eq!(restored.pending(), game.pending());
        resolve(&mut restored, 0, choice);
        assert_eq!(
            restored.public.players[0].fields(),
            usize::from(choice.is_some())
        );
        assert_eq!(reserved_rounds(&restored, 0), [9, 10]);
        let replayed = Game::load_json(&restored.save_json().unwrap()).expect("the log replays");
        assert_eq!(replayed.state_hash(), restored.state_hash());
    }
}

/// A019 手押し鋤 due in the same round stays a separate choice: answering one
/// card never consumes the other card's tile.
#[test]
fn b020_and_a019_in_the_same_round_are_answered_separately() {
    let mut game = game_with(0, 73, &["B020", "A019"]);
    play(&mut game, 0, Space::Forest, Detail::None);
    play_minor(&mut game, 0, "B020");
    advance(&mut game, 2, false);
    play(&mut game, 0, Space::Forest, Detail::None);
    advance(&mut game, 3, false);
    play_minor(&mut game, 0, "A019");
    assert_eq!(game.public.round, 3);

    advance(&mut game, 8, true);
    assert_eq!(offered_cards(&game, 0), ["B020", "A019"]);
    let cell = legal_plow_cells(&game, 0)[0];
    resolve(&mut game, 1, Some(cell));
    assert_eq!(offered_cards(&game, 0), ["B020"], "A019 alone is consumed");
    resolve(&mut game, 0, None);
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].fields(), 1);
    assert_eq!(reserved_rounds(&game, 0), [9, 10]);
}

/// Load `game` into a Web session whose human is seat 0.
fn web_session(game: &Game) -> Session {
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    session
}

fn session_game(session: &Session) -> Game {
    let saved = session.export_save().unwrap();
    Game::load_json(&saved["game"].to_string()).unwrap()
}

#[test]
fn b020_web_owner_picks_a_cell_or_declines() {
    let mut game = game_with_reservations(0, 79);
    advance(&mut game, 8, true);
    let cells = legal_plow_cells(&game, 0);
    for choice in [Some(cells[1]), None] {
        let mut session = web_session(&game);
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "a019_plow");
        assert_eq!(offer["source_card"], "B020");
        assert_eq!(offer["card_name"], "鎖状農具");
        assert_eq!(offer["cells"], json!(cells));

        let before = session.export_save().unwrap();
        for bad in [
            json!({ "decision_id": offer["decision_id"], "a019_cell": 0 }),
            json!({ "decision_id": offer["decision_id"] }),
            json!({ "decision_id": null, "a019_cell": null }),
        ] {
            let error = session.resolve_decision(&bad).unwrap_err();
            assert!(error.contains("鎖状農具"), "{error}");
            assert_eq!(session.export_save().unwrap(), before);
        }

        session
            .resolve_decision(&json!({
                "decision_id": offer["decision_id"],
                "a019_cell": choice,
            }))
            .unwrap();
        let after = session_game(&session);
        assert_eq!(
            after.public.players[0].fields(),
            usize::from(choice.is_some())
        );
        if let Some(cell) = choice {
            assert!(is_field(&after, 0, cell));
        }
        assert_eq!(reserved_rounds(&after, 0), [9, 10]);
    }
}

/// How the CPU seat answered each reservation after the first `skip` events:
/// the card and whether its tile was plowed.
fn cpu_answers(game: &Game, skip: usize) -> Vec<(String, bool)> {
    game.log.events[skip..]
        .iter()
        .filter(|event| event.player == Some(1))
        .filter_map(|event| {
            let payload = &event.payload["PendingResolution"];
            let card = payload["round_space"]["delivery"]["card_id"].as_str()?;
            let answer: PendingResolution =
                serde_json::from_value(payload["resolution"].clone()).unwrap();
            let PendingResolution::RoundSpace { detail, .. } = answer else {
                panic!("a reservation has a round-space answer");
            };
            let plowed = matches!(detail, Some(Detail::Plow { .. }));
            Some((card.to_owned(), plowed))
        })
        .collect()
}

#[test]
fn b020_web_cpu_owner_takes_the_free_field() {
    let mut game = game_with_reservations(1, 83);
    advance(&mut game, 8, true);
    assert_eq!(offered_cards(&game, 1), ["B020"]);
    let expected = auto_cell(&game, 1);
    let mut session = web_session(&game);
    assert_ne!(
        session.view()["decision"]["type"],
        "a019_plow",
        "the human is not asked about a CPU reservation"
    );
    session.advance_cpu().unwrap();
    let after = session_game(&session);
    assert_eq!(
        cpu_answers(&after, game.log.events.len()),
        [("B020".to_owned(), true)]
    );
    assert!(is_field(&after, 1, expected));
    assert_eq!(reserved_rounds(&after, 1), [9, 10]);
}

/// D091 鋤手 queued ahead of B020 in the same round: the CPU's free cell goes
/// to B020's own reservation and the paid plow is still declined.
#[test]
fn b020_web_cpu_does_not_give_the_free_field_to_d091() {
    let mut game = game_with(1, 89, &["D091", "B020"]);
    let detail = Detail::PlayOccupation {
        card_id: "D091".into(),
    };
    play(&mut game, 1, Space::Lessons, detail);
    play(&mut game, 1, Space::Forest, Detail::None);
    advance(&mut game, 2, false);
    play_minor(&mut game, 1, "B020");
    assert_eq!(reserved_rounds(&game, 1), [9, 10, 11]);

    advance(&mut game, 11, true);
    assert_eq!(offered_cards(&game, 1), ["D091", "B020"]);
    let expected = auto_cell(&game, 1);
    let mut session = web_session(&game);
    session.advance_cpu().unwrap();
    let after = session_game(&session);
    assert_eq!(
        cpu_answers(&after, game.log.events.len()),
        [("B020".to_owned(), true), ("D091".to_owned(), false)]
    );
    assert!(is_field(&after, 1, expected));
    assert!(!after.public.players[1]
        .round_space_deliveries
        .contains_key(&11));
}

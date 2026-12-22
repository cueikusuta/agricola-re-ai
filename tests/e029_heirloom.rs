//! E029 Heirloom: the owner's person must still occupy Day Laborer when
//! playing; the printed points are its only benefit.
use agricola_re_ai::cards::{can_play, card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy};
use agricola_re_ai::score::score;

const HEIRLOOM: &str = "E029";

fn fixture(players: usize, owner: usize) -> Game {
    let cards = card_set_for_game(players, true);
    assert!(cards.definition(HEIRLOOM).is_some());
    (0..4096)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                cards.clone(),
            )
            .unwrap();
            (game.public.active_player == owner
                && game.cards.hands[owner].iter().any(|card| card == HEIRLOOM))
            .then_some(game)
        })
        .expect("real experimental deal with E029 in the starting player's hand")
}

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn heirloom() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: HEIRLOOM.to_owned(),
        },
    }
}

fn is_offered(game: &Game) -> bool {
    game.detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|id| id == HEIRLOOM)
}

fn assert_refused(game: &mut Game) {
    let save = game.save_json().unwrap();
    assert!(!is_offered(game));
    assert!(game.validate_action(&heirloom()).is_err());
    let err = game.apply(heirloom()).unwrap_err();
    assert!(err.contains("prerequisites are unmet"), "{err}");
    assert_eq!(game.save_json().unwrap(), save);
}

fn assert_replay(game: &Game) {
    game.validate().unwrap();
    let replay = Game::replay_with_cards(
        game.config.clone(),
        (*game.card_set).clone(),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.log.events, game.log.events);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save,);
}

#[test]
fn e029_own_person_enables_real_play_and_exactly_two_printed_points() {
    for players in 2..=4 {
        for owner in 0..players {
            let mut game = fixture(players, owner);
            assert_refused(&mut game);
            game.apply(plain(Space::DayLaborer)).unwrap();
            for space in [Space::Forest, Space::ClayPit, Space::ReedBank]
                .into_iter()
                .take(players - 1)
            {
                game.apply(plain(space)).unwrap();
            }
            assert_eq!(game.public.active_player, owner);
            assert!(game.public.used_by_player[owner].contains(&Space::DayLaborer));
            assert!(is_offered(&game));
            assert!(game.validate_action(&heirloom()).is_ok());

            // Isolate the candidate in the policy's own-hand input so higher
            // valued cards elsewhere in the real deal cannot mask the result.
            let mut obs = game.observation(owner).unwrap();
            obs.hand.retain(|id| id == HEIRLOOM);
            assert_eq!(
                CardChoiceDetails.produce(&obs, Space::MeetingPlace),
                Some(heirloom())
            );

            let mut without_card = game.clone();
            without_card.apply(plain(Space::MeetingPlace)).unwrap();
            game.apply(heirloom()).unwrap();
            assert_eq!(game.public.players[owner].card_points, 2);
            assert_eq!(
                score(&game.public.players[owner]).total
                    - score(&without_card.public.players[owner]).total,
                2
            );
            // The board is otherwise exactly the same as ordinary Meeting
            // Place (including its food and start-player change).
            without_card.public.players[owner].card_points = 2;
            without_card.public.players[owner]
                .played_cards
                .push(HEIRLOOM.into());
            without_card.public.players[owner]
                .card_play_rounds
                .insert(HEIRLOOM.into(), game.public.round);
            without_card.cards.hands[owner].retain(|id| id != HEIRLOOM);
            assert_eq!(without_card.cards.hands[owner].len(), 13);
            without_card.public.players[owner].hand_size = 13;
            without_card
                .public
                .card_uses
                .insert("E029:CardPlayed".into(), 1);
            assert_eq!(game.public, without_card.public);
            assert_eq!(game.cards.hands, without_card.cards.hands);
            assert_replay(&game);
        }
    }
}

#[test]
fn e029_opponents_person_does_not_satisfy_owners_prerequisite() {
    for owner in 0..2 {
        let mut game = fixture(2, owner);
        game.apply(plain(Space::Forest)).unwrap();
        game.apply(plain(Space::DayLaborer)).unwrap();
        assert_eq!(game.public.active_player, owner);
        assert!(game.public.used_by_player[1 - owner].contains(&Space::DayLaborer));
        assert!(!game.public.used_by_player[owner].contains(&Space::DayLaborer));

        let mut obs = game.observation(owner).unwrap();
        obs.hand.retain(|id| id == HEIRLOOM);
        assert_ne!(
            CardChoiceDetails.produce(&obs, Space::MeetingPlace),
            Some(heirloom())
        );
        assert_refused(&mut game);
        assert_replay(&game);
    }
}

#[test]
fn e029_past_visit_expires_and_replayed_round_retains_the_restriction() {
    let mut game = fixture(2, 0);
    for space in [
        Space::DayLaborer,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ] {
        game.apply(plain(space)).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    assert!(!game.public.used.contains(&Space::DayLaborer));
    assert_refused(&mut game);
    assert_replay(&game);

    let mut restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_refused(&mut restored);
    restored.apply(plain(Space::DayLaborer)).unwrap();
    restored.apply(plain(Space::Forest)).unwrap();
    restored.apply(heirloom()).unwrap();
    assert_replay(&restored);
}

#[test]
fn e029_restore_checks_worker_positions_and_history_against_replay() {
    let mut game = fixture(2, 0);
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::Forest)).unwrap();

    let saved = game.save_json().unwrap();
    let mut restored = Game::load_json(&saved).unwrap();
    assert!(is_offered(&restored));
    restored.apply(heirloom()).unwrap();
    game.apply(heirloom()).unwrap();
    assert_eq!(restored.save_json().unwrap(), game.save_json().unwrap());

    // A partial snapshot cannot omit an already logged worker position or
    // its placement record. Exercise the loader with synthetic fixture data.
    let fixture = serde_json::from_str::<serde_json::Value>(&saved).unwrap();
    for field in ["used_by_player", "round_placement_history"] {
        let mut incomplete = fixture.clone();
        incomplete["public"].as_object_mut().unwrap().remove(field);
        let error = match Game::load_json(&incomplete.to_string()) {
            Ok(_) => panic!("incomplete worker snapshot accepted: {field}"),
            Err(error) => error,
        };
        assert_eq!(
            error,
            "saved worker placements differ from logged action replay"
        );
    }
}

#[test]
fn e029_remains_out_of_the_shipped_two_player_pool_and_boardless_validation() {
    let standard = verified_basic_card_set(2).unwrap();
    assert_eq!(standard.definitions.len(), 58);
    assert!(standard.definition(HEIRLOOM).is_none());
    assert!(card_set_for_game(2, false).definition(HEIRLOOM).is_none());

    let game = fixture(2, 0);
    let card = game.card_set.definition(HEIRLOOM).unwrap();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 2);
    assert!(!can_play(
        &game.card_set,
        card,
        &game.public.players[0],
        1,
        0
    ));
}

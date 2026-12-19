use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::farm_geometry::field_components;
use agricola_re_ai::model::{validate_player_state, Config, Game, Space, Tile};
use agricola_re_ai::rule_invariants::check_state_invariants;

fn play(game: &mut Game, space: Space, detail: Detail) {
    let round = game.public.round;
    let player = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|err| panic!("R{round}, seat {player}, {space:?}: {err}"));
}

#[test]
fn c017_detached_field_is_valid_in_a_real_game_and_replays() {
    let set = card_set_for_game(2, true);
    let mut game = (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    seed,
                    ..Config::default()
                },
                set.clone(),
            )
            .unwrap();
            game.cards.hands[game.public.active_player]
                .iter()
                .any(|id| id == "C017")
                .then_some(game)
        })
        .expect("a regular deal where the starting player holds C017");
    let owner = game.public.active_player;
    for (round, cell) in [(1, 14), (2, 13), (3, 12)] {
        assert_eq!(
            (game.public.round, game.public.active_player),
            (round, owner)
        );
        play(&mut game, Space::MeetingPlace, Detail::None);
        while game.public.round == round {
            if game.public.active_player == owner {
                play(&mut game, Space::Farmland, Detail::Plow { cell });
            } else {
                let legal = game.legal_spaces();
                let filler = [Space::DayLaborer, Space::Fishing, Space::Forest]
                    .into_iter()
                    .find(|space| legal.contains(space))
                    .unwrap();
                play(&mut game, filler, Detail::None);
            }
        }
    }
    assert_eq!(
        field_components(&game.public.players[owner]),
        vec![vec![12, 13, 14]]
    );
    play(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C017".into(),
        },
    );
    let player = &game.public.players[owner];
    assert_eq!(player.farm_fields(), 4);
    assert_eq!(field_components(player).len(), 2);
    assert!(check_state_invariants(&game).is_empty());

    let saved = game.save_json().unwrap();
    let loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);

    // The card is now played, but ordinary plowing must still touch an
    // existing field; it cannot use C017's one-time placement exception.
    let legal = game.legal_spaces();
    let filler = [Space::DayLaborer, Space::Fishing, Space::Forest]
        .into_iter()
        .find(|space| legal.contains(space))
        .unwrap();
    play(&mut game, filler, Detail::None);
    let plow_cell = (0..game.public.players[owner].farm.len())
        .find(|&i| {
            let mut experimental = game.public.players[owner].clone();
            if experimental.farm[i].tile != Tile::Empty || experimental.farm[i].stable {
                return false;
            }
            experimental.farm[i].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            field_components(&experimental).len() == 3
        })
        .expect("board has a site for an invalid third region");
    let before = game.save_json().unwrap();
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: plow_cell },
        })
        .is_err());
    assert_eq!(game.save_json().unwrap(), before);

    let verify = |game: &Game| {
        validate_player_state(
            &game.public.work_quota,
            &game.public.workers_placed,
            owner,
            &game.public.players[owner],
        )
        .is_err()
            && check_state_invariants(game)
                .iter()
                .any(|violation| violation.code == "FIELDS_DISCONNECTED")
    };
    let mut unplayed = game.clone();
    unplayed.public.players[owner]
        .played_cards
        .retain(|id| id != "C017");
    assert!(verify(&unplayed), "two regions without a played C017");
    game.public.players[owner].farm[plow_cell].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(verify(&game), "three regions still fail with C017");
}

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn d098_transactor_leaves_fishing_food_in_a_finished_game() {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["D098".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.id != "D098" && c.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(if seat == 0 && kind == CardKind::Occupation {
                        6
                    } else {
                        7
                    })
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 98,
            players: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D098".into(),
        },
    })
    .unwrap();
    for space in [Space::DayLaborer, Space::GrainSeeds, Space::ReedBank] {
        game.apply(plain(space)).unwrap();
    }
    let turn = [
        Space::MeetingPlace,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::ReedBank,
    ];
    while game.public.round < 14 {
        for space in turn {
            game.apply(plain(space)).unwrap();
        }
    }
    let forest = game.public.accumulations[&Space::Forest];
    let fishing = game.public.accumulations[&Space::Fishing];
    assert!(forest > 0 && fishing > 0);
    let wood_before = game.public.players[0].supply.wood;
    let opponent_wood = game.public.players[1].supply.wood;
    for space in turn {
        game.apply(plain(space)).unwrap();
    }
    assert!(game.public.finished);
    assert_eq!(game.public.players[0].supply.wood, wood_before + forest);
    assert_eq!(game.public.players[1].supply.wood, opponent_wood);
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing),
        Some(&fishing)
    );
    assert_eq!(game.public.accumulations.get(&Space::Forest), None);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

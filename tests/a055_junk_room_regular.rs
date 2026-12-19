use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, Space};

fn play(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| {
            panic!(
                "r{} p{} {space:?}: {error}",
                game.public.round, game.public.active_player
            )
        });
}

fn filler(game: &mut Game) {
    let legal = game.legal_spaces();
    let space = [
        Space::Fishing,
        Space::DayLaborer,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Grove,
        Space::Copse,
        Space::Hollow,
        Space::TravelingPlayers,
        Space::Farmland,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .unwrap();
    let detail = if space == Space::Farmland {
        Detail::Plow { cell: 2 }
    } else {
        Detail::None
    };
    play(game, space, detail);
}

fn fixture(players: usize) -> Game {
    let deck = card_set_for_game(players, true);
    assert!(
        deck.definition("A055").is_some(),
        "A055 absent from normal {players}p deck"
    );
    assert!(deck.definition("A016").is_some());
    let mut hands = vec![vec![]; players];
    hands[0] = vec!["A055".into(), "A016".into()];
    hands[1] = vec!["E082".into()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = deck.definitions.iter().filter(|card| {
            card.kind == kind && !["A055", "A016", "E082"].contains(&card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(
                        7 - if kind == CardKind::MinorImprovement {
                            if seat == 0 {
                                2
                            } else {
                                usize::from(seat == 1)
                            }
                        } else {
                            0
                        },
                    )
                    .map(|card| card.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 7,
            ..Config::default()
        },
        deck,
        hands,
        0,
    )
    .unwrap()
}

fn minor(card: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card.into(),
    }
}

#[test]
fn ordinary_a055_requires_both_resources_and_pays_once_for_each_own_improvement() {
    for players in 2..=4 {
        let mut g = fixture(players);
        assert!(g
            .apply(Action {
                space: Space::MeetingPlace,
                detail: minor("A055")
            })
            .is_err());
        let mut clay_only = g.clone();
        play(&mut clay_only, Space::ClayPit, Detail::None);
        while clay_only.public.active_player != 0 {
            filler(&mut clay_only);
        }
        let before = clay_only.save_json().unwrap();
        assert_eq!(clay_only.public.players[0].supply.wood, 0);
        assert!(clay_only.public.players[0].supply.clay > 0);
        assert!(clay_only
            .apply(Action {
                space: Space::MeetingPlace,
                detail: minor("A055")
            })
            .is_err());
        assert_eq!(clay_only.save_json().unwrap(), before);
        play(&mut g, Space::Forest, Detail::None);
        while g.public.active_player != 0 {
            filler(&mut g);
        }
        let before = g.save_json().unwrap();
        assert!(g.public.players[0].supply.wood > 0);
        assert_eq!(g.public.players[0].supply.clay, 0);
        assert!(g
            .apply(Action {
                space: Space::MeetingPlace,
                detail: minor("A055")
            })
            .is_err());
        assert_eq!(g.save_json().unwrap(), before);
        play(&mut g, Space::ClayPit, Detail::None);
        while g.public.active_player != 0 {
            filler(&mut g);
        }
        assert_eq!(g.public.round, 2);
        let owner = g.public.players[0].supply.clone();
        play(&mut g, Space::MeetingPlace, minor("A055"));
        assert_eq!(g.public.players[0].supply.wood, owner.wood - 1);
        assert_eq!(g.public.players[0].supply.clay, owner.clay - 1);
        assert_eq!(g.public.players[0].supply.food, owner.food + 1);
        while g.public.active_player != 0 {
            filler(&mut g);
        }
        play(&mut g, Space::ClayPit, Detail::None);
        while g.public.active_player != 0 {
            filler(&mut g);
        }
        assert_eq!(g.public.round, 3);
        let mut opponent = g.clone();
        play(&mut opponent, Space::Forest, Detail::None);
        assert_eq!(opponent.public.active_player, 1);
        let owner_food = opponent.public.players[0].supply.food;
        let other_food = opponent.public.players[1].supply.food;
        play(&mut opponent, Space::MeetingPlace, minor("E082"));
        assert_eq!(opponent.public.players[0].supply.food, owner_food);
        assert_eq!(opponent.public.players[1].supply.food, other_food + 1);
        let negative = opponent.save_json().unwrap();
        assert_eq!(
            Game::load_json(&negative).unwrap().save_json().unwrap(),
            negative
        );

        play(&mut g, Space::ClayPit, Detail::None);
        while g.public.active_player != 0 {
            filler(&mut g);
        }
        while !g.legal_spaces().contains(&Space::MajorImprovement) {
            assert!(g.public.round <= 4);
            filler(&mut g);
            while g.public.active_player != 0 {
                filler(&mut g);
            }
        }
        let food = g.public.players[0].supply.food;
        play(
            &mut g,
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        );
        assert_eq!(g.public.players[0].supply.food, food + 1);
        while g.public.active_player != 0 {
            filler(&mut g);
        }
        play(&mut g, Space::MeetingPlace, minor("A016"));
        assert_eq!(g.public.players[0].supply.food, food + 2);
        let bytes = g.save_json().unwrap();
        assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
    }
}

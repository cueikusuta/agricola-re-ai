use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};

fn place(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn setup(grain_most_recent: bool, play_card: bool) -> (Game, usize) {
    let seed = (0..128)
        .find(|&seed| {
            let game = Game::new(Config {
                players: 4,
                seed,
                ..Config::default()
            });
            let first = game.public.revealed[0];
            let second = game.hidden_round_deck.last().copied().unwrap();
            if grain_most_recent {
                second == RoundCard::GrainUtilization
            } else {
                first == RoundCard::GrainUtilization
            }
        })
        .expect("stage one contains Grain Utilization");
    let cards = card_set_for_game(4, true);
    let mut hands = vec![vec!["C160".into()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C160");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let cap = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(cap).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            ..Config::default()
        },
        cards,
        hands,
        0,
    )
    .unwrap();
    let opening = if play_card {
        place(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C160".into(),
            },
        )
    } else {
        place(Space::DayLaborer, Detail::None)
    };
    game.apply(opening).unwrap();
    for space in [Space::GrainSeeds, Space::ClayPit, Space::ReedBank] {
        game.apply(place(space, Detail::None)).unwrap();
    }
    let cell = game.detail_hints(Space::Farmland).plow_cells[0];
    game.apply(place(Space::Farmland, Detail::Plow { cell }))
        .unwrap();
    for space in [Space::Fishing, Space::Copse, Space::Grove] {
        game.apply(place(space, Detail::None)).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (2, 0));
    assert_eq!(game.public.players[0].supply.grain, 0);
    (game, cell)
}

fn sow(cell: usize) -> Action {
    place(
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    )
}

#[test]
fn c160_grain_from_the_latest_space_can_be_sown_immediately_and_replayed() {
    for with_card in [true, false] {
        let (mut game, cell) = setup(true, with_card);
        let space = Space::GrainUtilization;
        assert_eq!(game.legal_spaces().contains(&space), with_card);
        let chosen = SimpleDetails.produce(&game.observation(0).unwrap(), space);
        assert_eq!(chosen.is_some(), with_card);
        let unchanged = game.save_json().unwrap();
        let applied = game.apply(chosen.unwrap_or_else(|| sow(cell)));
        assert_eq!(applied.is_ok(), with_card);
        if with_card {
            assert!(matches!(
                game.public.players[0].farm[cell].tile,
                Tile::Field { crop: Some(_), .. }
            ));
            assert_eq!(game.public.players[0].supply.grain, 0);
            let saved = game.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
        } else {
            assert_eq!(game.save_json().unwrap(), unchanged);
        }
    }
}

#[test]
fn c160_never_pays_for_an_older_space_or_another_players_use() {
    let (mut old, cell) = setup(false, true);
    let unchanged = old.save_json().unwrap();
    assert!(old.apply(sow(cell)).is_err());
    assert_eq!(old.save_json().unwrap(), unchanged);

    let (mut game, _) = setup(true, true);
    game.apply(place(Space::Fishing, Detail::None)).unwrap();
    let cell = game.detail_hints(Space::Farmland).plow_cells[0];
    game.apply(place(Space::Farmland, Detail::Plow { cell }))
        .unwrap();
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        game.apply(place(space, Detail::None)).unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 1);
    game.apply(sow(cell)).unwrap();
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 0);
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
}

#[test]
fn c160_only_enters_the_four_player_pool() {
    for seats in 2..=4 {
        assert_eq!(
            card_set_for_game(seats, true).definition("C160").is_some(),
            seats == 4
        );
        assert!(card_set_for_game(seats, false).definition("C160").is_none());
    }
}

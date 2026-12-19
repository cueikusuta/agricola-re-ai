use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, RoundCard, Space};

fn deal(players: usize) -> Game {
    let deck = card_set_for_game(players, true);
    (1..=1024)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                deck.clone(),
            )
            .unwrap();
            let owner = game.public.active_player;
            (game.cards.hands[owner].iter().any(|c| c == "D079")
                && game.hidden_round_deck.iter().rev().nth(6) == Some(&RoundCard::VegetableSeeds))
            .then_some(game)
        })
        .expect("a standard deal with D079 and vegetables revealed on R8")
}

fn take(game: &mut Game, space: Space, detail: Detail) {
    let round = game.public.round;
    let seat = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|why| panic!("R{round} seat {seat} {space:?}: {why}"));
}

fn play_d079() -> Detail {
    Detail::PlayMinor {
        card_id: "D079".into(),
    }
}

fn filler(game: &Game) -> Space {
    let legal = game.legal_spaces();
    [
        Space::DayLaborer,
        Space::Fishing,
        Space::GrainSeeds,
        Space::ReedBank,
        Space::Lessons,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .unwrap()
}

#[test]
fn d079_repeats_only_at_round_ends_8_10_12_and_replays() {
    let mut game = deal(2);
    let owner = game.public.active_player;
    let other = 1 - owner;
    // Claim the start marker every round and collect both printed costs by R8.
    let mut planted = false;
    let mut plowed_cell = None;
    for round in 1..=12 {
        assert_eq!(game.public.round, round);
        assert_eq!(game.public.active_player, owner);
        if round == 8 {
            let stock = game.public.players[owner].supply.clone();
            take(&mut game, Space::MeetingPlace, play_d079());
            let p = &game.public.players[owner];
            assert_eq!(p.supply.wood, stock.wood - 1);
            assert_eq!(p.supply.clay, stock.clay - 2);
            assert_eq!(p.card_points, 2);
        } else {
            take(&mut game, Space::MeetingPlace, Detail::None);
        }
        while game.public.round == round {
            let actor = game.public.active_player;
            let legal = game.legal_spaces();
            let (space, detail) = match (actor == owner, round) {
                (true, 1) if legal.contains(&Space::Forest) => (Space::Forest, Detail::None),
                (true, 2) if legal.contains(&Space::ClayPit) => (Space::ClayPit, Detail::None),
                (true, 7) if legal.contains(&Space::Farmland) => {
                    let cell = game.public.players[owner]
                        .farm
                        .iter()
                        .position(|c| matches!(c.tile, agricola_re_ai::model::Tile::Empty))
                        .unwrap();
                    plowed_cell = Some(cell);
                    (Space::Farmland, Detail::Plow { cell })
                }
                (true, 8..=12) if round != 9 && legal.contains(&Space::VegetableSeeds) => {
                    (Space::VegetableSeeds, Detail::None)
                }
                (true, 9) if legal.contains(&Space::GrainUtilization) => {
                    planted = true;
                    (
                        Space::GrainUtilization,
                        Detail::Sow {
                            plantings: vec![Plant {
                                cell: plowed_cell.unwrap(),
                                crop: Crop::Vegetable,
                                extra: false,
                            }],
                            bake: 0,
                        },
                    )
                }
                _ => (filler(&game), Detail::None),
            };
            let before_owner = game.public.players[owner].supply.clone();
            let before_other = game.public.players[other].supply.clone();
            take(&mut game, space, detail);
            if game.public.round != round {
                assert_eq!(actor, other);
                let p = &game.public.players[owner];
                let reward = matches!(round, 8 | 10 | 12);
                assert_eq!(
                    p.supply.wood,
                    before_owner.wood + if reward { before_owner.vegetable } else { 0 },
                    "round {round}"
                );
                assert_eq!(
                    p.supply.stone,
                    before_owner.stone + u32::from(round == 10),
                    "round {round}"
                );
                assert_eq!(
                    game.public.players[other].supply.wood, before_other.wood,
                    "opponent R{round}"
                );
                assert_eq!(
                    game.public.players[other].supply.stone, before_other.stone,
                    "opponent R{round}"
                );
            }
        }
    }
    assert!(planted);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn d079_is_dealt_to_2_through_4_and_r9_purchase_is_atomic() {
    for players in 2..=4 {
        let game = deal(players);
        let owner = game.public.active_player;
        assert!(game.cards.hands[owner].iter().any(|c| c == "D079"));
    }

    let mut game = deal(2);
    let owner = game.public.active_player;
    for round in 1..=8 {
        take(&mut game, Space::MeetingPlace, Detail::None);
        while game.public.round == round {
            let space = if game.public.active_player == owner && round == 1 {
                Space::Forest
            } else if game.public.active_player == owner && round == 2 {
                Space::ClayPit
            } else if game.public.active_player == owner && round == 8 {
                Space::VegetableSeeds
            } else {
                filler(&game)
            };
            let before = game.public.players[owner].supply.clone();
            take(&mut game, space, Detail::None);
            if round == 8 && game.public.round == 9 {
                assert_eq!(before.vegetable, 1);
                assert_eq!(game.public.players[owner].supply.wood, before.wood);
                assert_eq!(game.public.players[owner].supply.stone, before.stone);
            }
        }
    }
    assert!(game.cards.hands[owner].iter().any(|c| c == "D079"));
    let s = &game.public.players[owner].supply;
    assert!(s.wood >= 1 && s.clay >= 2);
    let saved = game.save_json().unwrap();
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: play_d079()
        })
        .is_err());
    assert_eq!(game.save_json().unwrap(), saved);
}

#[test]
fn d079_counts_two_standing_vegetable_fields_and_three_supply_vegetables_separately() {
    use agricola_re_ai::model::Tile;
    // Preserve the #1156 two-field/three-vegetable boundary fixture. The
    // companion test above obtains/sows crops and buys the card by real moves.
    let mut game = deal(2);
    let owner = game.public.active_player;
    while game.public.round < 8 {
        let round = game.public.round;
        take(&mut game, Space::MeetingPlace, Detail::None);
        while game.public.round == round {
            let space = match (game.public.active_player == owner, round) {
                (true, 1) => Space::Forest,
                (true, 2) => Space::ClayPit,
                _ => filler(&game),
            };
            take(&mut game, space, Detail::None);
        }
    }
    take(&mut game, Space::MeetingPlace, play_d079());
    let p = &mut game.public.players[owner];
    for (cell, crop, remaining) in [
        (1, Some(Crop::Vegetable), 2),
        (2, Some(Crop::Vegetable), 1),
        (3, Some(Crop::Grain), 3),
        (4, None, 0),
    ] {
        p.farm[cell].tile = Tile::Field { crop, remaining };
    }
    p.supply.vegetable = 3;
    let (wood, stone) = (p.supply.wood, p.supply.stone);
    while game.public.round == 8 {
        let space = filler(&game);
        take(&mut game, space, Detail::None);
    }
    let p = &game.public.players[owner];
    assert_eq!((p.supply.wood - wood, p.supply.stone - stone), (3, 2));
}

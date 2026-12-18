use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn game_with_e049(builder: usize) -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["E049".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.id != "E049" && c.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(if seat == 0 && kind == CardKind::MinorImprovement {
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
            players: 2,
            seed: 49,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(plain(Space::ResourceMarket)).unwrap();
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E049".into(),
        },
    })
    .unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();
    for _round in 2..6 {
        for space in if builder == 0 {
            [
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
            ]
        } else {
            [
                Space::ClayPit,
                Space::Forest,
                Space::GrainSeeds,
                Space::ReedBank,
            ]
        } {
            game.apply(plain(space)).unwrap();
        }
    }
    if builder == 1 {
        game.apply(plain(Space::DayLaborer)).unwrap();
    }
    assert_eq!(game.public.active_player, builder);
    game
}

fn build(rooms: Vec<usize>, stables: Vec<usize>) -> Action {
    Action {
        space: Space::FarmExpansion,
        detail: Detail::Build { rooms, stables },
    }
}

#[test]
fn e049_two_wood_rooms_pay_one_food_to_owner_for_either_builder() {
    for builder in 0..2 {
        let mut game = game_with_e049(builder);
        let before = game.save_json().unwrap();
        let food = [
            game.public.players[0].supply.food,
            game.public.players[1].supply.food,
        ];
        assert!(game.apply(build(vec![1, 0], vec![])).is_err());
        assert_eq!(game.save_json().unwrap(), before);
        game.apply(build(vec![1, 6], vec![])).unwrap();
        assert_eq!(game.public.players[builder].rooms(), 4);
        assert_eq!(game.public.players[0].supply.food, food[0] + 1);
        assert_eq!(game.public.players[1].supply.food, food[1]);
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

#[test]
fn e049_stables_and_nonwood_rooms_do_not_pay() {
    let mut stables = game_with_e049(1);
    let food = stables.public.players[0].supply.food;
    stables.apply(build(vec![], vec![2])).unwrap();
    assert_eq!(stables.public.players[0].supply.food, food);
    for house in [
        agricola_re_ai::model::House::Clay,
        agricola_re_ai::model::House::Stone,
    ] {
        let mut game = game_with_e049(1);
        game.public.players[1].house = house;
        game.public.players[1].supply.clay = 10;
        game.public.players[1].supply.stone = 10;
        game.apply(build(vec![1, 6], vec![])).unwrap();
        assert_eq!(game.public.players[0].supply.food, food);
    }
}

#[test]
fn e049_pays_on_the_other_players_real_a149_room_choice_once() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    let set = card_set_for_game(4, true);
    let mut hands = [vec!["E049".into()], vec!["A149".into()], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.id != "E049" && c.id != "A149" && c.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let seeded = (seat == 0 && kind == CardKind::MinorImprovement)
                || (seat == 1 && kind == CardKind::Occupation);
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seeded))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 49,
            ..Config::default()
        },
        set,
        hands.to_vec(),
        0,
    )
    .unwrap();
    game.apply(plain(Space::ResourceMarket)).unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A149".into(),
        },
    })
    .unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::ClayPit)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E049".into(),
        },
    })
    .unwrap();
    for space in [Space::Forest, Space::Copse, Space::DayLaborer] {
        game.apply(plain(space)).unwrap();
    }
    assert_eq!(game.public.round, 2);
    for space in [
        Space::DayLaborer,
        Space::Forest,
        Space::ClayPit,
        Space::GrainSeeds,
        Space::Grove,
        Space::ReedBank,
        Space::Copse,
        Space::Fishing,
    ] {
        game.apply(plain(space)).unwrap();
    }
    game.apply(plain(Space::DayLaborer)).unwrap();
    assert_eq!(game.public.active_player, 1);
    let Transition::Paused(pending) = game
        .apply_with_decisions(plain(Space::TravelingPlayers))
        .unwrap()
    else {
        panic!("A149 offer missing")
    };
    let PendingKind::BuildRooms { valid_sites, .. } = pending.kind else {
        panic!("wrong A149 offer")
    };
    let paused = game.save_json().unwrap();
    for accept in [false, true] {
        let mut opened = Game::load_json(&paused).unwrap();
        let food = opened.public.players[0].supply.food;
        let actual = if accept { vec![valid_sites[0]] } else { vec![] };
        opened
            .resolve_pending_and_resume(PendingResolution::BuildRooms { sites: actual })
            .unwrap();
        assert_eq!(
            opened.public.players[0].supply.food,
            food + u32::from(accept)
        );
        assert_eq!(opened.public.players[1].rooms(), 2 + usize::from(accept));
        let saved = opened.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

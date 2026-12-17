use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};

fn action(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn at_round(seed: u64, target: u8) -> Game {
    let mut hands = vec![vec!["A124".to_owned()], vec![]];
    let cards = card_set_for_game(2, true);
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut candidates = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A124");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                candidates
                    .by_ref()
                    .take(if seat == 0 && kind == CardKind::Occupation {
                        6
                    } else {
                        7
                    })
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed,
            players: 2,
            ..Config::default()
        },
        cards,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A124".into(),
        },
    })
    .unwrap();
    for space in [Space::ClayPit, Space::Fishing, Space::DayLaborer] {
        game.apply(action(space)).unwrap();
    }
    while game.public.round < target {
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::Fishing,
            Space::DayLaborer,
        ] {
            game.apply(action(space)).unwrap();
        }
    }
    game
}

#[test]
fn knapper_follows_reveal_slots_not_the_current_round_and_replays() {
    for seats in 2..=4 {
        assert!(card_set_for_game(seats, true).definition("A124").is_some());
    }
    let (seed, mut round_five) = (0..32)
        .map(|seed| (seed, at_round(seed, 5)))
        .find(|(_, game)| Space::from(game.public.revealed[4]) == Space::WesternQuarry)
        .expect("a seed revealing the quarry in slot five");
    let quarry = Space::WesternQuarry;
    let mut fixed_space = round_five.clone();
    let cell = fixed_space.detail_hints(Space::Farmland).plow_cells[0];
    fixed_space
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell },
        })
        .unwrap();
    assert_eq!(fixed_space.public.players[0].supply.stone, 0);

    let mut other = round_five.clone();
    other.apply(action(Space::Forest)).unwrap();
    let stone = other.public.players[1].supply.stone;
    let ore = other.public.accumulations[&quarry];
    other.apply(action(quarry)).unwrap();
    assert_eq!(other.public.players[1].supply.stone, stone + ore);
    assert_eq!(other.public.players[0].supply.stone, 0);
    for game in [&mut round_five, &mut at_round(seed, 8)] {
        let stone = game.public.players[0].supply.stone;
        let ore = game.public.accumulations[&quarry];
        game.apply(action(quarry)).unwrap();
        assert_eq!(game.public.players[0].supply.stone, stone + ore + 1);
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

#[test]
fn stone_can_pay_for_renovation_in_the_same_action() {
    let mut game = at_round(0, 8);
    let space = Space::HouseRedevelopment;
    assert!(game.public.revealed[4..7]
        .iter()
        .any(|card| Space::from(*card) == space));
    game.public.players[0].house = House::Clay;
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.reed = 1;
    // An ordinary worker still only pays the standard stone/reed cost.
    assert!(game.legal_spaces().contains(&space));
    let chosen = SimpleDetails
        .produce(&game.observation(0).unwrap(), space)
        .unwrap();
    game.apply(chosen).unwrap();
    assert_eq!(game.public.players[0].house, House::Stone);
    assert_eq!(game.public.players[0].supply.stone, 0);
}

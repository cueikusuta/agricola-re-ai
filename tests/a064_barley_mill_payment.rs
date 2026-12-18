use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

fn start() -> Game {
    let set = card_set_for_game(2, true);
    assert!(set.definition("A064").is_some());
    let mut hands = vec![vec!["A064".into()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A064");
        hands[0].extend(
            cards
                .by_ref()
                .take(if kind == CardKind::Occupation { 7 } else { 6 })
                .map(|c| c.id.clone()),
        );
        hands[1].extend(cards.take(7).map(|c| c.id.clone()));
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn placement(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn buy(option: usize) -> Action {
    placement(
        Space::MeetingPlace,
        Detail::PlayMinorChoice {
            card_id: "A064".into(),
            option,
        },
    )
}

#[test]
fn explicit_payment_costs_one_wood_and_one_selected_branch() {
    let mut game = start();
    let supply = &mut game.public.players[0].supply;
    supply.wood = 1;
    supply.clay = 4;
    supply.stone = 2;
    for option in [0, 1] {
        let mut trial = game.clone();
        trial.apply(buy(option)).unwrap();
        let owner = &trial.public.players[0];
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(owner.supply.clay, if option == 0 { 0 } else { 4 });
        assert_eq!(owner.supply.stone, if option == 1 { 0 } else { 2 });
        assert!(owner.played_cards.iter().any(|id| id == "A064"));
        assert_eq!(owner.card_points, 1);
    }
    let bytes = game.save_json().unwrap();
    assert!(game.apply(buy(2)).is_err());
    assert_eq!(game.save_json().unwrap(), bytes);
}

#[test]
fn real_clay_payment_round_trips_without_charging_stone() {
    let mut game = start();
    for owner_space in [
        Space::Forest,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::ClayPit,
        Space::ClayPit,
    ] {
        game.apply(placement(owner_space, Detail::None)).unwrap();
        while game.public.active_player != 0 {
            let available = game.legal_spaces();
            let space = [Space::Fishing, Space::ReedBank, Space::DayLaborer]
                .into_iter()
                .find(|s| available.contains(s))
                .unwrap();
            game.apply(placement(space, Detail::None)).unwrap();
        }
    }
    assert_eq!(game.public.players[0].supply.clay, 3);
    // Wait a round for a second delivery instead of fabricating starting clay.
    game.apply(placement(Space::Forest, Detail::None)).unwrap();
    while game.public.active_player != 0 {
        let available = game.legal_spaces();
        let space = [Space::Fishing, Space::ReedBank, Space::DayLaborer]
            .into_iter()
            .find(|s| available.contains(s))
            .unwrap();
        game.apply(placement(space, Detail::None)).unwrap();
    }
    game.apply(placement(Space::ClayPit, Detail::None)).unwrap();
    while game.public.active_player != 0 {
        let available = game.legal_spaces();
        let space = [Space::Fishing, Space::ReedBank, Space::DayLaborer]
            .into_iter()
            .find(|s| available.contains(s))
            .unwrap();
        game.apply(placement(space, Detail::None)).unwrap();
    }
    let before = game.public.players[0].supply.clone();
    assert!(before.clay >= 4);
    game.apply(buy(0)).unwrap();
    assert_eq!(game.public.players[0].supply.clay, before.clay - 4);
    assert_eq!(game.public.players[0].supply.wood, before.wood - 1);
    let bytes = game.save_json().unwrap();
    assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
}

fn before_growth(seed: u64) -> Game {
    let initial = start();
    let hands = initial.cards.hands.clone();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: true,
        },
        initial.card_set.as_ref().clone(),
        hands,
        0,
    )
    .unwrap();
    for space in [
        Space::Forest,
        Space::ReedBank,
        Space::Forest,
        Space::ReedBank,
        Space::FarmExpansion,
        Space::ClayPit,
        Space::Forest,
        Space::ClayPit,
    ] {
        let detail = if space == Space::FarmExpansion {
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            }
        } else {
            Detail::None
        };
        game.apply(placement(space, detail)).unwrap();
        while game.public.active_player != 0 {
            let legal = game.legal_spaces();
            let fill = [Space::Fishing, Space::DayLaborer, Space::GrainSeeds]
                .into_iter()
                .find(|s| legal.contains(s))
                .unwrap();
            game.apply(placement(fill, Detail::None)).unwrap();
        }
    }
    game
}

#[test]
fn real_room_growth_requires_full_payment_and_replays_both_growth_spaces() {
    let before = (1..40)
        .map(before_growth)
        .find(|game| game.legal_spaces().contains(&Space::FamilyGrowthWithRoom))
        .expect("Family Growth with Room at R5");
    assert_eq!(before.public.round, 5);
    assert_eq!(before.public.players[0].rooms(), 3);
    assert_eq!(before.public.players[0].family, 2);
    assert_eq!(before.public.players[0].supply.clay, 4);
    let mut stone_game = before.clone();
    while stone_game.public.round < 8 {
        let legal = stone_game.legal_spaces();
        let space = [Space::Forest, Space::ReedBank]
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap();
        placement_with_opponent(&mut stone_game, space);
    }
    placement_with_opponent(&mut stone_game, Space::WesternQuarry);
    assert!(stone_game.public.players[0].supply.stone >= 2);
    for (before, option) in [(before, 0), (stone_game, 1)] {
        for space in [Space::FamilyGrowthWithRoom, Space::ModestFamilyGrowth] {
            let mut game = before.clone();
            let saved = game.save_json().unwrap();
            assert!(game
                .apply(placement(
                    space,
                    Detail::GrowWithMinor {
                        card_id: "A064".into()
                    }
                ))
                .is_err());
            assert_eq!(game.save_json().unwrap(), saved);
            assert!(game
                .apply(placement(
                    space,
                    Detail::PlayMinorChoice {
                        card_id: "A064".into(),
                        option: 2
                    }
                ))
                .is_err());
            assert_eq!(game.save_json().unwrap(), saved);
            game.apply(placement(
                space,
                Detail::PlayMinorChoice {
                    card_id: "A064".into(),
                    option,
                },
            ))
            .unwrap();
            let p = &game.public.players[0];
            let initial = &before.public.players[0].supply;
            assert_eq!(p.family, 3);
            assert_eq!(p.newborns, 1);
            assert_eq!(p.supply.wood, initial.wood - 1);
            assert_eq!(
                p.supply.clay,
                initial.clay - if option == 0 { 4 } else { 0 }
            );
            assert_eq!(
                p.supply.stone,
                initial.stone - if option == 1 { 2 } else { 0 }
            );
            assert_eq!(p.card_points, 1);
            let bytes = game.save_json().unwrap();
            assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
        }
    }
}

fn placement_with_opponent(game: &mut Game, space: Space) {
    game.apply(placement(space, Detail::None)).unwrap();
    while game.public.active_player != 0 {
        let legal = game.legal_spaces();
        let fill = [Space::Fishing, Space::DayLaborer, Space::GrainSeeds]
            .into_iter()
            .find(|s| legal.contains(s))
            .unwrap();
        game.apply(placement(fill, Detail::None)).unwrap();
    }
}

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, RoundCard, Space};

fn action(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn setup() -> Game {
    let seed = (0..128)
        .find(|&seed| {
            Game::new(Config {
                seed,
                ..Config::default()
            })
            .hidden_round_deck
            .last()
                == Some(&RoundCard::SheepMarket)
        })
        .unwrap();
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B034".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B034");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let add = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(cards.by_ref().take(add).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(action(
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B034".into(),
        },
    ))
    .unwrap();
    for space in [
        Space::Forest,
        Space::Fishing,
        Space::ClayPit,
        Space::Forest,
        Space::ClayPit,
    ] {
        game.apply(action(space, Detail::None)).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (2, 0));
    game
}

fn sheep(pet: bool, stable: Option<usize>, discard: u32) -> Action {
    action(
        Space::SheepMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: stable.into_iter().collect(),
            pet,
            cook: 0,
            discard,
            to_cards: vec![],
        }),
    )
}

#[test]
fn b034_scores_first_fully_accommodated_take_only_across_round_and_reload() {
    for keep_first in [false, true] {
        let mut game = setup();
        game.apply(sheep(keep_first, None, u32::from(!keep_first)))
            .unwrap();
        assert_eq!(game.public.players[0].bonus_points, i32::from(keep_first));
        assert_eq!(
            game.public.card_uses_game.get("B034"),
            keep_first.then_some(&1)
        );
        game.apply(action(Space::Fishing, Detail::None)).unwrap();
        let saved = game.save_json().unwrap();
        let mut game = Game::load_json(&saved).unwrap();
        assert_eq!(game.save_json().unwrap(), saved);
        assert_eq!((game.public.round, game.public.active_player), (3, 0));
        let site = game.detail_hints(Space::FarmExpansion).stable_cells[0];
        game.apply(action(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![site],
            },
        ))
        .unwrap();
        game.apply(action(Space::Forest, Detail::None)).unwrap();
        game.apply(sheep(false, Some(site), 0)).unwrap();
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            1 + u32::from(keep_first)
        );
        assert_eq!(game.public.players[0].bonus_points, 1);
        assert_eq!(game.public.card_uses_game.get("B034"), Some(&1));
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

#[test]
fn b034_scores_each_animal_on_the_first_full_take() {
    let mut game = setup();
    // Let the sheep accumulate for two rounds.
    for space in [Space::DayLaborer, Space::Fishing] {
        game.apply(action(space, Detail::None)).unwrap();
    }
    assert_eq!(game.public.animal_accumulations[&Space::SheepMarket], 2);
    let site = game.detail_hints(Space::FarmExpansion).stable_cells[0];
    game.apply(action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![site],
        },
    ))
    .unwrap();
    game.apply(action(Space::Forest, Detail::None)).unwrap();
    game.apply(sheep(true, Some(site), 0)).unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[0].bonus_points, 2);
}

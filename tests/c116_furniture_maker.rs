use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

fn collect(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn learn(game: &mut Game, id: &str) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: id.to_owned(),
        },
    })
    .unwrap();
}

#[test]
fn c116_counts_a_later_lessons_fee_but_not_its_own_or_another_seats() {
    let set = card_set_for_game(2, true);
    assert!(set.definition("C116").is_some());
    let mut hands = [
        vec!["C116".to_owned(), "D100".to_owned()],
        vec!["E107".to_owned()],
    ];
    let mut occupations = set.definitions.iter().filter(|card| {
        card.kind == CardKind::Occupation && !["C116", "D100", "E107"].contains(&card.id.as_str())
    });
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement);
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(
            occupations
                .by_ref()
                .take(5 + seat)
                .map(|card| card.id.clone()),
        );
        hand.extend(minors.by_ref().take(7).map(|card| card.id.clone()));
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        set,
        hands.to_vec(),
        0,
    )
    .unwrap();
    let original = game.public.players[0].supply.wood;
    learn(&mut game, "C116");
    assert_eq!(game.public.players[0].supply.wood, original + 1);
    collect(&mut game, Space::Fishing);
    collect(&mut game, Space::DayLaborer);
    collect(&mut game, Space::Forest);
    assert_eq!(game.public.round, 2);
    collect(&mut game, Space::ReedBank);
    let white = game.public.players[0].supply.wood;
    let black = game.public.players[1].supply.wood;
    learn(&mut game, "E107");
    assert_eq!(game.public.players[0].supply.wood, white);
    assert_eq!(game.public.players[1].supply.wood, black);
    collect(&mut game, Space::DayLaborer);
    collect(&mut game, Space::Forest);
    assert_eq!(game.public.round, 3);
    let food = game.public.players[0].supply.food;
    learn(&mut game, "D100");
    assert_eq!(game.public.players[0].supply.food, food - 1);
    assert_eq!(game.public.players[0].supply.wood, white + 1);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

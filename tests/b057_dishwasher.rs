use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, RoundCard, Space};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn renovate() -> Action {
    Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    }
}

fn start() -> Game {
    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["B057".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = cards
            .definitions
            .iter()
            .filter(|d| d.kind == kind && d.id != "B057");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(
                definitions
                    .by_ref()
                    .take(7 - reserved)
                    .map(|d| d.id.clone()),
            );
        }
    }
    (0..128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let reveal: Vec<_> = game
                .public
                .revealed
                .iter()
                .chain(game.hidden_round_deck.iter().rev())
                .copied()
                .collect();
            (reveal[4] == RoundCard::WesternQuarry && reveal[5] == RoundCard::HouseRedevelopment)
                .then_some(game)
        })
        .expect("a legal standard stage-two reveal order exists")
}

#[test]
fn dishwasher_pays_at_round_start_only_before_the_owners_renovations() {
    let mut game = start();
    let play = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B057".into(),
        },
    };
    let schedule = [
        (
            work(Space::Forest),
            Space::ReedBank,
            work(Space::ClayPit),
            House::Wood,
            0,
        ),
        (work(Space::ReedBank), Space::Forest, play, House::Wood, 0),
        (
            work(Space::ClayPit),
            Space::Forest,
            work(Space::Fishing),
            House::Wood,
            0,
        ),
        (
            work(Space::Forest),
            Space::ClayPit,
            work(Space::ReedBank),
            House::Wood,
            4,
        ),
        (
            work(Space::ClayPit),
            Space::Forest,
            work(Space::ReedBank),
            House::Wood,
            0,
        ),
        (
            renovate(),
            Space::Forest,
            work(Space::WesternQuarry),
            House::Clay,
            0,
        ),
        (
            renovate(),
            Space::Forest,
            work(Space::Fishing),
            House::Stone,
            4,
        ),
    ];
    for (idx, (first, opponent, second, house, feeding)) in schedule.into_iter().enumerate() {
        let round = u8::try_from(idx + 1).unwrap();
        assert_eq!(game.public.round, round);
        game.apply(first).unwrap();
        game.apply(work(opponent)).unwrap();
        let before_purchase = (round == 2).then(|| game.public.players[0].supply.clone());
        game.apply(second).unwrap();
        let before = &game.public.players[0];
        if let Some(supply) = before_purchase {
            assert!(before.played_cards.iter().any(|card| card == "B057"));
            assert_eq!(before.supply.wood, supply.wood - 1);
            assert_eq!(before.supply.clay, supply.clay - 1);
            assert_eq!(before.supply.food, supply.food);
        }
        assert_eq!(before.house, house);
        let expected = before.supply.food - feeding + u32::from(round >= 2 && house == House::Wood);
        game.apply(work(Space::DayLaborer)).unwrap();
        assert_eq!(game.public.round, round + 1);
        assert_eq!(game.public.players[0].supply.food, expected);
        let saved = game.save_json().unwrap();
        game = Game::load_json(&saved).unwrap();
        assert_eq!(game.save_json().unwrap(), saved);
    }
}

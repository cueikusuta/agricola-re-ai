use agricola_re_ai::cards::{can_play, card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, Space};

fn accept(game: &mut Game, space: Space, detail: Detail) {
    let round = game.public.round;
    let seat = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("R{round} / seat {seat} / {space:?}: {e}"));
}

fn minor(id: &str) -> Detail {
    Detail::PlayMinor { card_id: id.into() }
}

fn rest_of_round(game: &mut Game, owner: usize) {
    let round = game.public.round;
    while game.public.round == round {
        let spaces = if game.public.active_player == owner {
            [Space::ClayPit, Space::ReedBank, Space::Forest]
        } else {
            [Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        };
        let legal = game.legal_spaces();
        let space = spaces
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap();
        accept(game, space, Detail::None);
    }
}

fn standard_deal() -> Game {
    let deck = card_set_for_game(2, true);
    // The deal pool grows as cards are implemented, and each addition reshuffles
    // every seed's hands, so the first seed that deals Credit to the start
    // player keeps moving (310 after the Issue #573 on-play batch). Widen the
    // search window like tests/b122_mineralogist.rs; the card must stay
    // normally dealt, never hand-pinned.
    (1..=2048)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    seed,
                    ..Config::default()
                },
                deck.clone(),
            )
            .unwrap();
            let first = game.public.active_player;
            game.cards.hands[first]
                .iter()
                .any(|id| id == "A054")
                .then_some(game)
        })
        .expect("Credit is normally dealt")
}

fn deal_with_sculpture_course(deck: CardSet) -> Game {
    let mut hands = vec![vec!["A054".into(), "B053".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = deck
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !["A054", "B053"].contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let dealt = if seat == 0 && kind == CardKind::MinorImprovement {
                2
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - dealt).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(Config::default(), deck, hands, 0).unwrap()
}

fn assert_saved_game_replays(game: &Game) {
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn credit_pays_once_or_begs_at_non_harvest_round_end_only() {
    let mut game = standard_deal();
    let owner = game.public.active_player;
    let before = game.public.players[owner].supply.food;
    accept(&mut game, Space::MeetingPlace, minor("A054"));
    assert_eq!(game.public.players[owner].supply.food, before + 5);
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "A054"));
    for end_round in 1..=3 {
        assert_eq!(game.public.round, end_round);
        rest_of_round(&mut game, owner);
        let holder = &game.public.players[owner];
        assert_eq!(holder.supply.food, before + 5 - u32::from(end_round));
        assert_eq!(holder.begging, 0);
    }
    assert_eq!(game.public.round, 4);
    rest_of_round(&mut game, owner);
    assert_eq!(
        game.public.players[owner].supply.food, 0,
        "only feeding in R4"
    );
    assert_eq!(game.public.players[owner].begging, 0, "no R4 debt");
    rest_of_round(&mut game, owner);
    assert_eq!(game.public.round, 6);
    assert_eq!(game.public.players[owner].begging, 1, "unpaid R5 debt");
    assert_eq!(game.public.players[1 - owner].begging, 0, "owner only");
    assert_saved_game_replays(&game);
}

#[test]
fn end_of_round_food_is_available_for_credit_even_if_the_debt_card_was_played_first() {
    let deck = card_set_for_game(2, true);
    let mut game = deal_with_sculpture_course(deck);
    accept(&mut game, Space::MeetingPlace, minor("A054"));
    accept(&mut game, Space::DayLaborer, Detail::None);
    accept(&mut game, Space::GrainSeeds, Detail::None);
    rest_of_round(&mut game, 0);
    accept(&mut game, Space::MeetingPlace, minor("B053"));
    while game.public.round < 5 {
        rest_of_round(&mut game, 0);
    }
    let p = &game.public.players[0];
    assert_eq!(p.played_cards, vec!["A054".to_owned(), "B053".to_owned()]);
    assert_eq!(
        (p.supply.wood, p.supply.stone, p.supply.food, p.begging),
        (0, 0, 0, 0)
    );
    accept(&mut game, Space::Forest, Detail::None);
    let wood = game.public.players[0].supply.wood;
    rest_of_round(&mut game, 0);
    let p = &game.public.players[0];
    assert_eq!((p.supply.wood, p.supply.food, p.begging), (wood - 1, 1, 0));
    assert_saved_game_replays(&game);
}

#[test]
fn credit_has_the_printed_three_occupation_limit_and_no_purchase_cost() {
    for players in 2..=4 {
        let deck = card_set_for_game(players, true);
        let card = deck.definition("A054").expect("Credit in standard pool");
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut owner = Player::new(0, 0);
        let mut occupations = deck
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation);
        for _ in 0..3 {
            owner
                .played_cards
                .push(occupations.next().unwrap().id.clone());
        }
        assert!(can_play(&deck, card, &owner, 1, 0));
        owner
            .played_cards
            .push(occupations.next().unwrap().id.clone());
        assert!(!can_play(&deck, card, &owner, 1, 0));
    }
}

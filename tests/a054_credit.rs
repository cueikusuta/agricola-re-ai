#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::cards::{can_play, card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Game, Player, Space};
use card_deal::{
    assert_normally_dealt_in_pool, assert_normally_dealt_in_standard_pool, expanded_pool,
    game_with_explicit_cards, game_with_explicit_cards_from_pool,
};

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

fn assert_saved_game_replays(game: &Game) {
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn credit_is_normally_dealt_in_standard_pool() {
    for players in 2..=4 {
        let (game, seat, _scanned) = assert_normally_dealt_in_standard_pool(players, "A054");
        assert!(game.cards.hands[seat].iter().any(|id| id == "A054"));
    }
}

#[test]
fn credit_pays_once_or_begs_at_non_harvest_round_end_only() {
    let mut game = game_with_explicit_cards(2, 1, 0, &[&["A054"], &[]]);
    let owner = game.public.active_player;
    assert_eq!(owner, 0);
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
    let mut game = game_with_explicit_cards(2, 1, 0, &[&["A054", "B053"], &[]]);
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

#[test]
fn credit_effect_and_deal_stay_stable_under_840_card_pool_growth() {
    let expanded = expanded_pool(card_set_for_game(2, true), 420);
    assert!(expanded.definitions.len() >= 840);

    // Explicit-hand effect test stays O(1) and deterministic even at 840 cards.
    let mut game = game_with_explicit_cards_from_pool(&expanded, 2, 1, 0, &[&["A054"], &[]]);
    assert_eq!(game.card_set.definitions.len(), 28);
    let before = game.public.players[0].supply.food;
    accept(&mut game, Space::MeetingPlace, minor("A054"));
    assert_eq!(game.public.players[0].supply.food, before + 5);
    rest_of_round(&mut game, 0);
    assert_eq!(game.public.players[0].supply.food, before + 4);

    // Lightweight standard-deal scan still finds a valid Game::with_cards deal at 840 cards.
    let (dealt_game, seat, _scanned) = assert_normally_dealt_in_pool(expanded, 2, "A054");
    assert!(dealt_game.cards.hands[seat].iter().any(|id| id == "A054"));
}

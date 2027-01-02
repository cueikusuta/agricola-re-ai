//! D165: use the printed vertical adjacency condition in a legal four-seat game.
//! Explicit initial hands use the standard registry; no midgame state is inserted.
//! Sheep are deliberately discarded so even an erroneous extra boar has a
//! legal home in the negative cases. Every finished scenario replays its log.

#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest_window_and_adjacency::{AdjacencyAxis, BoardLayout};
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundCard, Space};
use card_deal::{explicit_hands_from_deck, find_round_order_seed, minimal_deck_from_pool};

fn seed() -> u64 {
    find_round_order_seed(4, |game| {
        let mut order = game.public.revealed.clone();
        order.extend(game.hidden_round_deck.iter().rev().copied());
        order.get(2) == Some(&RoundCard::Fencing) && order.get(3) == Some(&RoundCard::SheepMarket)
    })
}

fn accept(game: &mut Game, space: Space, detail: Detail) {
    let round = game.public.round;
    let seat = game.public.active_player;
    assert!(game.legal_spaces().contains(&space), "R{round} seat {seat} {space:?} legal");
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("R{round} seat {seat} {space:?}: {e}"));
}

fn neutral(game: &mut Game) {
    let seat = game.public.active_player;
    let legal = game.legal_spaces();
    // The two seats used for a real fence need four wood. Stock comes from
    // ordinary accumulation placements, never from a mutation of the fixture.
    let wood = [Space::Forest, Space::Grove, Space::Copse];
    let filler = [
        Space::Fishing,
        Space::DayLaborer,
        Space::Hollow,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::TravelingPlayers,
        Space::Forest,
        Space::Grove,
        Space::Copse,
    ];
    let space = if seat < 2 && game.public.players[seat].supply.get(Good::Wood) < 4 {
        wood.into_iter().find(|s| legal.contains(s))
    } else {
        None
    }
    .or_else(|| filler.into_iter().find(|s| legal.contains(s)))
    .expect("a neutral legal placement");
    accept(game, space, Detail::None);
}

fn game_with_d165() -> Game {
    let pool = card_set_for_game(4, true);
    let deck = minimal_deck_from_pool(&pool, 4, &["D165", "B117"]);
    let hands = explicit_hands_from_deck(&deck, 4, &[&["D165", "B117"], &[], &[], &[]]);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: seed(),
            additional_action_space_enabled: true,
        },
        deck,
        hands,
        0,
    )
    .expect("normal explicit initial deal");
    assert_eq!(game.public.active_player, 0);
    accept(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D165".into(),
        },
    );
    assert!(game.public.players[0].played_cards.iter().any(|id| id == "D165"));
    for _ in 0..40 {
        if game.public.round == 4 {
            break;
        }
        neutral(&mut game);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0, "normal starting seat is unchanged");
    assert_eq!(game.public.revealed.get(2), Some(&RoundCard::Fencing));
    assert_eq!(game.public.revealed.get(3), Some(&RoundCard::SheepMarket));
    assert!(game.public.animal_accumulations[&Space::SheepMarket] > 0);
    let layout = BoardLayout::revised_2016(
        4,
        &game.public.revealed.iter().map(|rc| match rc {
            RoundCard::MajorImprovement => Space::MajorImprovement,
            RoundCard::Fencing => Space::Fencing,
            RoundCard::GrainUtilization => Space::GrainUtilization,
            RoundCard::SheepMarket => Space::SheepMarket,
            other => panic!("unexpected stage-one card {other:?}"),
        }).collect::<Vec<_>>(),
    );
    assert_eq!(layout.adjacent_spaces(Space::SheepMarket, AdjacencyAxis::AboveOrBelow), vec![Space::Fencing]);
    assert!(layout.adjacent_spaces(Space::SheepMarket, AdjacencyAxis::LeftOrRight).contains(&Space::ClayPit));
    game
}

fn next_owner(game: &mut Game) {
    for _ in 0..4 {
        if game.public.active_player == 0 {
            break;
        }
        neutral(game);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.round, 4);
}

fn fence(game: &mut Game) {
    let seat = game.public.active_player;
    assert!(game.public.players[seat].supply.get(Good::Wood) >= 4);
    accept(
        game,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![14]],
        },
    );
    assert!(game.public.used_by_player[seat].contains(&Space::Fencing));
}

fn discard_sheep(game: &mut Game, space: Space, quantity: u32, expected_boars: u32) {
    assert_eq!(game.public.active_player, 0);
    let owner = &game.public.players[0];
    assert!(owner.pet.is_none(), "a free pet slot makes the negative case falsifiable");
    assert!(!owner.forbids_house_animals());
    let before_boars = owner.animal_count(Animal::Boar);
    let before_sheep = owner.animal_count(Animal::Sheep);
    let before_food = owner.supply.get(Good::Food);
    accept(
        game,
        space,
        Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: quantity,
            to_cards: vec![],
        }),
    );
    let owner = &game.public.players[0];
    assert_eq!(owner.animal_count(Animal::Sheep), before_sheep);
    assert_eq!(owner.animal_count(Animal::Boar), before_boars + expected_boars);
    if expected_boars == 0 {
        assert!(owner.pet.is_none(), "boar housing remained available");
    }
    if space == Space::AnimalMarket {
        assert_eq!(owner.supply.get(Good::Food), before_food + 1);
    }
    let save = game.save_json().unwrap();
    let loaded = Game::load_json(&save).expect("canonical event-log replay");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.integrity_hash(), game.integrity_hash());
}

fn use_sheep_market(game: &mut Game, expected_boars: u32) {
    let quantity = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(quantity > 0, "naturally replenished sheep market");
    discard_sheep(game, Space::SheepMarket, quantity, expected_boars);
}

#[test]
fn vertical_neighbour_occupation_grants_one_boar_and_replays() {
    let mut game = game_with_d165();
    fence(&mut game);
    next_owner(&mut game);
    assert!(game.public.used_by_player[0].contains(&Space::Fencing));
    use_sheep_market(&mut game, 1);
}

#[test]
fn horizontal_neighbour_only_grants_no_boar() {
    let mut game = game_with_d165();
    accept(&mut game, Space::ClayPit, Detail::None);
    next_owner(&mut game);
    assert!(game.public.used_by_player[0].contains(&Space::ClayPit));
    assert!(!game.public.used_by_player[0].contains(&Space::Fencing));
    use_sheep_market(&mut game, 0);
}

#[test]
fn other_players_vertical_occupation_grants_no_boar() {
    let mut game = game_with_d165();
    accept(&mut game, Space::ClayPit, Detail::None);
    assert_eq!(game.public.active_player, 1);
    fence(&mut game);
    next_owner(&mut game);
    assert!(game.public.used_by_player[1].contains(&Space::Fencing));
    assert!(!game.public.used_by_player[0].contains(&Space::Fencing));
    use_sheep_market(&mut game, 0);
}

#[test]
fn animal_market_purchase_never_triggers() {
    let mut game = game_with_d165();
    // ExtraLessons is directly above AnimalMarket in the 4p layout.
    // The extra board was enabled at construction, not mid-game.
    accept(
        &mut game,
        Space::ExtraLessons,
        Detail::PlayOccupation {
            card_id: "B117".into(),
        },
    );
    next_owner(&mut game);
    assert!(game.public.used_by_player[0].contains(&Space::ExtraLessons));
    discard_sheep(&mut game, Space::AnimalMarket, 1, 0);
}

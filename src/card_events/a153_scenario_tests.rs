//! A153 豚持ち (Pig Owner) scenario coverage through real game actions.
//!
//! The main integration suite lives under the protected `tests/` path. These
//! crate-local scenarios complement it with the card-pool boundary, the free
//! occupation play cost, and the ordering of the acquisition trigger around
//! playing A153.

use crate::cards::{card_set_for_game, CardKind};
use crate::engine::{Action, AnimalPlan, Detail};
use crate::model::{pasture_border, Animal, Config, Game, Pasture, Space, Tile};

fn game_with_a153() -> Game {
    let set = card_set_for_game(4, true);
    let mut occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.iter().any(|id| id == "A153"));
    occupations.retain(|id| id != "A153");
    assert!(occupations.len() >= 27, "four players need 28 occupations");
    assert!(
        minors.len() >= 28,
        "four players need 28 minor improvements"
    );

    let mut hands = Vec::with_capacity(4);
    let mut occ_cursor = 0;
    let mut minor_cursor = 0;
    for seat in 0..4 {
        let mut hand = Vec::with_capacity(14);
        if seat == 0 {
            hand.push("A153".to_string());
        }
        while hand
            .iter()
            .filter(|id| {
                set.definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .count()
            < 7
        {
            hand.push(occupations[occ_cursor].clone());
            occ_cursor += 1;
        }
        while hand
            .iter()
            .filter(|id| {
                set.definition(id)
                    .is_some_and(|card| card.kind == CardKind::MinorImprovement)
            })
            .count()
            < 7
        {
            hand.push(minors[minor_cursor].clone());
            minor_cursor += 1;
        }
        hands.push(hand);
    }

    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 0xA153,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .expect("four-player game with A153 in seat 0's hand")
}

fn give_boars(game: &mut Game, count: u32) {
    let player = &mut game.public.players[0];
    for &cell in &[0, 1, 2] {
        player.farm[cell].tile = Tile::Pasture { id: 1 };
    }
    player.fences.extend(pasture_border(&[0, 1, 2]));
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![0, 1, 2],
        animal: Some(Animal::Boar),
        quantity: count,
    });
}

fn give_seat0_a_fourth_worker_for_scenarios(game: &mut Game) {
    // These focused scenarios perform several seat-0 actions without playing
    // through intervening seats, so grant only the action quota needed by the
    // test fixture. This is not part of the card behavior under test.
    game.public.players[0].family = 4;
    game.public.work_quota[0] = 4;
}

fn seat0_action(game: &mut Game, space: Space, detail: Detail) {
    game.public.active_player = 0;
    game.apply(Action { space, detail })
        .expect("scenario action should resolve");
}

fn play_a153(game: &mut Game) {
    seat0_action(
        game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A153".to_string(),
        },
    );
}

fn acquire_one_boar(game: &mut Game) {
    seat0_action(
        game,
        Space::AnimalMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Boar,
            to_pastures: vec![(1, 1)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }),
    );
}

fn resources(game: &Game) -> (u32, u32, u32, u32, u32) {
    let supply = &game.public.players[0].supply;
    (
        supply.food,
        supply.wood,
        supply.clay,
        supply.reed,
        supply.stone,
    )
}

#[test]
fn a153_scope_is_four_players_and_occupation_has_no_printed_cost() {
    let three_player_pool = card_set_for_game(3, true);
    assert!(
        three_player_pool.definition("A153").is_none(),
        "A153 is not eligible in a three-player game"
    );

    let four_player_pool = card_set_for_game(4, true);
    let definition = four_player_pool
        .definition("A153")
        .expect("A153 is eligible in a four-player game");
    assert!(definition.cost.is_empty(), "A153 has no printed play cost");

    let mut game = game_with_a153();
    give_seat0_a_fourth_worker_for_scenarios(&mut game);
    let resources_before = resources(&game);
    play_a153(&mut game);

    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A153"));
    assert_eq!(
        resources(&game),
        resources_before,
        "playing the free first occupation pays no goods"
    );
    assert_eq!(game.public.players[0].animal_acquisition_bonus_points, 0);
}

#[test]
fn a153_checks_the_threshold_only_on_an_acquisition_after_play() {
    // Reaching the threshold before A153 is in play does not score
    // retroactively when the occupation is later played.
    let mut before_play = game_with_a153();
    give_seat0_a_fourth_worker_for_scenarios(&mut before_play);
    give_boars(&mut before_play, 4);
    acquire_one_boar(&mut before_play);
    assert_eq!(before_play.public.players[0].animal_count(Animal::Boar), 5);
    assert_eq!(
        before_play.public.players[0].animal_acquisition_bonus_points,
        0
    );
    play_a153(&mut before_play);
    assert_eq!(
        before_play.public.players[0].animal_acquisition_bonus_points,
        0
    );
    assert!(!before_play.public.players[0]
        .animal_acquisition_bonus_fired
        .contains("A153"));

    // Conversely, playing with five boars does not itself fire the effect;
    // an animal-acquisition event after play does, at the >=5 boundary.
    let mut after_play = game_with_a153();
    give_seat0_a_fourth_worker_for_scenarios(&mut after_play);
    give_boars(&mut after_play, 5);
    play_a153(&mut after_play);
    assert_eq!(
        after_play.public.players[0].animal_acquisition_bonus_points,
        0
    );

    seat0_action(&mut after_play, Space::Forest, Detail::None);
    assert_eq!(
        after_play.public.players[0].animal_acquisition_bonus_points,
        0
    );
    assert!(!after_play.public.players[0]
        .animal_acquisition_bonus_fired
        .contains("A153"));

    acquire_one_boar(&mut after_play);
    assert_eq!(after_play.public.players[0].animal_count(Animal::Boar), 6);
    assert_eq!(
        after_play.public.players[0].animal_acquisition_bonus_points,
        3
    );
    assert!(after_play.public.players[0]
        .animal_acquisition_bonus_fired
        .contains("A153"));
}

//! Integration tests for E048 町役場 (Town Hall):
//! Cost: 2 wood + 2 clay; 2 printed bonus points.
//! In each harvest feeding phase, gain 1 food if living in a clay house,
//! 2 food if living in a stone house, and 0 food in a wood house.

use agricola_re_ai::cards::{verified_band_e_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{House, Space};
use agricola_re_ai::{Config, Game};

fn e048_test_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("2p preset must build");
    let e048 = verified_band_e_cards()
        .into_iter()
        .find(|c| c.id == "E048")
        .expect("E048 must exist in verified_band_e_cards");
    set.definitions.push(e048);
    set
}

fn setup_round4_harvest_with_e048(house: House) -> Game {
    let config = Config {
        players: 2,
        seed: 12345,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, e048_test_set()).expect("game with E048 must init");
    while game.public.revealed.len() < 4 {
        let next = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next);
    }
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E048");
    }
    game.cards.undealt.retain(|id| id != "E048");
    game.public.players[0].played_cards.push("E048".to_owned());
    game.public.players[0].card_points += 2;
    game.public.players[0].house = house;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;

    game.public.round = 4;
    game.public.used = [Space::DayLaborer, Space::Fishing, Space::Forest]
        .into_iter()
        .collect();
    game.public.workers_placed = vec![1, 2];
    game.public.active_player = 0;
    assert!(game.will_harvest_after_work());
    game
}

#[test]
fn e048_clay_house_gains_one_food_per_harvest_feeding() {
    let mut game = setup_round4_harvest_with_e048(House::Clay);
    game.apply_with_harvest_policy(
        Action {
            space: Space::ReedBank,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("round-4 harvest must succeed");

    assert_eq!(game.public.round, 5);
    assert_eq!(
        game.public.players[0].supply.food, 7,
        "10 food - 4 feeding + 1 from E048 in a clay house = 7"
    );
    assert_eq!(game.public.players[0].begging, 0);
}

#[test]
fn e048_stone_house_gains_two_food_per_harvest_feeding() {
    let mut game = setup_round4_harvest_with_e048(House::Stone);
    game.apply_with_harvest_policy(
        Action {
            space: Space::ReedBank,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("round-4 harvest must succeed");

    assert_eq!(game.public.round, 5);
    assert_eq!(
        game.public.players[0].supply.food, 8,
        "10 food - 4 feeding + 2 from E048 in a stone house = 8"
    );
    assert_eq!(game.public.players[0].begging, 0);
}

#[test]
fn e048_wood_house_gains_no_food_per_harvest_feeding() {
    let mut game = setup_round4_harvest_with_e048(House::Wood);
    game.apply_with_harvest_policy(
        Action {
            space: Space::ReedBank,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("round-4 harvest must succeed");

    assert_eq!(game.public.round, 5);
    assert_eq!(
        game.public.players[0].supply.food, 6,
        "10 food - 4 feeding + 0 from E048 in a wood house = 6"
    );
    assert_eq!(game.public.players[0].begging, 0);
}

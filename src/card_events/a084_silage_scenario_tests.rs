//! A084 穀物飼料 (Silage) scenario coverage through the round-end dispatcher.
//!
//! The older integration test pins the field-grain happy path. These cases
//! broaden it to species priority, payment priority, harvest/no-capacity gates,
//! and repeat firing on later non-harvest rounds.

use crate::cards::{card_set_for_game, verified_band_a_cards};
use crate::model::{Animal, Config, Crop, Game, Pasture, Tile};
use crate::pending::{PendingResolution, Transition};
use crate::returning_home::ReturningHomeResolution;

fn accept_choice(game: &mut Game, index: Option<usize>) {
    let transition = game
        .run_post_harvest_round_end_stage()
        .expect("round-end stage");
    if matches!(transition, Transition::Paused(_)) {
        let resolution = match index {
            Some(index) => ReturningHomeResolution::ChooseOption { index },
            None => ReturningHomeResolution::Decline,
        };
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::to_value(resolution).unwrap(),
        })
        .expect("choice resolves");
    }
    game.dispatch_round_end().expect("round end dispatch");
}

fn a084_game(round: u8) -> Game {
    let mut set = card_set_for_game(2, true);
    if set.definition("A084").is_none() {
        set.definitions.extend(
            verified_band_a_cards()
                .into_iter()
                .filter(|card| card.id == "A084"),
        );
    }
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 0xA084,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("A084 test game");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A084");
    }
    game.cards.undealt.retain(|id| id != "A084");
    game.public.players[0].played_cards.push("A084".into());
    game.public.round = round;
    game
}

fn house_animals(game: &mut Game, animal: Animal, quantity: u32) {
    let player = &mut game.public.players[0];
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5],
        animal: Some(animal),
        quantity,
    });
}

#[test]
fn a084_uses_supply_grain_first_and_breeds_only_one_species_in_priority_order() {
    let mut game = a084_game(2);
    let player = &mut game.public.players[0];
    player.supply.grain = 1;
    player.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    house_animals(&mut game, Animal::Sheep, 2);
    // A second eligible species must not also breed during this single effect.
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![8, 9],
        animal: Some(Animal::Boar),
        quantity: 2,
    });

    accept_choice(&mut game, Some(0));
    let player = &game.public.players[0];
    assert_eq!(player.pastures[0].quantity, 3, "chosen sheep breeds");
    assert_eq!(player.pastures[1].quantity, 2, "only one species breeds");
    assert_eq!(player.supply.grain, 0, "supply grain is spent first");
    assert_eq!(
        player.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
}

#[test]
fn a084_uses_field_grain_when_supply_is_empty_and_repeats_each_non_harvest_round() {
    let mut game = a084_game(1);
    game.public.players[0].supply.grain = 0;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    house_animals(&mut game, Animal::Boar, 2);

    accept_choice(&mut game, Some(0));
    assert_eq!(game.public.players[0].pastures[0].quantity, 3);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        }
    );
    game.public.round = 2;
    game.public.returning_home = Default::default();
    accept_choice(&mut game, Some(0));
    assert_eq!(game.public.players[0].pastures[0].quantity, 4);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
}

#[test]
fn a084_does_not_fire_on_harvest_rounds_or_without_an_eligible_birth() {
    let mut game = a084_game(4);
    game.public.players[0].supply.grain = 2;
    house_animals(&mut game, Animal::Sheep, 2);
    accept_choice(&mut game, Some(0));
    assert_eq!(game.public.players[0].pastures[0].quantity, 2);
    assert_eq!(game.public.players[0].supply.grain, 2);

    game.public.round = 5;
    game.public.returning_home = Default::default();
    game.public.players[0].pastures[0].quantity = 4;
    game.public.players[0].pet = Some(Animal::Sheep);
    accept_choice(&mut game, None);
    assert_eq!(game.public.players[0].pastures[0].quantity, 4);
    assert_eq!(
        game.public.players[0].supply.grain, 2,
        "no birth means no grain payment"
    );
}

#[test]
fn a084_does_not_fire_without_grain_even_when_animal_capacity_is_available() {
    let mut game = a084_game(3);
    house_animals(&mut game, Animal::Cattle, 2);
    accept_choice(&mut game, None);
    assert_eq!(game.public.players[0].pastures[0].quantity, 2);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

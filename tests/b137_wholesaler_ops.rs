//! Integration tests for B137 卸売業者 (Wholesaler) card-stack ops.

use agricola_re_ai::b137_wholesaler_ops::{
    b137_has_token, on_after_worker_space_b137, on_play_b137, remaining_b137_tokens,
};
use agricola_re_ai::card_stack::CardStackToken;
use agricola_re_ai::engine::AnimalPlan;
use agricola_re_ai::model::{Animal, Config, Game, Good, Space, Tile};

fn new_test_game() -> Game {
    Game::new(Config {
        players: 2,
        seed: 42,
        ..Config::default()
    })
}

#[test]
fn b137_grants_each_matching_token_once_in_any_order_and_cleans_up() {
    let mut game = new_test_game();
    // Give player 0 an unoccupied stable so both Boar (pet) and Cattle (stable)
    // can be accommodated through the normal animal plan.
    game.public.players[0].farm[2].tile = Tile::Empty;
    game.public.players[0].farm[2].stable = true;

    let placed = on_play_b137(&mut game, 0).expect("on_play_b137");
    assert_eq!(placed, 4);
    assert_eq!(remaining_b137_tokens(&game, 0), 4);

    // Western Quarry is not B137's stone space; Eastern Quarry is.
    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::WesternQuarry, None).expect("west"),
        None
    );
    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::Forest, None).expect("forest"),
        None
    );
    assert_eq!(remaining_b137_tokens(&game, 0), 4);

    // Take in arbitrary order: Stone (EasternQuarry), Boar (PigMarket),
    // Vegetable, Cattle.
    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::EasternQuarry, None).expect("stone"),
        Some(CardStackToken::Good(Good::Stone))
    );
    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::EasternQuarry, None).expect("stone 2"),
        None
    );
    assert!(!b137_has_token(
        &game,
        0,
        &CardStackToken::Good(Good::Stone)
    ));

    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::PigMarket, None).expect("boar"),
        Some(CardStackToken::Animal(Animal::Boar))
    );
    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::VegetableSeeds, None).expect("veg"),
        Some(CardStackToken::Good(Good::Vegetable))
    );
    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::CattleMarket, None).expect("cattle"),
        Some(CardStackToken::Animal(Animal::Cattle))
    );

    let p0 = &game.public.players[0];
    assert_eq!(p0.supply.stone, 1);
    assert_eq!(p0.supply.vegetable, 1);
    assert_eq!(p0.animal_count(Animal::Boar), 1);
    assert_eq!(p0.animal_count(Animal::Cattle), 1);
    assert_eq!(remaining_b137_tokens(&game, 0), 0);
    assert!(game.public.card_stacks.is_empty());
}

#[test]
fn b137_animal_overflow_can_return_to_the_general_supply() {
    let mut game = new_test_game();
    on_play_b137(&mut game, 0).expect("on_play_b137");
    // Occupy the pet slot and leave no stables/pastures. Returning the gained
    // boar is a legal animal resolution, not a reason to keep the token hostage.
    game.public.players[0].pet = Some(Animal::Sheep);

    assert_eq!(
        on_after_worker_space_b137(&mut game, 0, Space::PigMarket, None).expect("return boar"),
        Some(CardStackToken::Animal(Animal::Boar))
    );
    assert!(!b137_has_token(
        &game,
        0,
        &CardStackToken::Animal(Animal::Boar)
    ));
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
    assert_eq!(remaining_b137_tokens(&game, 0), 3);
}

#[test]
fn b137_invalid_animal_plan_preserves_the_card_stack() {
    let mut game = new_test_game();
    on_play_b137(&mut game, 0).expect("on_play_b137");
    let wrong_species = AnimalPlan::discard_all(Animal::Cattle, 1);

    let err = on_after_worker_space_b137(
        &mut game,
        0,
        Space::PigMarket,
        Some(&wrong_species),
    );
    assert!(err.is_err());
    assert!(b137_has_token(
        &game,
        0,
        &CardStackToken::Animal(Animal::Boar)
    ));
    assert_eq!(remaining_b137_tokens(&game, 0), 4);
}

#[test]
fn b137_isolates_players_and_preserves_state_hash() {
    let mut game = new_test_game();
    game.public.players[0].played_cards.push("B137".to_string());
    let v5_before = game.state_hash();
    let int_before = game.integrity_hash();

    on_play_b137(&mut game, 0).expect("on_play_b137");
    assert_eq!(game.state_hash(), v5_before);
    assert_ne!(game.integrity_hash(), int_before);
    assert_eq!(
        on_after_worker_space_b137(&mut game, 1, Space::VegetableSeeds, None).expect("p1"),
        None
    );
    assert_eq!(remaining_b137_tokens(&game, 0), 4);
    assert!(on_play_b137(&mut game, 2).is_err());
    let encoded = serde_json::to_string(&game.public).expect("serialize public");
    let decoded: agricola_re_ai::model::PublicState =
        serde_json::from_str(&encoded).expect("deserialize public");
    assert_eq!(decoded.card_stacks, game.public.card_stacks);
}

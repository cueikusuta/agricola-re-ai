//! Tests for B083 泥溜り (Muddy Puddles) through the real engine paths.
//!
//! Card text (2016 Lookout / BGA wiki ledger):
//! "このカードの上に、猪1、食料1、牛1、食料1、羊1を(下から上に順番に)積む。
//! いつでもレンガ1を払って一番上の品物を取れる。"
//! On play: stack boar, food, cattle, food, sheep (bottom to top) on this
//! card. At any time: pay 1 clay and take the top item.
//! Spec: data/bga-card-specs/B083.json
//! Contract cases: data/bga-card-tests/B083.json
//!   (B083-take-sheep, B083-take-food-then-cattle)
//!
//! Semantics: the printed rule says "一番上の品物" (the top item), so this
//! implementation consumes the stack LIFO — the top is the sheep (stacked
//! last). The contract's "take-food-then-cattle" case expects food then
//! cattle from a fresh full stack, which is only consistent with
//! free-choice taking; that tension is flagged in src/cards/band_b.rs and
//! below, and implemented here per the rule text.

use agricola_re_ai::card_stack::{get_or_create_stack, get_stack, CardStackMode, CardStackToken};
use agricola_re_ai::cards::{verified_band_b_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, Pasture, Space};

fn b083_definition() -> agricola_re_ai::cards::CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|c| c.id == "B083")
        .expect("B083 must be defined in verified_band_b_cards")
}

fn set_with_b083() -> CardSet {
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.push(b083_definition());
    set
}

/// Player 0 has played B083; its stack holds boar, food, cattle, food, sheep
/// bottom to top (sheep on top); an empty sheep pasture exists; clay is 0.
fn b083_fixture() -> Game {
    let config = Config {
        players: 2,
        seed: 5,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set_with_b083()).unwrap();
    game.public.players[0].played_cards.push("B083".to_string());
    let stack = get_or_create_stack(
        &mut game.public.card_stacks,
        0,
        "B083",
        CardStackMode::Stack,
    );
    stack
        .push_batch(vec![
            CardStackToken::Animal(Animal::Boar),
            CardStackToken::Good(Good::Food),
            CardStackToken::Animal(Animal::Cattle),
            CardStackToken::Good(Good::Food),
            CardStackToken::Animal(Animal::Sheep),
        ])
        .unwrap();
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![],
        animal: Some(Animal::Sheep),
        quantity: 0,
    });
    game
}

fn keep_taken_token(game: &mut Game, player: usize, card_id: &str) {
    let token = game
        .take_from_card_stack(player, card_id)
        .expect("take from a non-empty stack with clay must succeed");
    match token {
        CardStackToken::Good(good) => {
            game.public.players[player].supply.gain(good, 1);
        }
        CardStackToken::Animal(animal) => {
            let p = &mut game.public.players[player];
            match p
                .pastures
                .iter_mut()
                .find(|past| past.animal == Some(animal))
            {
                Some(pasture) => pasture.quantity += 1,
                None => {
                    let id = p.pastures.iter().map(|past| past.id).max().unwrap_or(0) + 1;
                    p.pastures.push(Pasture {
                        id,
                        cells: vec![],
                        animal: Some(animal),
                        quantity: 1,
                    });
                }
            }
        }
        CardStackToken::Marker => {}
    }
}

/// Contract case B083-take-sheep: pay 1 clay, take the top item.
/// Top = sheep (stacked last): sheep +1, clay -1, stack 4. Matches the
/// contract exactly.
#[test]
fn b083_take_sheep() {
    let mut game = b083_fixture();
    game.public.players[0].supply.clay = 1;

    keep_taken_token(&mut game, 0, "B083");

    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    let stack = get_stack(&game.public.card_stacks, 0, "B083").unwrap();
    assert_eq!(stack.len(), 4);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Food));
}

/// Two consecutive takes consume the stack top-to-bottom: sheep, then food
/// (clay -2, stack 3). Strict LIFO per the printed rule.
///
/// NOTE: the contract case "B083-take-food-then-cattle" expects food then
/// cattle from a fresh full stack, which cannot come off a LIFO stack whose
/// top is the sheep. It is consistent only with free-choice taking. The rule
/// text ("一番上の品物を取れる") is authoritative here; the contract tension
/// is flagged for review rather than silently resolved either way.
#[test]
fn b083_take_two_items_lifo_order() {
    let mut game = b083_fixture();
    game.public.players[0].supply.clay = 2;

    let first = game.take_from_card_stack(0, "B083").unwrap();
    assert_eq!(first, CardStackToken::Animal(Animal::Sheep));
    let second = game.take_from_card_stack(0, "B083").unwrap();
    assert_eq!(second, CardStackToken::Good(Good::Food));

    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[0].supply.food, 0);
    let stack = get_stack(&game.public.card_stacks, 0, "B083").unwrap();
    assert_eq!(stack.len(), 3);
    assert_eq!(
        stack.peek().unwrap(),
        &CardStackToken::Animal(Animal::Cattle)
    );
}

/// Taking requires clay: with clay 0 the take is rejected and the stack is
/// untouched.
#[test]
fn b083_take_requires_clay() {
    let mut game = b083_fixture();
    // clay stays 0

    let err = game.take_from_card_stack(0, "B083").unwrap_err();
    assert!(err.contains("no clay"));
    let stack = get_stack(&game.public.card_stacks, 0, "B083").unwrap();
    assert_eq!(stack.len(), 5);
}

/// Taking an empty stack is rejected.
#[test]
fn b083_take_empty_stack() {
    let mut game = b083_fixture();
    game.public.players[0].supply.clay = 1;
    let stack = get_or_create_stack(
        &mut game.public.card_stacks,
        0,
        "B083",
        CardStackMode::Stack,
    );
    stack.clear();

    let err = game.take_from_card_stack(0, "B083").unwrap_err();
    assert!(err.contains("is empty"));
}

/// Taking from a card the player has not played is rejected.
#[test]
fn b083_take_unplayed_card() {
    let mut game = b083_fixture();
    game.public.players[0].supply.clay = 1;
    game.public.players[0].played_cards.retain(|c| c != "B083");

    let err = game.take_from_card_stack(0, "B083").unwrap_err();
    assert!(err.contains("has not played"));
}

/// Playing B083 through the engine loads its stack onto the card.
#[test]
fn b083_play_creates_stack() {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set_with_b083()).unwrap();
    game.public.players[0].supply.clay = 2;
    game.cards.hands[0].push("B083".to_string());

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B083".to_string(),
        },
    })
    .unwrap();

    assert!(game.public.players[0]
        .played_cards
        .contains(&"B083".to_string()));
    let stack = get_stack(&game.public.card_stacks, 0, "B083").unwrap();
    assert_eq!(stack.len(), 5);
    assert_eq!(
        stack.items_bottom_to_top(),
        &[
            CardStackToken::Animal(Animal::Boar),
            CardStackToken::Good(Good::Food),
            CardStackToken::Animal(Animal::Cattle),
            CardStackToken::Good(Good::Food),
            CardStackToken::Animal(Animal::Sheep),
        ]
    );
    // clay 2 paid for the card
    assert_eq!(game.public.players[0].supply.clay, 0);
}

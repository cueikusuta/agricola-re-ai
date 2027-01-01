//! Tests for D126 畑の耕作者 (Field Cultivator) through the real engine paths.
//!
//! Printed effect, paraphrased from the ledger's `card_text` transcription
//! and the spec summary in `data/bga-card-specs/D126.json`: on play, stack
//! seven goods on the card — wood, brick, reed, stone, reed, brick, wood from
//! bottom to top — and each time the owner harvests from a field tile, take
//! the top good of the stack.
//! Contract cases: data/bga-card-tests/D126.json
//! (D126-on-play-stack-goods, D126-harvest-field-take-good,
//!  D126-harvest-order, D126-harvest-no-growing-field, D126-stack-exhausted).
//!
//! Semantics: the printed "top item" is the top of THIS stack, so consumption
//! is strict LIFO — the last stacked good (wood) is taken first. The printed
//! sequence is palindromic, so the consumption order (wood, clay, reed,
//! stone, reed, clay, wood) holds under either stacking-direction reading.
//! A field harvest is the field phase of the official harvest (growing crop
//! on a field tile); card-driven harvest rewards never take from the stack.

use crate::card_stack::{get_stack, CardStackMode, CardStackToken};
use crate::cards::{
    verified_band_d_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Crop, Game, Good, Space, Tile};
use std::collections::BTreeSet;

fn d126_definition() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D126")
        .expect("D126 must be defined in verified_band_d_cards")
}

fn set_with_d126() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.push(d126_definition());
    set
}

/// Seat 0 holds D126 as its 7th occupation (the dealt hand shape is exactly
/// 7 occupations + 7 minor improvements per seat).
fn game_with_d126() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_d126();
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "D126")
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(
        occupations.len() >= 13 && minors.len() >= 14,
        "basic set must deal 2x7 occupations and 2x7 minors"
    );
    let hands = vec![
        [
            vec!["D126".to_owned()],
            occupations[..6].to_vec(),
            minors[..7].to_vec(),
        ]
        .concat(),
        [occupations[7..14].to_vec(), minors[7..14].to_vec()].concat(),
    ];
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("game setup with D126 in seat 0's hand")
}

fn play_d126(game: &mut Game) {
    assert_eq!(game.public.active_player, 0, "seat 0 must start");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D126".to_owned(),
        },
    })
    .expect("D126 has no cost and plays through the Lessons route");
}

fn day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

fn stack_of(game: &Game, player: usize) -> Option<&crate::card_stack::CardStack> {
    get_stack(&game.public.card_stacks, player, "D126")
}

/// Arm a harvest round: advance to `round` with the real `start_round` path,
/// leave seat 0 one worker short of the quota so a single DayLaborer
/// placement commits the whole harvest (field phase + feeding), and fund
/// both seats for the feeding phase.
fn arm_harvest_round(game: &mut Game, round: u8) {
    while game.public.round < round {
        game.start_round().expect("advance round");
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
}

/// One growing field for seat 0 at the given farm cell.
fn growing_field(game: &mut Game, cell: usize, crop: Crop, remaining: u8) {
    game.public.players[0].farm[cell].tile = Tile::Field {
        crop: Some(crop),
        remaining,
    };
}

/// D126-on-play-stack-goods: playing D126 registers exactly the seven printed
/// goods on the card as an ordered LIFO stack (bottom-to-top wood, clay, reed,
/// stone, reed, clay, wood — wood on top).
#[test]
fn d126_on_play_creates_seven_good_lifo_stack() {
    let mut game = game_with_d126();
    assert!(
        stack_of(&game, 0).is_none(),
        "no stack may exist before the card is played"
    );

    play_d126(&mut game);

    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D126"));
    let stack = stack_of(&game, 0).expect("playing D126 must register its stack");
    assert_eq!(stack.mode(), CardStackMode::Stack);
    assert_eq!(stack.len(), 7);
    assert_eq!(
        stack.items_bottom_to_top(),
        &[
            CardStackToken::Good(Good::Wood),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Stone),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Wood),
        ]
    );
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Wood));
    // The other seat never gets the owner's stack.
    assert!(stack_of(&game, 1).is_none());
    game.validate()
        .expect("a fresh stack keeps the state valid");
}

/// The card must stay exactly as declared (occupation, no cost, 0 points,
/// one CardStackLoad effect carrying the seven goods) so the registry and
/// the card spec stay in agreement.
#[test]
fn d126_definition_matches_the_declared_shape() {
    let card = d126_definition();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(matches!(
        card.effects.as_slice(),
        [crate::cards::CardEffect::CardStackLoad { tokens }] if tokens.len() == 7
    ));
}

/// D126-harvest-field-take-good: one growing field harvests its ordinary crop
/// AND takes the top good (wood) from the card; the other seat gains neither.
#[test]
fn d126_harvest_field_takes_top_good() {
    let mut game = game_with_d126();
    play_d126(&mut game);
    arm_harvest_round(&mut game, 4);
    growing_field(&mut game, 1, Crop::Grain, 2);
    let other_grain = game.public.players[1].supply.grain;

    game.apply(day_laborer()).expect("harvest completes");

    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "ordinary field yield"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "top stack good (wood)"
    );
    assert_eq!(
        game.public.players[0].supply.clay, 0,
        "next stack item stays put"
    );
    assert_eq!(game.public.players[1].supply.grain, other_grain);
    let stack = stack_of(&game, 0).expect("six goods remain");
    assert_eq!(stack.len(), 6);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Clay));
    assert!(!game.has_pending());
}

/// D126-harvest-order: three growing fields in one field phase take the top
/// three goods in farm iteration order (wood, clay, reed) on top of the
/// ordinary yields (grain 2 + vegetable 1).
#[test]
fn d126_harvest_consumes_stack_top_to_bottom_in_order() {
    let mut game = game_with_d126();
    play_d126(&mut game);
    arm_harvest_round(&mut game, 4);
    growing_field(&mut game, 1, Crop::Grain, 2);
    growing_field(&mut game, 2, Crop::Grain, 2);
    growing_field(&mut game, 3, Crop::Vegetable, 2);

    game.apply(day_laborer()).expect("harvest completes");

    assert_eq!(game.public.players[0].supply.grain, 2, "two grain fields");
    assert_eq!(
        game.public.players[0].supply.vegetable, 1,
        "one vegetable field"
    );
    assert_eq!(game.public.players[0].supply.wood, 1, "first stack item");
    assert_eq!(game.public.players[0].supply.clay, 1, "second stack item");
    assert_eq!(game.public.players[0].supply.reed, 1, "third stack item");
    assert_eq!(
        game.public.players[0].supply.stone, 0,
        "fourth item untouched"
    );
    let stack = stack_of(&game, 0).expect("four goods remain");
    assert_eq!(stack.len(), 4);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Stone));
}

/// No growing field means no field-tile harvest: the stack stays untouched
/// even though the harvest phase itself runs.
#[test]
fn d126_harvest_without_growing_fields_takes_nothing() {
    let mut game = game_with_d126();
    play_d126(&mut game);
    arm_harvest_round(&mut game, 4);
    // Fallow fields only: a tile with a crop but remaining 0 is invalid state,
    // so the empty fields carry no crop at all.
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(stack_of(&game, 0).is_some());

    game.apply(day_laborer()).expect("harvest completes");

    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.wood, 0);
    let stack = stack_of(&game, 0).expect("the full stack must remain");
    assert_eq!(stack.len(), 7);
    game.validate().expect("the untouched stack is valid state");
}

/// Exhaustion across two harvest rounds: four fields in round 4 take the top
/// four goods (wood, clay, reed, stone); the same fields in round 7 take the
/// remaining three (reed, clay, wood). The fully consumed stack is removed
/// from the registry (an empty entry has no legitimate history), the state
/// stays valid, and the round-9 harvest yields only ordinary crops.
#[test]
fn d126_stack_exhaustion_removes_entry_and_grants_nothing() {
    let mut game = game_with_d126();
    play_d126(&mut game);

    arm_harvest_round(&mut game, 4);
    for cell in 1..=4 {
        growing_field(&mut game, cell, Crop::Grain, 3);
    }
    game.apply(day_laborer())
        .expect("round-4 harvest completes");
    assert_eq!(game.public.players[0].supply.grain, 4, "four field yields");
    assert_eq!(game.public.players[0].supply.wood, 1, "first stack item");
    assert_eq!(game.public.players[0].supply.clay, 1, "second stack item");
    assert_eq!(game.public.players[0].supply.reed, 1, "third stack item");
    assert_eq!(game.public.players[0].supply.stone, 1, "fourth stack item");
    let stack = stack_of(&game, 0).expect("three goods remain");
    assert_eq!(stack.len(), 3);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Reed));

    arm_harvest_round(&mut game, 7);
    game.apply(day_laborer())
        .expect("round-7 harvest completes");
    assert_eq!(
        game.public.players[0].supply.grain, 8,
        "8 field yields total"
    );
    assert_eq!(game.public.players[0].supply.wood, 2, "stack items 1 and 7");
    assert_eq!(game.public.players[0].supply.clay, 2, "stack items 2 and 6");
    assert_eq!(game.public.players[0].supply.reed, 2, "stack items 3 and 5");
    assert_eq!(game.public.players[0].supply.stone, 1, "stack item 4");
    assert!(
        stack_of(&game, 0).is_none(),
        "a fully consumed stack is removed from the registry"
    );
    game.validate()
        .expect("an exhausted stack leaves valid state");

    arm_harvest_round(&mut game, 9);
    game.apply(day_laborer())
        .expect("round-9 harvest completes");
    assert_eq!(
        game.public.players[0].supply.grain, 12,
        "12 field yields total"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 2,
        "no further stack goods"
    );
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.reed, 2);
    assert_eq!(game.public.players[0].supply.stone, 1);
    assert!(stack_of(&game, 0).is_none());
    game.validate().expect("state stays valid after exhaustion");
}

/// A legal plow target for `player`: an empty, stable-free cell that touches an
/// existing field once the seat has one (the Farmland adjacency rule).
fn plow_target(game: &Game, player: usize) -> Option<usize> {
    let farm = &game.public.players[player].farm;
    let has_fields = farm.iter().any(|c| matches!(c.tile, Tile::Field { .. }));
    (0..farm.len()).find(|&i| {
        matches!(farm[i].tile, Tile::Empty)
            && !farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(farm[j].tile, Tile::Field { .. })))
    })
}

/// Finish the current round through real `apply` calls: both seats place
/// their whole work quota on spaces that grant nothing but food (or nothing
/// at all): a spare free occupation via Lessons, a spare plow via Farmland,
/// DayLaborer, Fishing. Four distinct spaces per round cover both seats'
/// quotas, keep the building-resource/crop assertions exact, and leave the
/// game replay-reconstructible from the event log — the round end (and, on a
/// harvest round, the harvest itself) runs inside the last recorded event.
fn play_through_round(game: &mut Game) {
    let round = game.public.round;
    let mut guard = 0;
    while game.public.round == round && !game.public.finished {
        let player = game.public.active_player;
        let spare_occupation = game.cards.hands[player]
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .map(|c| {
                        c.kind == CardKind::Occupation
                            && c.cost.is_empty()
                            && !c
                                .effects
                                .iter()
                                .any(|e| matches!(e, CardEffect::Prerequisite { .. }))
                    })
                    .unwrap_or(false)
            })
            .cloned();
        let (space, detail) = match spare_occupation {
            Some(card_id) if !game.public.used.contains(&Space::Lessons) => {
                (Space::Lessons, Detail::PlayOccupation { card_id })
            }
            _ => match plow_target(game, player) {
                Some(cell) if !game.public.used.contains(&Space::Farmland) => {
                    (Space::Farmland, Detail::Plow { cell })
                }
                _ if !game.public.used.contains(&Space::DayLaborer) => {
                    (Space::DayLaborer, Detail::None)
                }
                _ => (Space::Fishing, Detail::None),
            },
        };
        game.apply(Action { space, detail }).unwrap_or_else(|e| {
            panic!("worker placement failed: {e} (round {round}, player {player}, space {space:?})")
        });
        guard += 1;
        assert!(guard <= 8, "a round must end within the work quotas");
    }
}

/// The played stack survives save/load with integrity intact, and the logged
/// replay reconstructs both the take and the remaining order, so a resumed
/// game continues exactly where the harvest left it.
#[test]
fn d126_stack_survives_save_load_with_integrity() {
    let mut game = game_with_d126();
    play_d126(&mut game);

    // Four full rounds driven entirely through recorded `apply` calls: the
    // round-4 harvest runs inside the last recorded work event, so the event
    // log stays exactly replay-reconstructible (the load path enforces this
    // — any unlogged state mutation before an event would break it).
    for _ in 0..4 {
        play_through_round(&mut game);
    }
    assert_eq!(game.public.round, 5, "four full rounds open round 5");

    let before = game.public.card_stacks.clone();
    let integrity = game.integrity_hash();
    let state_hash = game.state_hash();
    let json = game.save_json().expect("save");
    let loaded = Game::load_json(&json).expect("load");

    assert_eq!(loaded.public.card_stacks, before);
    assert_eq!(loaded.state_hash(), state_hash);
    assert_eq!(loaded.integrity_hash(), integrity);
    let stack =
        get_stack(&loaded.public.card_stacks, 0, "D126").expect("the full stack survives load");
    assert_eq!(stack.len(), 7);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Wood));

    // One more harvest after the load takes the top good, so the resumed game
    // keeps consuming the exact remaining order.
    let mut game = loaded;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    arm_harvest_round(&mut game, 9);
    growing_field(&mut game, 1, Crop::Grain, 2);
    game.apply(day_laborer()).expect("harvest completes");
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "top stack good taken after load"
    );
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "ordinary field yield"
    );
    let stack = stack_of(&game, 0).expect("six goods remain");
    assert_eq!(stack.len(), 6);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Clay));
}

#[test]
fn d126_real_saved_stack_must_match_logged_replay() {
    let mut game = game_with_d126();
    play_d126(&mut game);
    let stack = stack_of(&game, 0).expect("real occupation play creates the stack");
    assert_eq!(stack.len(), 7);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Wood));
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    let stack = crate::card_stack::get_stack_mut(&mut forged.public.card_stacks, 0, "D126")
        .expect("played stack");
    assert_eq!(stack.pop().unwrap(), CardStackToken::Good(Good::Wood));
    stack.push(CardStackToken::Good(Good::Stone)).unwrap();
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved D126 stack"), "{error}");
}

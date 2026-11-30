//! Chapter 6: sowing / field effects (B090, B091, A091, B017).
//!
//! The tests drive the real engine path (`Game::apply`) so a handler that
//! merely returns Ok() without plowing/paying fails here. Both optional
//! paid-plow declines live in the crate-internal `card_events` tests, where
//! the pause path (`apply_with_plans`) is reachable.

use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space, Tile};

/// One filler card per missing occupation/minor slot; no effects.
fn filler(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("FILL_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    }
}

/// Build a valid set from `cards` plus fillers (7 occupations + 7 minors
/// per player, the 2016 two-player minimum generalized to `players`).
fn set_with(cards: Vec<CardDefinition>, players: usize) -> CardSet {
    let mut definitions = cards;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let have = definitions.iter().filter(|c| c.kind == kind).count();
        for i in have..7 * players {
            definitions.push(filler(kind, i));
        }
    }
    let set = CardSet { definitions };
    set.validate(players).expect("test card set must validate");
    set
}

fn game_with(cards: Vec<CardDefinition>, players: usize, seed: u64) -> Game {
    Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        set_with(cards, players),
    )
    .expect("game creation must succeed")
}

/// Move a dealt/undealt card instance into the player's played area, as a
/// real play would. The engine validates that an instance lives in exactly
/// one zone, so it must be removed from its old zone.
fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
}

fn field_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

fn band_card(band: fn() -> Vec<CardDefinition>, id: &str) -> CardDefinition {
    band()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id} definition"))
}

/// All five cards must be reachable through the default registry (the
/// built-in pool used by the app), not just through their band function.
#[test]
fn sow_field_cards_are_reachable_via_default_registry() {
    let registry = agricola_re_ai::registry::build_default_registry().expect("registry builds");
    for id in ["B090", "B091", "A091", "B017"] {
        let card_id = registry
            .card_id(id)
            .unwrap_or_else(|| panic!("{id} must have a CardId"));
        let card = registry
            .get(card_id)
            .unwrap_or_else(|| panic!("{id} must be retrievable"));
        assert_eq!(card.external_id, id, "round-trip external id for {id}");
    }
}

/// B091 鋤手助手: mandatory extra plow after Day Laborer.
#[test]
fn b091_day_laborer_plows_one_extra_field() {
    let card = band_card(agricola_re_ai::cards::verified_band_b_cards, "B091");
    let mut game = game_with(vec![card], 2, 11);
    game.public.active_player = 0;
    move_to_played(&mut game, 0, "B091");
    let food_before = game.public.players[0].supply.food;

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("Day Laborer must succeed");

    assert_eq!(field_count(&game, 0), 1, "B091 must plow one field");
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 2,
        "Day Laborer still pays its printed 2 food"
    );
}

/// B090 組合の鋤手: extra plow after Cultivation only while Grain Seeds was
/// used this round (spec condition).
#[test]
fn b090_cultivation_extra_field_requires_grain_seeds_used() {
    let card = band_card(agricola_re_ai::cards::verified_band_b_cards, "B090");

    let cultivate = |used_grain_seeds: bool| {
        let mut game = game_with(vec![card.clone()], 2, 12);
        game.public.active_player = 0;
        // Cultivation is a round-4+ action space; reveal its round card.
        game.public.round = 4;
        game.public.revealed.push(RoundCard::Cultivation);
        move_to_played(&mut game, 0, "B090");
        if used_grain_seeds {
            game.public.used.insert(Space::GrainSeeds);
        }
        let cell = (0..game.public.players[0].farm.len())
            .find(|&i| matches!(game.public.players[0].farm[i].tile, Tile::Empty))
            .expect("starting farm must have an empty cell");
        game.apply(Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(cell),
                plantings: vec![],
            },
        })
        .expect("Cultivation must succeed");
        field_count(&game, 0)
    };

    assert_eq!(
        cultivate(true),
        2,
        "Grain Seeds occupied: Cultivation + 1 extra field"
    );
    assert_eq!(
        cultivate(false),
        1,
        "without Grain Seeds only Cultivation's own field is plowed"
    );
}

/// A091 焼畑農家: after Forest, accept 3 food -> 1 field.
#[test]
fn a091_forest_pays_three_food_for_one_field() {
    let card = band_card(agricola_re_ai::cards::verified_band_a_cards, "A091");
    let mut game = game_with(vec![card], 2, 13);
    game.public.active_player = 0;
    move_to_played(&mut game, 0, "A091");
    game.public.players[0].supply.food = 3;

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest with A091 must resolve");

    assert_eq!(
        game.public.players[0].supply.food, 0,
        "accepting the paid plow must spend exactly 3 food"
    );
    assert_eq!(field_count(&game, 0), 1, "A091 must plow one field");
}

/// B017 森林鋤: pay 2 wood -> 1 field, and the wood returns to Forest.
#[test]
fn b017_forest_pays_two_wood_returned_to_the_space() {
    let card = band_card(agricola_re_ai::cards::verified_band_b_cards, "B017");
    let mut game = game_with(vec![card], 2, 15);
    game.public.active_player = 0;
    move_to_played(&mut game, 0, "B017");
    game.public.players[0].supply.wood = 0;

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest with B017 must resolve");

    assert_eq!(field_count(&game, 0), 1, "B017 must plow one field");
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "Forest gives 3 wood, then 2 are paid"
    );
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0),
        2,
        "the 2 paid wood stay on Forest's accumulation"
    );
}

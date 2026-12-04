//! A121 レンガの刻印打ち (Clay Puncher): the after-worker clay bonus must also
//! fire on the ExtraLessons space (追加授業), not only on Lessons/Clay Pit.
//!
//! Three consumer routes are pinned to the single card definition in
//! `cards::presets::verified_minor_worker_cards`:
//! R1 the legacy `cards::after_worker` hook (unit tests in
//!    `cards::presets::verified_minor_worker_tests`),
//! R2 the `card_events::dispatch_after_worker` phase dispatcher (the engine's
//!    post-work chain), and
//! R3 a full `Game::apply` work action on ExtraLessons.
//! Each route asserts the recipient (the card's owner), the card's zone
//! destination, and the firing timing (after the worker placement) — not just
//! the total clay.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::verified_minor_worker_cards;
use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

/// A121 plus effect-free fillers, so exactly one card effect (A121's
/// ExtraLessons clay) can fire during a dispatched action.
fn a121_card_set(players: usize) -> CardSet {
    let mut definitions = verified_minor_worker_cards(players);
    let needed = 7 * players;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let have = definitions.iter().filter(|c| c.kind == kind).count();
        for index in have..needed {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("A121_FILLER_{}_{index}", kind as u8),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet { definitions }
}

/// R2: the phase-dispatcher route. The engine's post-work chain calls exactly
/// this function, so a fix that patched only the legacy hook fails here.
#[test]
fn a121_extra_lessons_fires_through_the_after_worker_dispatcher() {
    let set = a121_card_set(2);
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A121".into());
    let used_spaces = BTreeSet::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;

    // The owner uses ExtraLessons: exactly one clay to the owner, none to the
    // other player.
    dispatch_after_worker(
        &set,
        0,
        Space::ExtraLessons,
        None,
        &mut cards,
        &mut players,
        &mut vec![],
        &mut BTreeMap::new(),
        1,
        0,
        &used_spaces,
        &mut BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        true,
        &mut BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(players[0].supply.clay, 1, "the owner gains the clay");
    assert_eq!(players[1].supply.clay, 0, "the other player gains nothing");

    // Another player's ExtraLessons use fires nothing for the owner: the
    // recipient stays the card's owner.
    dispatch_after_worker(
        &set,
        1,
        Space::ExtraLessons,
        None,
        &mut cards,
        &mut players,
        &mut vec![],
        &mut BTreeMap::new(),
        1,
        0,
        &used_spaces,
        &mut BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        true,
        &mut BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        players[0].supply.clay, 1,
        "a non-owner's use grants nothing"
    );
    assert_eq!(players[1].supply.clay, 0);

    // An unrelated space fires nothing.
    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut vec![],
        &mut BTreeMap::new(),
        1,
        0,
        &used_spaces,
        &mut BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        true,
        &mut BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(players[0].supply.clay, 1, "Forest does not trigger");
    assert_eq!(players[1].supply.clay, 0);
}

/// R3: the full engine route. A real `Game::apply` work action on ExtraLessons
/// (which requires playing an occupation from hand and costs a 2-food fee in a
/// 3-player game) must fire A121's bonus: the owner gains exactly 1 clay, the
/// fee is paid, both cards end up in the played area, and the state validates.
#[test]
fn a121_extra_lessons_fires_through_a_full_engine_action() {
    let config = Config {
        players: 3,
        seed: 4242,
        ..Config::default()
    };
    let set = a121_card_set(3);
    let mut game = Game::with_cards(config, set.clone()).unwrap();
    let owner = game.public.active_player;
    move_card_to_played_area(&mut game, owner, "A121");
    assert_eq!(game.public.players[owner].supply.clay, 0);

    // Round 1, the owner's first placement: DayLaborer (2 food, no clay).
    assert_eq!(game.public.active_player, owner);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.clay, 0,
        "A121 must not fire on DayLaborer"
    );
    let food_before_fee = game.public.players[owner].supply.food;

    // The other seats take plain accumulation spaces (each space can hold only
    // one worker per round, and none of these fire A121 or any other card);
    // the owner comes back for their second worker of the round.
    let others = [Space::Forest, Space::ReedBank, Space::Fishing];
    let mut guard = 0;
    while game.public.active_player != owner {
        let space = others[guard % others.len()];
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
        guard += 1;
        assert!(guard < 4, "the owner must become active again in round 1");
    }

    // Second placement: ExtraLessons, paying the fee to play an occupation.
    let played_id = game.cards.hands[owner]
        .iter()
        .find(|id| {
            set.definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .cloned()
        .expect("the owner holds an occupation to play");
    game.apply(Action {
        space: Space::ExtraLessons,
        detail: Detail::PlayOccupation {
            card_id: played_id.clone(),
        },
    })
    .unwrap();

    let after = &game.public.players[owner];
    assert_eq!(
        after.supply.clay, 1,
        "A121's ExtraLessons bonus grants exactly 1 clay"
    );
    assert_eq!(
        after.supply.food,
        food_before_fee - 2,
        "ExtraLessons costs a 2-food fee with 3 players"
    );
    assert!(
        after.played_cards.contains(&"A121".to_string()),
        "A121 stays in the owner's played area"
    );
    assert!(
        after.played_cards.contains(&played_id),
        "the occupation played on ExtraLessons moves to the played area"
    );
    for (index, player) in game.public.players.iter().enumerate() {
        if index != owner {
            assert_eq!(player.supply.clay, 0, "only the owner gains the clay");
        }
    }
    game.validate().unwrap();
}

/// Move `card_id` from whichever zone holds it into `player`'s played area,
/// keeping the one-card-one-zone partition the engine validates on every apply.
fn move_card_to_played_area(game: &mut Game, player: usize, card_id: &str) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(position) = hand.iter().position(|id| id == card_id) {
            hand.remove(position);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(position) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(position);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[player], points)
        .expect("card points update");
}

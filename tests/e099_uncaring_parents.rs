//! End-to-end tests for E099 無関心な親 (Uncaring Parents):
//! `AfterHarvestGainPointsIfHouse` — at the end of each harvest, if the owner
//! lives in a stone house, gain 1 bonus point (every harvest, permanent).
//!
//! The harvest-tail site is `EventKind::AfterHarvestComplete` during actual
//! harvest rounds (4, 7, 9, 11, 13, 14), the same 「各収穫の終わりに」 site as
//! A145 綱作り / C066 永遠のライ麦畑; the field-phase `EventKind::Harvest`
//! scan must never fire it (PR #385 review finding (a)).

use agricola_re_ai::card_events::dispatch_after_harvest_complete;
use agricola_re_ai::cards::{
    verified_band_e_cards, verified_basic_card_set, CardEffect, CardKind, CardSet,
};
use agricola_re_ai::evaluation::EvaluationPolicy;
use agricola_re_ai::model::House;
use agricola_re_ai::policy::{play_to_end, SimpleDetails};
use agricola_re_ai::registry::{build_default_registry, EventKind};
use agricola_re_ai::score::score;
use agricola_re_ai::{Config, Game};
use std::collections::{BTreeMap, BTreeSet};

fn e099_test_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("2p preset must build");
    let e099 = verified_band_e_cards()
        .into_iter()
        .find(|c| c.id == "E099")
        .expect("E099 must exist in verified_band_e_cards");
    set.definitions.push(e099);
    set
}

fn game_with_e099(seed: u64) -> Game {
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, e099_test_set()).expect("game with E099 must initialize")
}

fn own(game: &mut Game, player: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    game.public.players[player]
        .played_cards
        .push(card_id.to_owned());
}

/// Run the harvest-tail dispatch for `player` at the game's current round,
/// threading the game's live state the same way the engine's harvest step
/// does (src/harvest.rs calls dispatch_after_harvest_complete_with_accumulations
/// after each player's harvest completes).
fn dispatch_harvest_tail(game: &mut Game, player: usize) {
    let mut event_budget = 100u32;
    let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
    let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
    let mut pending = None;
    let used_spaces = BTreeSet::new();
    dispatch_after_harvest_complete(
        &game.card_set,
        player,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &card_use_limits,
        &mut pending,
        false, // c066_take_food_instead
    )
    .expect("harvest-tail dispatch must succeed");
}

#[test]
fn registry_registers_e099_on_after_harvest_complete_and_keeps_2p_preset_intact() {
    let registry = build_default_registry().expect("default registry must build");
    let harvest_tail_candidates = registry.event_candidates(EventKind::AfterHarvestComplete);
    let field_phase_candidates = registry.event_candidates(EventKind::Harvest);
    let round_start_candidates = registry.event_candidates(EventKind::RoundStart);

    let card_id = registry
        .card_id("E099")
        .unwrap_or_else(|| panic!("E099 must be registered in default registry"));
    assert!(
        harvest_tail_candidates.contains(&card_id),
        "E099 must register the EventKind::AfterHarvestComplete trigger"
    );
    assert!(
        !field_phase_candidates.contains(&card_id),
        "E099 must not register the field-phase EventKind::Harvest trigger"
    );
    assert!(
        !round_start_candidates.contains(&card_id),
        "E099 must not register EventKind::RoundStart trigger"
    );

    let set = e099_test_set();
    let e099 = set.definition("E099").expect("E099 in test set");
    assert_eq!(e099.kind, CardKind::Occupation);
    assert!(e099.cost.is_empty());
    assert_eq!(e099.points, 0);
    assert!(matches!(
        e099.effects.as_slice(),
        [CardEffect::AfterHarvestGainPointsIfHouse {
            house: House::Stone,
            points: 1,
        }]
    ));

    let preset = verified_basic_card_set(2).expect("2p preset must build");
    assert!(preset.definition("E099").is_none());
}

#[test]
fn e099_grants_one_bonus_point_per_harvest_tail_in_a_stone_house_only() {
    let mut game = game_with_e099(23);
    own(&mut game, 0, "E099");
    let score_before = score(&game.public.players[0]).total;

    // Wood house in a harvest round -> no bonus point.
    game.public.round = 4;
    dispatch_harvest_tail(&mut game, 0);
    assert_eq!(
        game.public.players[0].bonus_points, 0,
        "E099 must not fire in a wood house"
    );

    // Stone house in a non-harvest round -> no bonus point.
    game.public.players[0].house = House::Stone;
    game.public.round = 5;
    dispatch_harvest_tail(&mut game, 0);
    assert_eq!(
        game.public.players[0].bonus_points, 0,
        "E099 must not fire outside harvest rounds (4, 7, 9, 11, 13, 14)"
    );

    // Stone house at each harvest tail -> +1 bonus point per harvest.
    for (round, expected) in [(4, 1), (7, 2), (9, 3)] {
        game.public.round = round;
        dispatch_harvest_tail(&mut game, 0);
        assert_eq!(
            game.public.players[0].bonus_points, expected,
            "E099 must grant +1 bonus point at harvest tail #{expected}"
        );
        assert_eq!(
            game.public.players[0].card_points, 0,
            "E099 must not mutate printed card_points"
        );
    }

    // Clay house after the renovation ladder passes stone -> no further gain.
    game.public.players[0].house = House::Clay;
    game.public.round = 11;
    dispatch_harvest_tail(&mut game, 0);
    assert_eq!(
        game.public.players[0].bonus_points, 3,
        "E099 must not fire in a clay house"
    );

    // The bonus points count at final scoring. score_before was taken with
    // the default Wood house (0 room VP), so restore Wood here: the room VP
    // delta is then 0 and the total delta is exactly E099's 3 bonus points.
    // (Restoring Stone instead would add 2 room VP per room and skew the
    // delta; the clay no-fire case is already asserted above.)
    game.public.players[0].house = House::Wood;
    let score_after = score(&game.public.players[0]).total;
    assert_eq!(score_after - score_before, 3);
}

#[test]
fn e099_fires_only_for_the_card_owner() {
    let mut game = game_with_e099(31);
    own(&mut game, 0, "E099");
    // Both players live in a stone house, but only seat 0 owns E099.
    game.public.players[0].house = House::Stone;
    game.public.players[1].house = House::Stone;

    game.public.round = 4;
    dispatch_harvest_tail(&mut game, 1);
    assert_eq!(
        game.public.players[1].bonus_points, 0,
        "E099 must not fire for a player who does not own the card"
    );

    dispatch_harvest_tail(&mut game, 0);
    assert_eq!(
        game.public.players[0].bonus_points, 1,
        "E099 must fire for its owner at the harvest tail"
    );
    assert!(game.pending.is_none());
}

#[test]
fn e099_full_game_replay_and_save_load_preserve_state_hash() {
    let config = Config {
        players: 2,
        seed: 59,
        additional_action_space_enabled: false,
    };
    let set = e099_test_set();
    let mut game = Game::with_cards(config.clone(), set.clone()).expect("init game");
    play_to_end(&mut game, &EvaluationPolicy, &SimpleDetails).expect("play to end");
    assert!(game.public.finished);
    assert_eq!(game.public.round, 14);
    game.validate().expect("final state must validate");

    let replay =
        Game::replay_with_cards(config, set, &game.log.events).expect("replay must succeed");
    assert_eq!(replay.state_hash(), game.state_hash());

    let saved = game.save_json().expect("save_json must succeed");
    let restored = Game::load_json(&saved).expect("load_json must succeed");
    assert_eq!(restored.state_hash(), game.state_hash());
}

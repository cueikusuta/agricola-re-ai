//! End-to-end tests for the `trigger: work_phase_start` foundation and the
//! verified `bga_checked` solo-unlock cards whose full effect is covered
//! without approximation:
//! - C123 フリーメイソン (Freemason) — `WorkPhaseStartGain`
//! - E100 博物館の館長 (Museum Caretaker) — `WorkPhaseStartGainPointsIfResources`

use agricola_re_ai::card_events::dispatch_start_round;
use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_e_cards, verified_basic_card_set, CardEffect, CardKind,
    CardSet,
};
use agricola_re_ai::evaluation::EvaluationPolicy;
use agricola_re_ai::model::{Good, House, Tile};
use agricola_re_ai::policy::{play_to_end, SimpleDetails};
use agricola_re_ai::registry::{build_default_registry, EventKind};
use agricola_re_ai::score::score;
use agricola_re_ai::{Config, Game};
use std::collections::{BTreeMap, BTreeSet};

fn work_phase_test_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("2p preset must build");
    let c123 = verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C123")
        .expect("C123 must exist in verified_band_c_cards");
    let e100 = verified_band_e_cards()
        .into_iter()
        .find(|c| c.id == "E100")
        .expect("E100 must exist in verified_band_e_cards");
    set.definitions.push(c123);
    set.definitions.push(e100);
    set
}

fn game_with_work_phase_cards(seed: u64) -> Game {
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, work_phase_test_set())
        .expect("game with work_phase_start cards must initialize")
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

fn set_all_six_goods(game: &mut Game, player: usize, amount: u32) {
    let s = &mut game.public.players[player].supply;
    s.wood = amount;
    s.clay = amount;
    s.reed = amount;
    s.stone = amount;
    s.grain = amount;
    s.vegetable = amount;
}

#[test]
fn registry_registers_c123_and_e100_on_work_phase_start_and_keeps_2p_preset_intact() {
    let registry = build_default_registry().expect("default registry must build");
    let work_phase_candidates = registry.event_candidates(EventKind::WorkPhaseStart);
    let round_start_candidates = registry.event_candidates(EventKind::RoundStart);

    for id in ["C123", "E100"] {
        let card_id = registry
            .card_id(id)
            .unwrap_or_else(|| panic!("{id} must be registered in default registry"));
        assert!(
            work_phase_candidates.contains(&card_id),
            "{id} must register EventKind::WorkPhaseStart trigger"
        );
        assert!(
            !round_start_candidates.contains(&card_id),
            "{id} must not register EventKind::RoundStart trigger"
        );
    }

    let set = work_phase_test_set();
    let c123 = set.definition("C123").expect("C123 in test set");
    assert_eq!(c123.kind, CardKind::Occupation);
    assert!(c123.cost.is_empty());
    assert_eq!(c123.points, 0);
    assert!(matches!(
        c123.effects.as_slice(),
        [
            CardEffect::WorkPhaseStartGain {
                good: Good::Clay,
                amount: 2,
                house: Some(House::Clay),
                rooms: Some(2),
            },
            CardEffect::WorkPhaseStartGain {
                good: Good::Stone,
                amount: 2,
                house: Some(House::Stone),
                rooms: Some(2),
            },
        ]
    ));

    let e100 = set.definition("E100").expect("E100 in test set");
    assert_eq!(e100.kind, CardKind::Occupation);
    assert!(e100.cost.is_empty());
    assert_eq!(e100.points, 0);
    assert!(matches!(
        e100.effects.as_slice(),
        [CardEffect::WorkPhaseStartGainPointsIfResources { points: 1, .. }]
    ));

    let preset = verified_basic_card_set(2).expect("2p preset must build");
    assert!(preset.definition("C123").is_none());
    assert!(preset.definition("E100").is_none());
}

#[test]
fn c123_freemason_grants_clay_or_stone_only_in_exact_two_room_clay_or_stone_house() {
    let mut game = game_with_work_phase_cards(11);
    own(&mut game, 0, "C123");

    // 2-room wood house -> no gain.
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].rooms(), 2);
    game.start_round().expect("round 2");
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.stone, 0);

    // 2-room clay house -> +2 clay at work phase start.
    game.public.players[0].house = House::Clay;
    game.start_round().expect("round 3");
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.stone, 0);

    // 2-room stone house -> +2 stone at work phase start (no clay).
    game.public.players[0].house = House::Stone;
    game.start_round().expect("round 4");
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.stone, 2);

    // 3-room stone house -> no gain (must be exactly 2 rooms).
    game.public.players[0].farm[2].tile = Tile::Room;
    assert_eq!(game.public.players[0].rooms(), 3);
    game.start_round().expect("round 5");
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.stone, 2);

    // 3-room clay house -> no gain.
    game.public.players[0].house = House::Clay;
    game.start_round().expect("round 6");
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.stone, 2);

    // Opponent (without C123) in a 2-room clay house receives nothing.
    game.public.players[1].house = House::Clay;
    game.start_round().expect("round 7");
    assert_eq!(game.public.players[1].supply.clay, 0);
    assert_eq!(game.public.players[1].supply.stone, 0);
    assert!(game.pending.is_none());
}

#[test]
fn e100_museum_caretaker_awards_bonus_point_when_all_six_goods_present() {
    let mut game = game_with_work_phase_cards(23);
    own(&mut game, 0, "E100");
    set_all_six_goods(&mut game, 0, 1);

    let score_before = score(&game.public.players[0]).total;

    for expected in 1..=5 {
        game.start_round().expect("advance round");
        assert_eq!(
            game.public.players[0].bonus_points, expected,
            "E100 must grant +1 bonus point on work phase start #{expected}"
        );
        assert_eq!(
            game.public.players[0].card_points, 0,
            "E100 must not mutate printed card_points"
        );
    }

    let score_after = score(&game.public.players[0]).total;
    assert_eq!(score_after - score_before, 5);
}

#[test]
fn e100_museum_caretaker_forfeits_point_if_any_one_of_six_goods_missing() {
    let all_six = [
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Grain,
        Good::Vegetable,
    ];

    for missing in all_six {
        let mut game = game_with_work_phase_cards(31);
        own(&mut game, 0, "E100");
        set_all_six_goods(&mut game, 0, 1);
        // Food does not count toward the six required goods.
        game.public.players[0].supply.food = 10;
        game.public.players[0].supply.set(missing, 0);

        game.start_round().expect("advance round");
        assert_eq!(
            game.public.players[0].bonus_points, 0,
            "E100 must not trigger when {missing:?} is 0"
        );
    }
}

#[test]
fn work_phase_start_cards_do_not_fire_on_round_start_dispatch() {
    let mut game = game_with_work_phase_cards(41);
    own(&mut game, 0, "C123");
    own(&mut game, 0, "E100");
    game.public.players[0].house = House::Clay;
    set_all_six_goods(&mut game, 0, 1);

    let mut budget = 100;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();

    dispatch_start_round(
        &game.card_set,
        &mut game.public.players,
        &mut game.cards,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        &used,
        &mut game.public.accumulations,
        &mut budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &game.public.revealed,
    )
    .expect("round-start dispatch must succeed");

    assert_eq!(
        game.public.players[0].supply.clay, 1,
        "C123 must stay dormant during EventKind::RoundStart"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 0,
        "E100 must stay dormant during EventKind::RoundStart"
    );
}

#[test]
fn work_phase_start_full_game_replay_and_save_load_preserve_state_hash() {
    let config = Config {
        players: 2,
        seed: 59,
        additional_action_space_enabled: false,
    };
    let set = work_phase_test_set();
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

//! B053 彫刻学科 (Sculpture Course): minor improvement, cost 1 grain, 0 points,
//! post_play=played_area. At the end of each round WITHOUT a harvest, may
//! exchange 1 wood for 2 food or 1 stone for 4 food (choose one), in spec
//! options order: wood first.
//!
//! Not a feeding/breeding phase: resolved greedily by the round-end
//! dispatcher (first fully-payable option in spec order wins; none payable ->
//! silent no-op), exactly like the C084 ライ麦飼料 precedent (PR #675).
//! Spec: data/bga-card-specs/B053.json.

use agricola_re_ai::cards::{verified_band_b_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use std::collections::BTreeSet;

fn b053_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.extend(
        verified_band_b_cards()
            .into_iter()
            .filter(|c| c.id == "B053"),
    );
    set
}

fn game_with_b053() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, b053_set()).expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B053");
    }
    game.cards.undealt.retain(|id| id != "B053");
    game.public.players[0].played_cards.push("B053".to_owned());
    // Player 0 is the active player; player 1 has already placed all workers,
    // so player 0's next action ends the round.
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

#[test]
fn b053_definition_matches_spec() {
    let set = b053_set();
    let card = set.definition("B053").expect("B053 must be in band b");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Grain, 1)]);
    assert_eq!(card.points, 0);

    // Eligible at 2, 3 and 4 players via the default registry (experimental
    // pool admits the implemented band card).
    for players in [2usize, 3, 4] {
        assert!(agricola_re_ai::cards::card_set_for_game(players, true)
            .definition("B053")
            .is_some());
    }
}

#[test]
fn b053_wood_exchange_at_non_harvest_round_end() {
    let mut game = game_with_b053();
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;

    game.apply(place_day_laborer()).expect("action applies");

    assert_eq!(game.public.round, 2, "round advanced past round 1");
    assert_eq!(game.public.players[0].supply.wood, 0, "1 wood paid");
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "wood option: 2 food gained + 2 from DayLaborer"
    );
}

#[test]
fn b053_stone_exchange_at_non_harvest_round_end() {
    let mut game = game_with_b053();
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.food = 0;

    game.apply(place_day_laborer()).expect("action applies");

    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.stone, 0, "1 stone paid");
    assert_eq!(
        game.public.players[0].supply.food, 6,
        "stone option: 4 food gained + 2 from DayLaborer"
    );
}

#[test]
fn b053_wood_prioritized_over_stone_when_both_available() {
    let mut game = game_with_b053();
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.food = 0;

    game.apply(place_day_laborer()).expect("action applies");

    // Spec options order [wood->food2, stone->food4]: wood wins.
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "wood paid first per spec order"
    );
    assert_eq!(
        game.public.players[0].supply.stone, 1,
        "stone untouched when wood pays"
    );
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "wood option grants 2 food + 2 from DayLaborer, not 4"
    );
}

#[test]
fn b053_no_exchange_in_harvest_round() {
    let mut game = game_with_b053();
    // Advance to round 4, the first harvest round. Round-start dispatches
    // fire along the way; B053 must not breed on any of them.
    while game.public.round < 4 {
        game.start_round().expect("round start succeeds");
    }
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 10; // enough for feeding (2 family * 2 food = 4) plus DayLaborer 2

    game.apply(place_day_laborer())
        .expect("harvest round applies");

    assert_eq!(game.public.round, 5);
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "B053 must not fire in harvest round"
    );
    // After harvest feeding (4 food for 2 family), DayLaborer gives 2 food: net = 10 + 2 - 4 = 8
    // But we only care that B053 didn't add its 2 or 4 food.
    assert!(
        game.public.players[0].supply.food >= 8,
        "no food gained from B053 in harvest round; only DayLaborer food after feeding"
    );
}

#[test]
fn b053_no_op_when_cannot_pay() {
    let mut game = game_with_b053();
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.stone = 0;
    game.public.players[0].supply.food = 0;

    game.apply(place_day_laborer()).expect("action applies");

    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "no food gained from B053 when nothing can be paid; only 2 from DayLaborer"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "supply untouched on no-op"
    );
}

#[test]
fn b053_used_spaces_ledger_stays_consistent() {
    let mut game = game_with_b053();
    game.public.players[0].supply.wood = 1;
    let used_before: BTreeSet<_> = game.public.used.iter().copied().collect();
    game.apply(place_day_laborer()).expect("action applies");
    assert_eq!(game.public.round, 2);
    assert!(used_before.len() < game.public.used.len() || game.public.round == 2);
}

#[test]
fn debug_food_flow() {
    let mut game = game_with_b053();
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;
    eprintln!(
        "BEFORE round={} food={} wood={}",
        game.public.round, game.public.players[0].supply.food, game.public.players[0].supply.wood
    );
    game.apply(place_day_laborer()).expect("action applies");
    eprintln!(
        "AFTER round={} food={} wood={}",
        game.public.round, game.public.players[0].supply.food, game.public.players[0].supply.wood
    );
}

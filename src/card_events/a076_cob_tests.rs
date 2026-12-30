use crate::cards::{
    card_set_for_game, verified_round_start_phase_cards, CardDefinition, CardEffect, CardKind,
};
use crate::model::{Config, Game, Good};

fn a076_definition() -> CardDefinition {
    verified_round_start_phase_cards()
        .into_iter()
        .find(|card| card.id == "A076")
        .expect("A076 must exist in verified_round_start_phase_cards")
}

fn game_2p(seed: u64) -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("A076 test game setup")
}

fn own_a076(game: &mut Game, player: usize) {
    game.public.players[player]
        .played_cards
        .push("A076".to_string());
}

fn confirm_a076(game: &mut Game) {
    let pending = game
        .pending()
        .cloned()
        .expect("A076 offers its optional exchange");
    assert_eq!(pending.player, 0);
    game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": true}),
    })
    .expect("confirm A076");
}

/// A076-normal: when the owner has clay >= 1 and multiple grain (grain = 2),
/// exactly 1 grain is exchanged for 2 clay + 1 food at work phase start.
#[test]
fn a076_normal_exchanges_only_one_grain_when_holding_multiple() {
    let mut game = game_2p(42);
    own_a076(&mut game, 0);

    game.public.players[0].supply.grain = 2;
    game.public.players[0].supply.clay = 1;
    let food_before = game.public.players[0].supply.food;

    game.start_round().expect("advance to round 2");
    confirm_a076(&mut game);

    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "only 1 grain should be paid"
    );
    assert_eq!(
        game.public.players[0].supply.clay, 3,
        "2 clay should be gained (1 -> 3)"
    );
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "1 food should be gained"
    );
    assert!(game.pending.is_none(), "A076 resolves inline");
}

/// A076-not-triggered: with grain present (grain = 2) but no clay (clay = 0),
/// the condition fails and no exchange occurs.
#[test]
fn a076_not_triggered_when_owner_has_no_clay_even_with_grain() {
    let mut game = game_2p(42);
    own_a076(&mut game, 0);

    game.public.players[0].supply.grain = 2;
    game.public.players[0].supply.clay = 0;
    let food_before = game.public.players[0].supply.food;

    game.start_round().expect("advance to round 2");

    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert!(game.pending.is_none());
}

/// A076-boundary: with clay >= 1 (clay = 2) but grain = 0, the exchange cost
/// cannot be paid so nothing changes.
#[test]
fn a076_boundary_no_grain_with_clay_does_not_exchange() {
    let mut game = game_2p(42);
    own_a076(&mut game, 0);

    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.clay = 2;
    let food_before = game.public.players[0].supply.food;

    game.start_round().expect("advance to round 2");

    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert!(game.pending.is_none());
}

/// Target scope boundary: only the owner of A076 triggers the exchange; the
/// opponent holding clay and grain is unaffected.
#[test]
fn a076_does_not_trigger_for_opponent_without_card() {
    let mut game = game_2p(42);
    own_a076(&mut game, 0);

    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.clay = 1;
    let p0_food_before = game.public.players[0].supply.food;

    game.public.players[1].supply.grain = 1;
    game.public.players[1].supply.clay = 1;
    let p1_food_before = game.public.players[1].supply.food;

    game.start_round().expect("advance to round 2");
    confirm_a076(&mut game);

    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.clay, 3);
    assert_eq!(game.public.players[0].supply.food, p0_food_before + 1);

    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(game.public.players[1].supply.clay, 1);
    assert_eq!(game.public.players[1].supply.food, p1_food_before);
}

/// Cost and timing check: A076 costs 1 food, has 0 points, and only fires on
/// work-phase start (not passively before start_round advances).
#[test]
fn a076_cost_and_timing_before_work_phase_start() {
    let def = a076_definition();
    assert_eq!(def.kind, CardKind::MinorImprovement);
    assert_eq!(def.cost, vec![(Good::Food, 1)]);
    assert_eq!(def.points, 0);
    assert_eq!(
        def.effects,
        vec![CardEffect::WorkPhaseStartOptionalExchange {
            give: Good::Grain,
            give_amount: 1,
            receive: vec![(Good::Clay, 2), (Good::Food, 1)],
            require_good: Good::Clay,
            require_amount: 1,
        }]
    );

    let mut game = game_2p(42);
    own_a076(&mut game, 0);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.clay = 1;
    let food_before = game.public.players[0].supply.food;

    // Before start_round advances to the next work phase, nothing changes.
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].supply.food, food_before);

    game.start_round().expect("advance to round 2");
    confirm_a076(&mut game);

    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.clay, 3);
    assert_eq!(game.public.players[0].supply.food, food_before + 1);
}

//! C064 穀物蒸留酒製造所 (Corn Schnapps Distillery) scenario tests: the
//! round-start plan channel (`Player::round_start_plans`) driving the
//! optional grain payment (pay -> 1 food on each of the next 4 round spaces,
//! collected at those rounds' starts), the no-plan / explicit-Skip dormancy
//! (no pending decision, no state change) and the atomic rejection when the
//! owner cannot pay.

use crate::cards::{card_set_for_game, verified_round_start_cards, CardDefinition, CardEffect};
use crate::future_delivery_ops::RoundStartPlanChoice;
use crate::model::{Config, Game};

fn game_2p(seed: u64) -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("C064 test game setup")
}

fn c064_definition() -> CardDefinition {
    verified_round_start_cards()
        .into_iter()
        .find(|card| card.id == "C064")
        .expect("C064 must exist in verified_round_start_cards")
}

fn own_c064(game: &mut Game, player: usize) {
    // C064 is excluded from the live deal pool (registry dormancy gate), so
    // the definition is injected the same way the ch06 dormancy suite does.
    let mut set = game.card_set.card_set().clone();
    set.definitions.push(c064_definition());
    game.replace_card_set(set);
    game.public.players[player]
        .played_cards
        .push("C064".to_string());
}

/// The registered definition keeps the payment effect first and pairs it with
/// the shared round-start collector so paid food is granted when those rounds
/// open (C047/C166 pattern).
#[test]
fn c064_definition_pairs_payment_with_the_round_start_collector() {
    let c064 = c064_definition();
    assert!(matches!(
        &c064.effects[0],
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
            grain_cost: 1,
            food_per_space: 1,
            num_spaces: 4,
        }
    ));
    assert!(matches!(
        &c064.effects[1],
        CardEffect::StartRoundCollectOwnRoundSpace
    ));
}

/// C064-normal: with a recorded Pay plan the owner pays 1 grain at the round
/// start and collects 1 food at each of the next 4 rounds' starts. The plan
/// is consumed, so no later round repeats the payment.
#[test]
fn c064_pays_with_a_recorded_plan_and_collects_food_over_next_rounds() {
    let mut game = game_2p(42);
    own_c064(&mut game, 0);
    game.public.players[0].supply.grain = 5;
    let food_before = game.public.players[0].supply.food;
    game.public.players[0].record_round_start_plan("C064", 2, RoundStartPlanChoice::Pay);

    game.start_round().expect("advance to round 2");
    assert_eq!(
        game.public.players[0].supply.grain, 4,
        "plan pay: exactly 1 grain"
    );
    assert!(game.pending.is_none(), "paid path resolves inline");

    // The paid food sits on the next 4 round spaces and is granted at each
    // of those rounds' starts (rounds 3..=6).
    for offset in 1..=4u8 {
        game.start_round()
            .unwrap_or_else(|e| panic!("advance to round {}: {e}", 2 + offset));
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + u32::from(offset),
            "round {}: 1 food per paid round space",
            2 + offset
        );
    }

    // Past the four-space horizon nothing more is granted and the payment
    // never repeats: the plan was consumed at round 2.
    game.start_round().expect("advance to round 7");
    assert_eq!(game.public.players[0].supply.food, food_before + 4);
    assert_eq!(game.public.players[0].supply.grain, 4, "no repeat payment");
}

/// C064-no-plan: without a recorded plan the card stays dormant — no
/// payment, no pending decision, no scheduled deliveries.
#[test]
fn c064_without_a_recorded_plan_stays_dormant() {
    let mut game = game_2p(42);
    own_c064(&mut game, 0);
    game.public.players[0].supply.grain = 5;

    for round in 2..=4 {
        let grain_before = game.public.players[0].supply.grain;
        let food_before = game.public.players[0].supply.food;
        game.start_round()
            .unwrap_or_else(|e| panic!("advance to round {round}: {e}"));
        assert!(
            game.pending.is_none(),
            "round {round}: dormant C064 must not create a pending decision"
        );
        assert_eq!(
            game.public.players[0].supply.grain, grain_before,
            "round {round}: dormant C064 must not spend grain"
        );
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "round {round}: dormant C064 must not grant food"
        );
    }
    assert!(
        game.public.players[0].round_space_deliveries.is_empty(),
        "dormant C064 schedules nothing"
    );
}

/// An explicit Skip plan keeps the card dormant exactly like no plan.
#[test]
fn c064_with_a_skip_plan_stays_dormant() {
    let mut game = game_2p(42);
    own_c064(&mut game, 0);
    game.public.players[0].supply.grain = 5;
    let food_before = game.public.players[0].supply.food;
    game.public.players[0].record_round_start_plan("C064", 2, RoundStartPlanChoice::Skip);

    game.start_round().expect("advance to round 2");
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[0].supply.grain, 5);
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

/// C064-no-grain: a Pay plan the owner cannot afford is rejected atomically
/// (no payment, no schedule, no usage recorded), never a partial payment.
#[test]
fn c064_pay_plan_without_grain_leaves_owner_unchanged() {
    let mut game = game_2p(42);
    own_c064(&mut game, 0);
    game.public.players[0].supply.grain = 0;
    let food_before = game.public.players[0].supply.food;
    game.public.players[0].record_round_start_plan("C064", 2, RoundStartPlanChoice::Pay);

    game.start_round().expect("advance to round 2");
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert!(game.public.players[0].round_space_deliveries.is_empty());
    assert!(
        game.public.players[0].future_delivery_windows.is_empty(),
        "a rejected payment records no window usage"
    );
}

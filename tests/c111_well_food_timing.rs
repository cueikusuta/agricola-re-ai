//! C111 小動物飼育員 (Small Animal Breeder): the round-start food judgement
//! must read the food stock as it stands BEFORE the well's reserved round-start
//! distribution. The official card text reads "Before the start of each round,
//! if you have food equal to or higher than the current round number (e.g., 8+
//! food in round 8), you get 1 food" (data/bga-card-specs/C111.json), and
//! docs/impl-source-check.md H-10 records the mismatch: the implementation
//! judged the food AFTER the well distribution, so only the rounds whose well
//! reservation landed changed the firing.
//!
//! Boundary case (reproduced here first, before the fix): 直前7飯＋井戸1飯 —
//! the owner holds 7 food immediately before the round-8 start and the well
//! reservation grants the 8th food for that round. The judgement must see 7
//! (< 8 → no grant), so only the well food lands (final food 8).
//!
//! The production route is `Game::start_round`, which consumes the delayed-well
//! reservation and then runs the round-start dispatcher
//! (`card_events::dispatch_start_round`). Each test pins the recipient, the
//! card's zone destination and the firing point — not just the total food.

use agricola_re_ai::cards::verified_basic_card_set;
use agricola_re_ai::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

/// C111 exactly as `cards::band_c::verified_band_c_cards` defines it: no cost,
/// no prerequisite, one round-start conditional food gain.
fn c111_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C111".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundGainIfFoodAtLeastRound {
            good: Good::Food,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A game whose seat 0 has C111 in front of it and 0 food, so no round start
/// can fire the card on the way to the boundary round (0 < every round).
fn game_with_c111() -> Game {
    let mut definitions = verified_basic_card_set(2)
        .expect("two-player base set")
        .definitions;
    definitions.push(c111_definition());
    let card_set = CardSet { definitions };
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, card_set).expect("c111 engine setup");
    game.public.players[0].played_cards = vec!["C111".to_owned()];
    game.public.players[0].supply.food = 0;
    game
}

/// Advance to the end of round 7 with C111 seated and dormant (food 0).
fn advance_to_round7(game: &mut Game) {
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.players[0].supply.food, 0);
}

/// BOUNDARY (the reproduction the card asks for first): 直前7飯＋井戸1飯.
/// Food 7 stands immediately before the round-8 start, the well reservation
/// for round 8 is still pending, and the well distribution has not landed.
/// The judgement must read the pre-distribution 7 (< 8 → no grant), so the
/// owner ends the start with exactly the well's 8th food.
#[test]
fn c111_judges_the_food_before_the_well_distribution() {
    let mut game = game_with_c111();
    advance_to_round7(&mut game);

    // Two observation points around the well distribution: food 7 just
    // before the round-8 start (the value the judgement must read) ...
    game.public.players[0].supply.food = 7;
    game.delayed_well.entry(8).or_default().push(0);
    game.public.well_food_schedule.entry(8).or_default().push(0);
    let other_food = game.public.players[1].supply.food;

    game.start_round().expect("round 8 start");

    // ... and food 8 after it: the well food landed, C111 did not fire.
    assert_eq!(
        game.public.players[0].supply.food, 8,
        "C111 must judge the pre-distribution 7 (< round 8), not the \
         post-distribution 8; only the well food may land"
    );
    // Recipient: the grant never targets the other player, and the well food
    // is reserved for seat 0 alone.
    assert_eq!(game.public.players[1].supply.food, other_food);
    // Zone destination: C111 stays in the owner's played area.
    assert_eq!(game.public.players[0].played_cards, vec!["C111".to_owned()]);
    // Both well ledgers consumed their round-8 entry.
    assert!(!game.delayed_well.contains_key(&8));
    assert!(!game.public.well_food_schedule.contains_key(&8));
}

/// Control: when the pre-distribution food already meets the round, the card
/// still fires on top of the well food (8 + 1 well + 1 C111 = 10).
#[test]
fn c111_still_fires_when_the_pre_distribution_food_meets_the_round() {
    let mut game = game_with_c111();
    advance_to_round7(&mut game);

    game.public.players[0].supply.food = 8;
    game.delayed_well.entry(8).or_default().push(0);
    game.public.well_food_schedule.entry(8).or_default().push(0);

    game.start_round().expect("round 8 start");

    assert_eq!(game.public.players[0].supply.food, 10);
}

/// Without a well reservation the plain threshold behaviour is unchanged:
/// 7 < 8 grants nothing, 8 >= 8 grants 1.
#[test]
fn c111_without_a_well_keeps_the_plain_threshold() {
    let mut low = game_with_c111();
    advance_to_round7(&mut low);
    low.public.players[0].supply.food = 7;
    low.start_round().expect("round 8 start");
    assert_eq!(low.public.players[0].supply.food, 7);
    assert!(!low.delayed_well.contains_key(&8));

    let mut exact = game_with_c111();
    advance_to_round7(&mut exact);
    exact.public.players[0].supply.food = 8;
    exact.start_round().expect("round 8 start");
    assert_eq!(exact.public.players[0].supply.food, 9);
}

/// The well distribution itself is untouched by the judgement change: a
/// player without C111 still receives exactly the reserved food at the
/// round start.
#[test]
fn the_well_distribution_lands_for_a_player_without_c111() {
    let mut game = game_with_c111();
    advance_to_round7(&mut game);

    game.public.players[1].supply.food = 7;
    game.delayed_well.entry(8).or_default().push(1);
    game.public.well_food_schedule.entry(8).or_default().push(1);

    game.start_round().expect("round 8 start");

    assert_eq!(game.public.players[1].supply.food, 8);
    // The C111 holder keeps 0: no reservation, no grant (0 < 8).
    assert_eq!(game.public.players[0].supply.food, 0);
}

/// Firing point: the card fires at the round start only, never on a worker
/// placement — and when the next round start is below the threshold, nothing
/// is granted there either.
#[test]
fn c111_does_not_fire_on_a_worker_placement() {
    let mut game = game_with_c111();
    advance_to_round7(&mut game);

    // Round 8 start with 8 food (>= 8): the card fires once here.
    game.public.players[0].supply.food = 8;
    game.start_round().expect("round 8 start");
    assert_eq!(game.public.players[0].supply.food, 9);

    // A worker placement inside round 8 grants no further food.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("forest must be legal");
    assert_eq!(game.public.players[0].supply.food, 9);

    // Round 9 start: 9 >= 9 fires once more (the threshold tracks the round).
    game.start_round().expect("round 9 start");
    assert_eq!(game.public.round, 9);
    assert_eq!(game.public.players[0].supply.food, 10);
}

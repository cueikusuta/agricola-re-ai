//! C113 冬場の管理人 (Winter Caretaker): on play the owner immediately gains
//! 1 grain, and at the end of each harvest they may pay exactly 2 food to buy
//! 1 vegetable (data/bga-card-specs/C113.json; BGA wiki ?p=2976).
//!
//! The harvest-tail dispatch (`EventKind::AfterHarvestComplete`) cannot carry
//! a player decision (`pause_permitted: false`; a pending decision created
//! there has no resolution window — PR #385 review finding (c)), so the
//! engine resolves the printed "may" with the fixed policy the round-start
//! optional exchanges use (C103 青果商 / A076 わら粘土 / E102 獲得者, the
//! B009 むち family): the purchase happens exactly when the owner can pay
//! the full 2 food, and an unaffordable purchase spends nothing. These tests
//! drive the production `Game::apply` route — real rounds, real feeding, and
//! the harvest tail — rather than a dispatcher probe.

use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

/// C113 exactly as `cards::band_c::verified_band_c_cards` defines it.
fn c113_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C113".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1,
            },
            CardEffect::AfterHarvestOptionalExchange {
                cost: Good::Food,
                cost_amount: 2,
                gain: Good::Vegetable,
                gain_amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A two-player game whose seat 0 has C113 in front of it. C113 is purged
/// from every other zone first so the card lives in exactly one zone.
fn game_with_c113_played() -> Game {
    let mut definitions = verified_basic_card_set(2)
        .expect("two-player base set")
        .definitions;
    definitions.push(c113_definition());
    let card_set = CardSet { definitions };
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, card_set).expect("c113 engine setup");
    seat_c113_in_played(&mut game);
    game
}

/// Move C113 out of every card zone and place it in seat 0's played area
/// (zero printed points, so the card-points ledger is unaffected).
fn seat_c113_in_played(game: &mut Game) {
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C113");
    }
    game.cards.undealt.retain(|id| id != "C113");
    for discarded in game.cards.discarded.values_mut() {
        discarded.retain(|id| id != "C113");
    }
    for player in &mut game.public.players {
        player.played_cards.retain(|id| id != "C113");
    }
    game.public.players[0].played_cards.push("C113".to_owned());
}

/// Move C113 out of every card zone and into seat 0's hand so the printed
/// on-play effect can be exercised through the real Lessons play path.
fn seat_c113_in_hand(game: &mut Game) {
    seat_c113_in_played(game);
    game.public.players[0].played_cards.clear();
    game.cards.hands[0].push("C113".to_owned());
}

/// Place every remaining worker of the current and intervening rounds on
/// wood/clay/reed accumulation spaces plus the grain seed space. None of them
/// grants food, so the food stock only moves through feeding and the card
/// under test. A two-player round needs four placements (family 2 in each of
/// the two seats), so the helper needs four food-free fillers.
fn fill_until(game: &mut Game, next_round: u8) {
    assert!((1..=14).contains(&next_round));
    let fillers = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
    ];
    let mut steps = 0;
    while game.public.round < next_round {
        steps += 1;
        assert!(steps <= 40, "fill_until exceeded 40 placements");
        let legal = game.available_spaces();
        let space = fillers
            .iter()
            .copied()
            .find(|space| legal.contains(space))
            .expect("an accumulation filler space must stay legal");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("filler placement must succeed");
    }
}

/// The purchase fires once per harvest: with 8 food the round-4 feeding takes
/// 4 (family 2), the printed purchase takes exactly 2, and 1 vegetable lands.
#[test]
fn c113_buys_one_vegetable_at_the_end_of_the_harvest() {
    let mut game = game_with_c113_played();
    fill_until(&mut game, 4);
    assert_eq!(game.public.round, 4);
    game.public.players[0].supply.food = 8;
    game.public.players[0].supply.vegetable = 0;

    fill_until(&mut game, 5);

    // 8 food - 4 feeding - exactly 2 purchase = 2; the vegetable was bought.
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    // The other seat has no C113 and buys nothing.
    assert_eq!(game.public.players[1].supply.vegetable, 0);
    // Zone destination: C113 stays in the owner's played area.
    assert_eq!(
        game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "C113")
            .count(),
        1
    );
}

/// The printed "may" resolves through the fixed engine policy: with only 1
/// food left after feeding, the owner cannot pay exactly 2, so nothing is
/// spent and no partial payment happens.
#[test]
fn c113_skips_the_purchase_when_the_food_is_short() {
    let mut game = game_with_c113_played();
    fill_until(&mut game, 4);
    // 5 food - 4 feeding = 1 < 2: no purchase, no partial payment.
    game.public.players[0].supply.food = 5;
    game.public.players[0].supply.vegetable = 0;

    fill_until(&mut game, 5);

    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    // The family was fed from the stored food, so no begging markers either.
    assert_eq!(game.public.players[0].begging, 0);
}

/// The purchase repeats once per harvest: both the round-4 and the round-7
/// harvest buy exactly one vegetable each, and no harvest buys two.
#[test]
fn c113_buys_exactly_once_per_harvest() {
    let mut game = game_with_c113_played();
    fill_until(&mut game, 4);
    game.public.players[0].supply.food = 8;
    game.public.players[0].supply.vegetable = 0;
    fill_until(&mut game, 5);
    assert_eq!(game.public.players[0].supply.vegetable, 1);

    // Round 7 is the next harvest round. Refill food so feeding leaves a
    // payable surplus again; rounds 5 and 6 grant no food through the
    // fillers.
    fill_until(&mut game, 7);
    game.public.players[0].supply.food = 8;
    fill_until(&mut game, 8);

    assert_eq!(game.public.players[0].supply.vegetable, 2);
    assert_eq!(game.public.players[0].supply.food, 2);
}

/// The printed on-play gain through the real production path: playing C113
/// from hand via Lessons immediately grants 1 grain (spec contract C113-normal).
#[test]
fn c113_played_via_lessons_gains_one_grain() {
    let mut game = game_with_c113_played();
    seat_c113_in_hand(&mut game);
    let grain_before = game.public.players[0].supply.grain;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C113".to_owned(),
        },
    })
    .expect("C113 must be playable via Lessons");

    assert_eq!(game.public.players[0].supply.grain, grain_before + 1);
    assert_eq!(
        game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "C113")
            .count(),
        1
    );
}

/// Non-harvest rounds never trigger the purchase: the card only reads the
/// harvest tail (the condition scan gates it to HARVEST_ROUNDS).
#[test]
fn c113_does_not_buy_outside_harvest_rounds() {
    let mut game = game_with_c113_played();
    game.public.players[0].supply.food = 8;
    game.public.players[0].supply.vegetable = 0;

    fill_until(&mut game, 3);

    // Rounds 1-2 end without a harvest, so nothing was bought or paid.
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.food, 8);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
}

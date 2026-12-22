//! A146 倉庫管理係 (Storehouse Steward) scenario tests through real `Game` actions.
//!
//! The printed wording in the ledger refers to a food accumulation space in
//! general, while the former structured definition narrowed this to Fishing.
//! These scenarios cover the four exact tiers, both numeric boundaries, the
//! accumulation-kind boundary, costless play, and event ordering.

use crate::cards::{
    card_set_for_game, AccumulationCountMode, AccumulationMatcher, CardEffect, CardKind,
    PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space, Supply};

const CARD: &str = "A146";
const SPEC: &str = include_str!("../../data/bga-card-specs/A146.json");

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_occupation() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_owned(),
        },
    }
}

fn game_with_a146_in_player0_hand(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    assert!(
        set.definition(CARD).is_some(),
        "A146 must be present in the player-count card pool"
    );

    let mut hands = vec![Vec::new(); players];
    hands[0].push(CARD.to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }

    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 146,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("A146 scenario game must be constructible")
}

fn assert_costless_play(game: &mut Game) {
    let before = game.public.players[0].supply.clone();
    game.apply(play_occupation())
        .expect("playing A146 as the first occupation must be legal");
    assert_eq!(
        game.public.players[0].supply, before,
        "A146 has no printed play cost, so playing it changes no resources"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == CARD));
    assert!(!game.cards.hands[0].iter().any(|card| card == CARD));
}

/// Play A146, let each opponent make a filler placement, then return control
/// to its owner for the tested action space.
fn game_with_a146_played_before_owner_uses(target: Space) -> Game {
    let players = if target == Space::TravelingPlayers {
        4
    } else {
        3
    };
    let mut game = game_with_a146_in_player0_hand(players);
    assert_costless_play(&mut game);

    let mut fillers = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::DayLaborer,
    ]
    .into_iter()
    .filter(|space| *space != target);
    for seat in 1..players {
        assert_eq!(game.public.active_player, seat);
        game.apply(work(
            fillers.next().expect("a free filler space is available"),
        ))
        .expect("the opponent's filler placement must be legal");
    }
    assert_eq!(game.public.active_player, 0);
    game
}

fn assert_exact_tier_delta(
    before: &Supply,
    after: &Supply,
    food_taken: u32,
    reward: Option<Good>,
    label: &str,
) {
    assert_eq!(after.food, before.food + food_taken, "{label}: food taken");
    for good in [Good::Stone, Good::Reed, Good::Clay, Good::Wood] {
        let expected = if reward == Some(good) { 1 } else { 0 };
        assert_eq!(
            after.get(good),
            before.get(good) + expected,
            "{label}: {good:?} reward"
        );
    }
}

#[test]
fn a146_definition_and_spec_match_the_printed_effect_and_general_food_scope() {
    let set = card_set_for_game(3, true);
    let card = set.definition(CARD).expect("A146 definition");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![CardEffect::AfterWorkerAccumulationCountGain {
            matcher: AccumulationMatcher::Food,
            mode: AccumulationCountMode::Exact,
            tiers: vec![
                (2, vec![(Good::Stone, 1)]),
                (3, vec![(Good::Reed, 1)]),
                (4, vec![(Good::Clay, 1)]),
                (5, vec![(Good::Wood, 1)]),
            ],
            bonus_same_good: 0,
        }]
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A146 specification JSON");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["space"],
        "any_food_accumulation"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][1]["params"]["values"],
        serde_json::json!([2, 3, 4, 5])
    );
    assert_eq!(spec["effects"][0]["frequency"], "every_use");
    assert_eq!(spec["effects"][0]["snapshot"], "after_event");
}

#[test]
fn a146_pays_no_play_cost_and_exactly_maps_food_amounts_to_the_four_rewards() {
    for (food_taken, expected) in [
        (2, Some(Good::Stone)),
        (3, Some(Good::Reed)),
        (4, Some(Good::Clay)),
        (5, Some(Good::Wood)),
        (1, None),
        (6, None),
    ] {
        let label = format!("Fishing food={food_taken}");
        let mut game = game_with_a146_played_before_owner_uses(Space::Fishing);
        game.public.accumulations.insert(Space::Fishing, food_taken);
        let before = game.public.players[0].supply.clone();

        game.apply(work(Space::Fishing))
            .expect("the owner can take the food accumulation");

        assert_exact_tier_delta(
            &before,
            &game.public.players[0].supply,
            food_taken,
            expected,
            &label,
        );
        assert!(
            !game.public.accumulations.contains_key(&Space::Fishing),
            "{label}: the accumulation is consumed before the after-worker reward"
        );
    }
}

#[test]
fn a146_triggers_on_other_food_accumulations_but_not_non_food_or_fixed_food_spaces() {
    // The printed scope is a food accumulation, not Fishing specifically.
    let mut traveling = game_with_a146_played_before_owner_uses(Space::TravelingPlayers);
    traveling
        .public
        .accumulations
        .insert(Space::TravelingPlayers, 3);
    let before = traveling.public.players[0].supply.clone();
    traveling
        .apply(work(Space::TravelingPlayers))
        .expect("the owner can use Traveling Players in a four-player game");
    assert_exact_tier_delta(
        &before,
        &traveling.public.players[0].supply,
        3,
        Some(Good::Reed),
        "Traveling Players food accumulation",
    );

    // A non-food accumulation is out of scope even if its count is a tier value.
    let mut forest = game_with_a146_played_before_owner_uses(Space::Forest);
    forest.public.accumulations.insert(Space::Forest, 3);
    let before = forest.public.players[0].supply.clone();
    forest
        .apply(work(Space::Forest))
        .expect("the owner can use Forest");
    assert_eq!(forest.public.players[0].supply.food, before.food);
    assert_eq!(forest.public.players[0].supply.wood, before.wood + 3);
    for good in [Good::Stone, Good::Reed, Good::Clay] {
        assert_eq!(forest.public.players[0].supply.get(good), before.get(good));
    }

    // Day Laborer gives fixed food, but is not a food accumulation space.
    let mut day_laborer = game_with_a146_played_before_owner_uses(Space::DayLaborer);
    let before = day_laborer.public.players[0].supply.clone();
    day_laborer
        .apply(work(Space::DayLaborer))
        .expect("the owner can use Day Laborer");
    assert_eq!(day_laborer.public.players[0].supply.food, before.food + 2);
    for good in [Good::Stone, Good::Reed, Good::Clay, Good::Wood] {
        assert_eq!(
            day_laborer.public.players[0].supply.get(good),
            before.get(good)
        );
    }
}

#[test]
fn a146_does_not_trigger_for_another_players_use_or_retroactively_on_play() {
    // A146 is the owner's card: an opponent's qualifying Fishing action gives
    // neither the owner nor the actor any of the four building-resource tiers.
    let mut other_player = game_with_a146_in_player0_hand(3);
    assert_costless_play(&mut other_player);
    other_player.public.accumulations.insert(Space::Fishing, 2);
    let owner_before = other_player.public.players[0].supply.clone();
    let actor_before = other_player.public.players[1].supply.clone();
    other_player
        .apply(work(Space::Fishing))
        .expect("the second player can use Fishing");
    assert_eq!(other_player.public.players[0].supply, owner_before);
    assert_exact_tier_delta(
        &actor_before,
        &other_player.public.players[1].supply,
        2,
        None,
        "opponent's Fishing action",
    );

    // Taking the qualifying amount before A146 is played is not retroactive.
    let mut before_play = game_with_a146_in_player0_hand(3);
    before_play.public.accumulations.insert(Space::Fishing, 2);
    let before_take = before_play.public.players[0].supply.clone();
    before_play
        .apply(work(Space::Fishing))
        .expect("the owner can fish before playing A146");
    assert_exact_tier_delta(
        &before_take,
        &before_play.public.players[0].supply,
        2,
        None,
        "Fishing before A146 is played",
    );
    before_play
        .apply(work(Space::Forest))
        .expect("the next player can make a filler placement");
    before_play
        .apply(work(Space::ClayPit))
        .expect("the third player can make a filler placement");
    assert_eq!(before_play.public.active_player, 0);
    let before_play_cost = before_play.public.players[0].supply.clone();
    before_play
        .apply(play_occupation())
        .expect("A146 can be played after the earlier qualifying use");
    assert_eq!(before_play.public.players[0].supply, before_play_cost);
    assert_eq!(
        before_play.public.players[0].supply.stone, before_take.stone,
        "playing A146 does not retroactively award the earlier Fishing tier"
    );
}

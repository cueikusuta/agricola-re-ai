//! A103 港の商人 (Portmonger) scenario tests through the real game engine.
//!
//! The printed card text is recorded in `data/bga-card-base-ledger.csv`; the
//! structured contract is `data/bga-card-specs/A103.json`. These tests cover
//! its free occupation play and the non-cumulative 1 / 2 / 3+ food tiers.

use crate::cards::{
    card_set_for_game, AccumulationCountMode, AccumulationMatcher, CardEffect, CardKind,
    PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space, Supply};

const CARD: &str = "A103";
const SPEC: &str = include_str!("../../data/bga-card-specs/A103.json");

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_occupation(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    }
}

fn game_with_a103_in_player0_hand(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    assert!(
        set.definition(CARD).is_some(),
        "A103 must be in the player-count pool"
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
            seed: 103,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("A103 scenario game must be constructible")
}

fn play_a103_from_hand(game: &mut Game) {
    let before = game.public.players[0].supply.clone();
    game.apply(play_occupation(CARD))
        .expect("playing the first occupation must succeed");
    assert_eq!(
        game.public.players[0].supply, before,
        "the first Lessons action is free and A103 has no printed play cost"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == CARD));
    assert!(!game.cards.hands[0].iter().any(|card| card == CARD));
}

/// Play A103 first, let every other player make one legal placement, then
/// return the active seat to the owner for the tested action space.
fn game_with_a103_played_before_owner_uses(target: Space) -> Game {
    let players = if target == Space::TravelingPlayers {
        4
    } else {
        2
    };
    let mut game = game_with_a103_in_player0_hand(players);
    play_a103_from_hand(&mut game);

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
        let filler = fillers.next().expect("a unique filler action is available");
        game.apply(work(filler))
            .expect("the other player's filler action must complete");
    }
    assert_eq!(game.public.active_player, 0);
    game
}

fn assert_food_and_bonus(
    before: &Supply,
    after: &Supply,
    food_taken: u32,
    expected_bonus: Option<Good>,
    scenario: &str,
) {
    assert_eq!(
        after.food,
        before.food + food_taken,
        "{scenario}: the food taken is not reduced by a trigger cost"
    );
    for good in [Good::Vegetable, Good::Grain, Good::Reed] {
        let bonus = if expected_bonus == Some(good) { 1 } else { 0 };
        assert_eq!(
            after.get(good),
            before.get(good) + bonus,
            "{scenario}: only the single positional tier reward is received"
        );
    }
}

#[test]
fn a103_definition_matches_the_printed_card_and_spec() {
    let set = card_set_for_game(2, true);
    let card = set.definition(CARD).expect("A103 definition");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![CardEffect::AfterWorkerAccumulationCountGain {
            matcher: AccumulationMatcher::Food,
            mode: AccumulationCountMode::AtLeast,
            tiers: vec![
                (3, vec![(Good::Reed, 1)]),
                (2, vec![(Good::Grain, 1)]),
                (1, vec![(Good::Vegetable, 1)]),
            ],
            bonus_same_good: 0,
        }]
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A103 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["spaces"],
        serde_json::json!(["fishing", "traveling_players"])
    );
    assert_eq!(spec["effects"][0]["frequency"], "every_use");
    assert_eq!(spec["effects"][0]["snapshot"], "before_event");
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["tiers"],
        serde_json::json!([
            {"food_taken": "1", "good": "vegetable"},
            {"food_taken": "2", "good": "grain"},
            {"food_taken": "3+", "good": "reed"}
        ])
    );
    assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 1);
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["mode"],
        "positional"
    );
}

#[test]
fn a103_play_pays_no_printed_cost_and_moves_the_card_to_played_area() {
    let set = card_set_for_game(2, true);
    assert!(set
        .definition(CARD)
        .expect("A103 definition")
        .cost
        .is_empty());

    let mut game = game_with_a103_in_player0_hand(2);
    play_a103_from_hand(&mut game);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == CARD));
    assert!(!game.cards.hands[0].iter().any(|card| card == CARD));
}

#[test]
fn a103_food_accumulation_uses_one_positional_reward_at_each_boundary() {
    for (space, food_taken, expected_bonus) in [
        (Space::Fishing, 0, None),
        (Space::Fishing, 1, Some(Good::Vegetable)),
        (Space::Fishing, 2, Some(Good::Grain)),
        (Space::Fishing, 3, Some(Good::Reed)),
        (Space::Fishing, 4, Some(Good::Reed)),
        (Space::TravelingPlayers, 2, Some(Good::Grain)),
    ] {
        let scenario = format!("{space:?}, food taken={food_taken}");
        let mut game = game_with_a103_played_before_owner_uses(space);
        game.public.accumulations.insert(space, food_taken);
        let before = game.public.players[0].supply.clone();

        game.apply(work(space))
            .expect("the owner can use the food accumulation space");

        assert_food_and_bonus(
            &before,
            &game.public.players[0].supply,
            food_taken,
            expected_bonus,
            &scenario,
        );
        assert!(
            !game.public.accumulations.contains_key(&space),
            "{scenario}: the used accumulation is emptied before its after-worker effect"
        );
    }
}

#[test]
fn a103_ignores_non_food_and_non_accumulation_food_spaces() {
    // A wood accumulation is outside the printed food-accumulation scope.
    let mut forest = game_with_a103_played_before_owner_uses(Space::Forest);
    forest.public.accumulations.insert(Space::Forest, 3);
    let before = forest.public.players[0].supply.clone();
    forest
        .apply(work(Space::Forest))
        .expect("the owner can use Forest");
    let after = &forest.public.players[0].supply;
    assert_eq!(after.wood, before.wood + 3);
    assert_food_and_bonus(&before, after, 0, None, "wood accumulation");

    // Day Laborer gives fixed food, but it is not a food accumulation space.
    let mut day_laborer = game_with_a103_played_before_owner_uses(Space::DayLaborer);
    let before = day_laborer.public.players[0].supply.clone();
    day_laborer
        .apply(work(Space::DayLaborer))
        .expect("the owner can use Day Laborer");
    assert_food_and_bonus(
        &before,
        &day_laborer.public.players[0].supply,
        2,
        None,
        "fixed-food action space",
    );

    // Meeting Place's food pile is not one of the printed food accumulation
    // spaces (and is explicitly excluded by the engine's food matcher).
    let mut meeting_place = game_with_a103_played_before_owner_uses(Space::MeetingPlace);
    meeting_place
        .public
        .accumulations
        .insert(Space::MeetingPlace, 3);
    let before = meeting_place.public.players[0].supply.clone();
    meeting_place
        .apply(work(Space::MeetingPlace))
        .expect("the owner can use Meeting Place");
    assert_food_and_bonus(
        &before,
        &meeting_place.public.players[0].supply,
        3,
        None,
        "Meeting Place food pile",
    );
}

#[test]
fn a103_does_not_reward_another_players_food_accumulation_use() {
    let mut game = game_with_a103_in_player0_hand(2);
    play_a103_from_hand(&mut game);
    assert_eq!(game.public.active_player, 1);
    game.public.accumulations.insert(Space::Fishing, 2);
    let owner_before = game.public.players[0].supply.clone();
    let actor_before = game.public.players[1].supply.clone();

    game.apply(work(Space::Fishing))
        .expect("the other player can use Fishing");

    assert_eq!(game.public.players[0].supply, owner_before);
    assert_food_and_bonus(
        &actor_before,
        &game.public.players[1].supply,
        2,
        None,
        "another player's Fishing use",
    );
}

#[test]
fn a103_is_not_retroactive_to_food_taken_before_play() {
    let mut game = game_with_a103_in_player0_hand(2);
    game.public.accumulations.insert(Space::Fishing, 2);
    let before = game.public.players[0].supply.clone();

    game.apply(work(Space::Fishing))
        .expect("the owner can fish before playing A103");

    assert_food_and_bonus(
        &before,
        &game.public.players[0].supply,
        2,
        None,
        "Fishing before A103 is played",
    );
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == CARD));

    game.apply(work(Space::Forest))
        .expect("the second player can make a filler placement");
    play_a103_from_hand(&mut game);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == CARD));
}

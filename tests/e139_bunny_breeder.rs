//! E139 ウサギ飼い (Bunny Breeder) scenario tests.
//!
//! Printed text (spec `data/bga-card-specs/E139.json`, BGA wiki ?p=2614
//! cross-checked against the Revised Edition Compendium v4.1): choose a
//! future round space and place `(target_round - current_round)` food on
//! it; gain that food at the start of that round.
//!
//! On current main the choice is an explicit play-time selection
//! (`Detail::PlayOccupationWithRoundSpaces`): the engine materializes
//! `CardEffect::OnPlayPlaceFoodOnChosenFutureRound` into
//! `OnPlayPlaceOnRoundSpaces` with the chosen offset as the food amount,
//! and the sibling `StartRoundCollectOwnRoundSpace` collects the delivery
//! at that round's start. These tests drive that production path.

use agricola_re_ai::card_events::dispatch_start_round;
use agricola_re_ai::cards::{
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, RoundCard, RoundSpacePayload, Space};
use agricola_re_ai::pending::PendingDecision;
use std::collections::{BTreeMap, BTreeSet};

fn e139_definition() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E139")
        .expect("E139 must be defined in verified_band_e_cards")
}

fn set_with_e139() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.push(e139_definition());
    set
}

fn hands_with_e139(set: &CardSet) -> Vec<Vec<String>> {
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "E139")
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= 13 && minors.len() >= 14);
    vec![
        [
            vec!["E139".to_owned()],
            occupations[..6].to_vec(),
            minors[..7].to_vec(),
        ]
        .concat(),
        [occupations[6..13].to_vec(), minors[7..14].to_vec()].concat(),
    ]
}

fn game_with_e139(round: u8) -> Game {
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let set = set_with_e139();
    let hands = hands_with_e139(&set);
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0).expect("game setup");
    game.public.round = round;
    game
}

fn play_e139_with_rounds(game: &mut Game, rounds: Vec<u8>) -> Result<(), String> {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationWithRoundSpaces {
            card_id: "E139".to_owned(),
            rounds,
        },
    })
}

#[test]
fn e139_definition_uses_chosen_future_round_vocabulary() {
    let card = e139_definition();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::OnPlayPlaceFoodOnChosenFutureRound,
            CardEffect::StartRoundCollectOwnRoundSpace,
        ]
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
}

#[test]
fn e139_play_schedules_food_and_grants_at_target_round_start() {
    let mut game = game_with_e139(1);
    let food_before = game.public.players[0].supply.food;

    // Play E139 in round 1 choosing round 7 -> 7 - 1 = 6 food scheduled.
    play_e139_with_rounds(&mut game, vec![7]).expect("playing E139 should succeed");

    let owner = &game.public.players[0];
    assert!(
        owner.played_cards.iter().any(|id| id == "E139"),
        "E139 must stay in the played area"
    );
    let deliveries = owner
        .round_space_deliveries
        .get(&7)
        .expect("a delivery must be scheduled on round 7");
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].card_id, "E139");
    assert_eq!(
        deliveries[0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 6,
        }
    );
    assert!(deliveries[0].action.is_none());
    assert_eq!(game.public.players[0].supply.food, food_before);

    // The round-start dispatcher collects this card's own delivery when
    // round 7 opens.
    let set = set_with_e139();
    let mut players = game.public.players.clone();
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    let revealed: Vec<RoundCard> = vec![RoundCard::MajorImprovement];
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        7,
        &used,
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &revealed,
    )
    .expect("round-start dispatch must resolve the collection");
    assert_eq!(players[0].supply.food, food_before + 6);
    assert!(
        !players[0].round_space_deliveries.contains_key(&7),
        "the collected delivery must be consumed"
    );
}

#[test]
fn e139_boundary_adjacent_round_and_invalid_round_rejected() {
    // Minimum valid future round (current + 1) -> 1 food.
    let mut game = game_with_e139(1);
    play_e139_with_rounds(&mut game, vec![2]).expect("round 2 should be valid");
    let deliveries = game.public.players[0]
        .round_space_deliveries
        .get(&2)
        .expect("a delivery must be scheduled on round 2");
    assert_eq!(
        deliveries[0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );

    // The current round, a round past 14, an empty selection before round
    // 14, and more than one chosen round must all be rejected.
    for rounds in [vec![1], vec![15], vec![], vec![3, 7]] {
        let mut game = game_with_e139(1);
        assert!(
            play_e139_with_rounds(&mut game, rounds.clone()).is_err(),
            "selection {rounds:?} must be rejected in round 1"
        );
        assert!(
            game.public.players[0].round_space_deliveries.is_empty(),
            "a rejected selection must schedule nothing"
        );
    }

    // Playing without an explicit selection before round 14 fails closed
    // instead of silently dropping the placement.
    let mut game = game_with_e139(1);
    assert!(
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E139".to_owned(),
            },
        })
        .is_err(),
        "a plain play in round 1 must fail closed"
    );
}

#[test]
fn e139_boundary_round_14_has_no_future_round_noop() {
    // Explicit empty selection in round 14: succeeds, schedules nothing.
    let mut game = game_with_e139(14);
    play_e139_with_rounds(&mut game, vec![]).expect("round 14 empty selection should succeed");
    assert!(game.public.players[0].round_space_deliveries.is_empty());

    // Plain occupation play in round 14: also a successful no-op.
    let mut game = game_with_e139(14);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E139".to_owned(),
        },
    })
    .expect("playing E139 in round 14 should succeed as no-op");
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

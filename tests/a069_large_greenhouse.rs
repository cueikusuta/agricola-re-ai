//! A069 大温室 (Large Greenhouse): on play, schedule one vegetable at the
//! four-, seven-, and nine-round offsets; collect each live marker at that
//! round's start. The tests cover the actual dispatchers, 14-round cutoff,
//! card metadata, play legality, and player-count registration.

use agricola_re_ai::card_events::{dispatch_play, dispatch_start_round};
use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::cards::{
    can_play, verified_band_a_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, CardState, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, RoundCard, RoundSpacePayload, Space};
use agricola_re_ai::registry::{build_default_registry, CardPool};
use std::collections::{BTreeMap, BTreeSet};

fn a069_test_set() -> CardSet {
    let definitions: Vec<_> = verified_band_a_cards()
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A069" | "A099" | "A101"))
        .collect();
    assert_eq!(
        definitions.len(),
        3,
        "A069 and its occupation fixtures exist"
    );
    CardSet { definitions }
}

fn a069_definition() -> CardDefinition {
    a069_test_set()
        .definition("A069")
        .expect("A069 must be defined in band A")
        .clone()
}

fn play_a069_for_dispatch(round: u8) -> (CardSet, Vec<Player>) {
    let set = a069_test_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    // A099/A101 are occupations in the test set and meet A069's printed
    // prerequisite. The A069 card is already in the played zone for dispatch.
    players[0].played_cards = vec!["A099".to_owned(), "A101".to_owned(), "A069".to_owned()];
    let mut cards = CardState::default();
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let used_spaces = BTreeSet::new();

    dispatch_play(
        &set,
        0,
        "A069",
        0,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &card_use_limits,
        &mut pending,
        true,
    )
    .expect("A069 on-play dispatch must schedule its vegetables");
    (set, players)
}

fn start_round(set: &CardSet, players: &mut [Player], round: u8) {
    let mut cards = CardState::default();
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let revealed_round_cards = [RoundCard::MajorImprovement];

    let _ = dispatch_start_round(
        set,
        players,
        &mut cards,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &revealed_round_cards,
    )
    .expect("round-start collection must resolve");
}

fn scheduled_rounds(player: &Player) -> Vec<u8> {
    player
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == "A069"))
        .map(|(round, _)| *round)
        .collect()
}

fn add_occupation_to_played_area(game: &mut Game, card_id: &str) {
    let points = game
        .card_set
        .definition(card_id)
        .expect("occupation definition")
        .points;
    let hand = &mut game.cards.hands[0];
    let index = hand
        .iter()
        .position(|id| id == card_id)
        .unwrap_or_else(|| panic!("{card_id} must be in seat 0's hand"));
    hand.remove(index);
    let player = &mut game.public.players[0];
    player.played_cards.push(card_id.to_owned());
    player.card_points += points;
}

fn game_with_a069_in_hand() -> Game {
    let band_a = verified_band_a_cards();
    let mut definitions = verified_basic_card_set(2)
        .expect("two-player basic set")
        .definitions;
    for id in ["A069", "A099", "A101"] {
        definitions.retain(|card| card.id != id);
        definitions.push(
            band_a
                .iter()
                .find(|card| card.id == id)
                .unwrap_or_else(|| panic!("{id} must exist in band A"))
                .clone(),
        );
    }
    let card_set = CardSet { definitions };

    let occupations: Vec<_> = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let other_occupations: Vec<_> = occupations
        .into_iter()
        .filter(|id| id != "A099" && id != "A101")
        .collect();
    assert!(other_occupations.len() >= 12);
    let mut first_occupations = vec!["A099".to_owned(), "A101".to_owned()];
    first_occupations.extend(other_occupations[..5].iter().cloned());
    let second_occupations = other_occupations[5..12].to_vec();

    let other_minors: Vec<_> = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "A069")
        .map(|card| card.id.clone())
        .collect();
    assert!(other_minors.len() >= 13);
    let mut first_minors = vec!["A069".to_owned()];
    first_minors.extend(other_minors[..6].iter().cloned());
    let second_minors = other_minors[6..13].to_vec();

    let hands = vec![
        [first_occupations, first_minors].concat(),
        [second_occupations, second_minors].concat(),
    ];
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 19,
            additional_action_space_enabled: false,
        },
        card_set,
        hands,
        0,
    )
    .expect("A069 game with explicit two-player hands")
}

#[test]
fn a069_definition_matches_the_cost_prerequisite_and_effect_contract() {
    let set = a069_test_set();
    let card = set.definition("A069").expect("A069 definition");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 2)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.use_limit, None);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.effects.len(), 3);
    assert!(matches!(
        &card.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(2)
        }
    ));

    let CardEffect::OnPlayPlaceOnRoundSpaces {
        targets,
        payloads,
        action,
        from_supply,
    } = &card.effects[1]
    else {
        panic!("A069 must schedule its round-space goods on play");
    };
    assert_eq!(targets, &RoundSpaceTargets::Offsets(vec![4, 7, 9]));
    assert_eq!(
        payloads,
        &vec![RoundSpacePayload::Good {
            good: Good::Vegetable,
            amount: 1,
        }]
    );
    assert!(action.is_none());
    assert!(!*from_supply);
    assert_eq!(card.effects[2], CardEffect::StartRoundCollectOwnRoundSpace);
}

/// A069-normal: the play schedules +4/+7/+9 and the owner receives nothing
/// immediately; only the matching round starts release the vegetables.
#[test]
fn a069_schedules_and_collects_one_vegetable_at_each_live_round_start() {
    let (set, mut players) = play_a069_for_dispatch(3);
    assert_eq!(scheduled_rounds(&players[0]), vec![7, 10, 12]);
    assert_eq!(players[0].supply.vegetable, 0, "no immediate gain");
    assert_eq!(
        players[1].supply.vegetable,
        0,
        "the other player gains nothing"
    );
    for round in [7, 10, 12] {
        let delivery = &players[0].round_space_deliveries[&round][0];
        assert_eq!(delivery.card_id, "A069");
        assert_eq!(
            delivery.payload,
            RoundSpacePayload::Good {
                good: Good::Vegetable,
                amount: 1,
            }
        );
    }

    start_round(&set, &mut players, 6);
    assert_eq!(players[0].supply.vegetable, 0, "no early collection");
    assert_eq!(scheduled_rounds(&players[0]), vec![7, 10, 12]);

    for (round, expected) in [(7, 1), (8, 1), (10, 2), (12, 3), (14, 3)] {
        start_round(&set, &mut players, round);
        assert_eq!(players[0].supply.vegetable, expected, "round {round}");
        assert_eq!(players[1].supply.vegetable, 0, "round {round}, non-owner");
    }
    assert!(scheduled_rounds(&players[0]).is_empty());
}

/// A069-late: at round 8, only the +4 marker is within the 14-round game.
#[test]
fn a069_late_play_discards_targets_after_round_fourteen() {
    let (set, mut players) = play_a069_for_dispatch(8);
    assert_eq!(scheduled_rounds(&players[0]), vec![12]);
    start_round(&set, &mut players, 11);
    assert_eq!(players[0].supply.vegetable, 0);
    start_round(&set, &mut players, 12);
    assert_eq!(players[0].supply.vegetable, 1);
    assert!(scheduled_rounds(&players[0]).is_empty());
}

/// A069-final-round: a round-5 play leaves the +9 marker exactly on round 14.
#[test]
fn a069_round_fourteen_is_a_valid_collection_boundary() {
    let (set, mut players) = play_a069_for_dispatch(5);
    assert_eq!(scheduled_rounds(&players[0]), vec![9, 12, 14]);
    for (round, expected) in [(9, 1), (12, 2), (14, 3)] {
        start_round(&set, &mut players, round);
        assert_eq!(players[0].supply.vegetable, expected, "round {round}");
    }
    assert!(scheduled_rounds(&players[0]).is_empty());
}

/// A069-prerequisite / A069-cost: the real play route rejects one missing
/// occupation or one missing wood without mutating the game, then succeeds at
/// exactly two occupations and two wood.
#[test]
fn a069_engine_play_enforces_occupations_and_wood_cost_transactionally() {
    let mut game = game_with_a069_in_hand();
    game.public.players[0].supply.wood = 2;
    let action = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A069".to_owned(),
        },
    };

    let before_missing_prerequisite = game.state_hash();
    assert!(game.apply(action.clone()).is_err());
    assert_eq!(
        game.state_hash(),
        before_missing_prerequisite,
        "missing prerequisite must not partially play the card"
    );

    add_occupation_to_played_area(&mut game, "A099");
    add_occupation_to_played_area(&mut game, "A101");
    game.public.players[0].supply.wood = 1;
    let before_missing_cost = game.state_hash();
    assert!(game.apply(action.clone()).is_err());
    assert_eq!(
        game.state_hash(),
        before_missing_cost,
        "insufficient wood must not partially play the card"
    );

    game.public.players[0].supply.wood = 2;
    game.apply(action)
        .expect("A069 is legal with two occupations and wood");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A069"));
    assert_eq!(scheduled_rounds(&game.public.players[0]), vec![5, 8, 10]);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
}

/// A069-player-counts: the registry marks the card eligible for 2, 3, and 4
/// players and includes it in each count's experimental pool.
#[test]
fn a069_registry_preserves_two_to_four_player_eligibility() {
    let registry = build_default_registry().expect("default registry builds");
    let registered = registry
        .get_by_external("A069")
        .expect("A069 must be reachable in the default registry");
    let definition = a069_definition();
    assert_eq!(registered.to_card_definition(), definition);

    for players in [2, 3, 4] {
        assert_eq!(
            registered.review.eligibility_at(players),
            Some(Eligibility::Yes),
            "A069 eligibility at {players} players"
        );
        let pool = CardPool::new(&registry, players, true);
        assert!(
            pool.contains(registered.id),
            "A069 must remain available in the {players}-player experimental pool"
        );
        assert_eq!(
            registered.to_card_definition_for_players(players),
            definition,
            "A069 effects must not be removed at {players} players"
        );
    }
}

#[test]
fn a069_can_play_checks_wood_and_occupation_thresholds() {
    let set = a069_test_set();
    let card = set.definition("A069").expect("A069 definition");
    let mut player = Player::new(0, 0);
    player.played_cards.push("A099".to_owned());
    player.supply.wood = 2;
    assert!(
        !can_play(&set, card, &player, 3, 0),
        "one occupation is short"
    );

    player.played_cards.push("A101".to_owned());
    assert!(can_play(&set, card, &player, 3, 0));
    player.supply.wood = 1;
    assert!(!can_play(&set, card, &player, 3, 0), "one wood is short");
}

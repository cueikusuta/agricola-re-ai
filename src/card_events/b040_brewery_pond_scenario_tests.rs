//! B040 醸造所の池 (Brewery Pond) scenarios through real `Game` actions.
//!
//! The printed card text is transcribed in `data/bga-card-base-ledger.csv`;
//! the structured definition is `data/bga-card-specs/B040.json`. Keep the
//! two named accumulation spaces, the two-occupation threshold, the free play,
//! and the post-space timing pinned independently.

use crate::cards::{card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space};

const CARD: &str = "B040";
const SPEC: &str = include_str!("../../data/bga-card-specs/B040.json");

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_b040() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    }
}

fn game_with_b040_in_hand() -> Game {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition(CARD).is_some(),
        "B040 must be available in the two-player card set"
    );

    let mut hands = vec![Vec::new(); 2];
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
            players: 2,
            seed: 40,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("B040 scenario game must be constructible")
}

/// Place two real occupation IDs in the owner's played-card area, keeping the
/// scenario focused on the exact threshold for B040's play requirement.
fn give_owner_two_occupations(game: &mut Game) {
    let occupation_ids: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            id.as_str() != CARD
                && game
                    .card_set
                    .definition(id.as_str())
                    .is_some_and(|definition| definition.kind == CardKind::Occupation)
        })
        .take(2)
        .cloned()
        .collect();
    assert_eq!(
        occupation_ids.len(),
        2,
        "the scenario needs two occupation cards"
    );
    game.cards.hands[0].retain(|id| !occupation_ids.contains(id));
    game.public.players[0].played_cards.extend(occupation_ids);
}

fn assert_play_costless(before: &crate::model::Supply, after: &crate::model::Supply) {
    let mut expected = before.clone();
    expected.food += 1; // Meeting Place's own reward, not a B040 cost or effect.
    assert_eq!(
        after, &expected,
        "B040 has no printed play cost or on-play resource effect; only Meeting Place gives food"
    );
}

fn play_b040_after_two_occupations(game: &mut Game) {
    give_owner_two_occupations(game);
    let before = game.public.players[0].supply.clone();
    game.apply(play_b040())
        .expect("B040 must be playable after exactly two occupations");
    assert_play_costless(&before, &game.public.players[0].supply);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
}

/// After the owner plays B040 at Meeting Place, the other player acts and the
/// owner returns to act on the named accumulation space.
fn game_with_b040_played() -> Game {
    let mut game = game_with_b040_in_hand();
    play_b040_after_two_occupations(&mut game);
    assert_eq!(game.public.active_player, 1);
    game.apply(work(Space::ClayPit))
        .expect("the other player must be able to take a filler action");
    assert_eq!(game.public.active_player, 0);
    game
}

#[test]
fn b040_definition_and_spec_match_the_printed_card() {
    let set = card_set_for_game(2, true);
    let card = set.definition(CARD).expect("B040 definition");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, -1);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::AfterWorkerGainBundle {
                spaces: vec![Space::Fishing, Space::ReedBank],
                goods: vec![(Good::Grain, 1), (Good::Wood, 1)],
            },
        ]
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B040 specification JSON");
    assert_eq!(
        spec["play"]["prerequisites"][0]["predicate"],
        "occupation_count"
    );
    assert_eq!(spec["play"]["prerequisites"][0]["params"]["n"], 2);
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], -1);
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["spaces"],
        serde_json::json!(["fishing", "reed_bank"])
    );
    assert_eq!(spec["effects"][0]["frequency"], "every_use");
    assert_eq!(spec["effects"][0]["snapshot"], "after_event");
}

#[test]
fn b040_requires_two_occupations_and_its_play_is_costless() {
    let mut game = game_with_b040_in_hand();
    let before_failed_play = game.public.players[0].supply.clone();
    assert!(
        game.apply(play_b040()).is_err(),
        "the initial zero-occupation state is below the printed minimum of two"
    );
    assert_eq!(game.public.players[0].supply, before_failed_play);
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));

    // The exact lower boundary succeeds; check every resource to show that no
    // hidden payment is charged when the card is placed.
    give_owner_two_occupations(&mut game);
    let before_valid_play = game.public.players[0].supply.clone();
    game.apply(play_b040())
        .expect("the exact two-occupation boundary must permit B040");
    assert_play_costless(&before_valid_play, &game.public.players[0].supply);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
}

#[test]
fn b040_adds_grain_and_wood_after_fishing_and_reed_bank_payouts() {
    for (space, accumulation, ordinary_good, ordinary_amount) in [
        (Space::Fishing, 3, Good::Food, 3),
        (Space::ReedBank, 2, Good::Reed, 2),
    ] {
        let mut game = game_with_b040_played();
        game.public.accumulations.insert(space, accumulation);
        let before = game.public.players[0].supply.clone();

        game.apply(work(space))
            .unwrap_or_else(|error| panic!("B040 owner can use {space:?}: {error}"));

        let after = &game.public.players[0].supply;
        assert_eq!(
            after.get(ordinary_good),
            before.get(ordinary_good) + ordinary_amount
        );
        assert_eq!(
            after.grain,
            before.grain + 1,
            "{space:?}: printed bonus grain"
        );
        assert_eq!(after.wood, before.wood + 1, "{space:?}: printed bonus wood");
        assert!(!game.public.accumulations.contains_key(&space));
    }
}

#[test]
fn b040_is_limited_to_its_two_named_spaces_and_is_not_retroactive() {
    // Forest is an accumulation space, but is outside the printed Fishing / Reed
    // Bank boundary. Its ordinary wood collection is not a B040 trigger.
    let mut forest_game = game_with_b040_played();
    forest_game.public.accumulations.insert(Space::Forest, 3);
    let before_forest = forest_game.public.players[0].supply.clone();
    forest_game
        .apply(work(Space::Forest))
        .expect("the owner can use Forest");
    let after_forest = &forest_game.public.players[0].supply;
    assert_eq!(after_forest.wood, before_forest.wood + 3);
    assert_eq!(after_forest.grain, before_forest.grain);

    // A qualifying Fishing use before B040 enters play pays only the space's
    // normal accumulation. Playing the card later does not grant a retroactive
    // bonus for that earlier event.
    let mut before_play_game = game_with_b040_in_hand();
    give_owner_two_occupations(&mut before_play_game);
    before_play_game
        .public
        .accumulations
        .insert(Space::Fishing, 3);
    let before_fishing = before_play_game.public.players[0].supply.clone();
    before_play_game
        .apply(work(Space::Fishing))
        .expect("Fishing before B040 is played is a legal action");
    let after_fishing = &before_play_game.public.players[0].supply;
    assert_eq!(after_fishing.food, before_fishing.food + 3);
    assert_eq!(after_fishing.grain, before_fishing.grain);
    assert_eq!(after_fishing.wood, before_fishing.wood);

    // The card can still be played later in the same game; play itself has no
    // retroactive trigger or hidden cost.
    before_play_game.public.active_player = 0;
    let before_card_play = before_play_game.public.players[0].supply.clone();
    before_play_game
        .apply(play_b040())
        .expect("the owner can play B040 after the earlier Fishing use");
    assert_play_costless(
        &before_card_play,
        &before_play_game.public.players[0].supply,
    );
}

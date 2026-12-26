//! E160 Kelp Gatherer (Issue #3333): whenever another player uses the
//! Fishing accumulation space, that player gains 1 extra Food and the card
//! owner gains 1 Vegetable. The owner's own Fishing use and other players'
//! use of any other space must not fire.
//!
//! Authority for the printed text / trigger is the ledger row in
//! data/bga-card-base-ledger.csv (card_text for E160) recorded in
//! data/bga-card-specs/E160.json (third-party BGA wiki cross-check, not
//! official Lookout verification) and the contract cases E160-other /
//! E160-owner in data/bga-card-tests/E160.json. These tests drive the real
//! Game::apply path (worker placement -> after-worker hooks ->
//! collect_other_player_reaction_rules), not only the reaction evaluator.
//!
//! E160's ledger eligibility is unknown, so it is absent from the deal pool
//! (CardPool requires Eligibility::Yes). The fixture therefore builds a
//! small valid CardSet from verified_band_e_cards() plus inert fillers,
//! following the A095 fixture pattern, instead of the full catalog (which
//! contains cards with no active 2-player effects and fails validation).

use agricola_re_ai::cards::{
    verified_band_e_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::other_player_reactions::OtherPlayerReactionCardKind;

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn e160() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E160")
        .expect("E160 must be defined in verified_band_e_cards")
}

/// Inert filler so the set satisfies CardSet::validate's
/// seven-cards-per-kind-per-player floor.
fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("E160_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: match kind {
            CardKind::Occupation => vec![],
            CardKind::MinorImprovement => vec![(Good::Wood, 1)],
            CardKind::MultiType => vec![],
        },
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn e160_set() -> CardSet {
    let mut definitions = vec![e160()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2).expect("the E160 test set must be valid");
    set
}

/// 2-player game with E160 in seat 0's hand, played via Lessons,
/// mirroring tests/c145_forest_reviewer.rs. After the occupation
/// play it is seat 1's turn.
fn opened() -> Game {
    let players = 2usize;
    let set = e160_set();
    let mut hands = vec![vec![]; players];
    for (kind, card, owner) in [
        (CardKind::Occupation, "E160", 0usize),
        (CardKind::MinorImprovement, "E160_FILLER_1_0", 1usize),
    ] {
        let mut ids = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != card)
            .map(|c| c.id.clone());
        for (index, hand) in hands.iter_mut().enumerate() {
            if index == owner {
                hand.push(card.to_owned());
            }
            hand.extend(ids.by_ref().take(7 - usize::from(index == owner)));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E160".into(),
        },
    })
    .unwrap();
    assert!(game.public.players[0]
        .played_cards
        .contains(&"E160".to_string()));
    game
}

#[test]
fn e160_definition_matches_ledger_identity_and_reaction_kind() {
    let def = e160();
    assert_eq!(def.kind, CardKind::Occupation);
    assert!(def.cost.is_empty(), "ledger cost is none");
    assert_eq!(def.points, 0, "ledger printed_points is 0");
    assert_eq!(
        def.effects,
        vec![CardEffect::OtherPlayerReactionCard {
            kind: OtherPlayerReactionCardKind::E160KelpGatherer,
        }]
    );
}

#[test]
fn e160_other_player_fishing_grants_food_to_actor_and_vegetable_to_owner() {
    let mut game = opened();
    game.public.accumulations.insert(Space::Fishing, 0);
    assert_eq!(game.public.active_player, 1);
    let owner_veg_before = game.public.players[0].supply.vegetable;
    let actor_food_before = game.public.players[1].supply.food;
    let owner_food_before = game.public.players[0].supply.food;

    game.apply(collect(Space::Fishing)).unwrap();

    // Fishing held 0 food, so the actor's +1 is exactly the E160 grant.
    assert_eq!(game.public.players[1].supply.food, actor_food_before + 1);
    assert_eq!(
        game.public.players[0].supply.vegetable,
        owner_veg_before + 1
    );
    assert_eq!(game.public.players[0].supply.food, owner_food_before);
}

#[test]
fn e160_owner_own_fishing_does_not_fire() {
    let mut game = opened();
    // Seat 1 burns its turn, returning the turn to the owner (seat 0).
    game.apply(collect(Space::GrainSeeds)).unwrap();
    assert_eq!(game.public.active_player, 0);
    game.public.accumulations.insert(Space::Fishing, 0);
    let owner_veg_before = game.public.players[0].supply.vegetable;
    let owner_food_before = game.public.players[0].supply.food;

    game.apply(collect(Space::Fishing)).unwrap();

    // Fishing held 0 food: any E160 grant would show up here.
    assert_eq!(game.public.players[0].supply.vegetable, owner_veg_before);
    assert_eq!(game.public.players[0].supply.food, owner_food_before);
}

#[test]
fn e160_other_player_non_fishing_space_does_not_fire() {
    let mut game = opened();
    assert_eq!(game.public.active_player, 1);
    let owner_veg_before = game.public.players[0].supply.vegetable;
    let actor_food_before = game.public.players[1].supply.food;

    game.apply(collect(Space::Forest)).unwrap();

    assert_eq!(game.public.players[0].supply.vegetable, owner_veg_before);
    assert_eq!(game.public.players[1].supply.food, actor_food_before);
}

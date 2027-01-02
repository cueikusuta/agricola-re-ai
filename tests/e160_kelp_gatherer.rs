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
    card_set_for_game, verified_band_e_cards, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::other_player_reactions::OtherPlayerReactionCardKind;
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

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

fn assert_save_load_matches(game: &Game) {
    let saved = game.save_value().expect("save_value succeeds");
    let loaded = Game::load_value(&saved).expect("load_value succeeds");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(
        loaded.public.players[0].supply.vegetable,
        game.public.players[0].supply.vegetable
    );
    assert_eq!(
        loaded.public.players[1].supply.food,
        game.public.players[1].supply.food
    );
    assert_eq!(
        loaded.public.reaction_execution_guard,
        game.public.reaction_execution_guard
    );
    assert_eq!(loaded.save_value().expect("re-save succeeds"), saved);
}

#[test]
fn e160_unplayed_in_hand_does_not_fire() {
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
        1,
    )
    .unwrap();
    game.public.accumulations.insert(Space::Fishing, 0);
    let owner_veg_before = game.public.players[0].supply.vegetable;
    let actor_food_before = game.public.players[1].supply.food;

    game.apply(collect(Space::Fishing)).unwrap();

    assert_eq!(game.public.players[0].supply.vegetable, owner_veg_before);
    assert_eq!(game.public.players[1].supply.food, actor_food_before);
}

#[test]
fn e160_multiple_rounds_and_accumulated_food_grant_each_time_with_save_replay() {
    let mut game = opened();
    let owner_veg_before = game.public.players[0].supply.vegetable;
    let owner_food_before = game.public.players[0].supply.food;
    let actor_food_before = game.public.players[1].supply.food;

    // Round 1: other player uses Fishing with 1 food piled -> +2 food, owner +1 veg.
    assert_eq!(game.public.active_player, 1);
    game.apply(collect(Space::Fishing)).unwrap();
    assert_eq!(game.public.players[1].supply.food, actor_food_before + 2);
    assert_eq!(
        game.public.players[0].supply.vegetable,
        owner_veg_before + 1
    );
    assert_eq!(game.public.players[0].supply.food, owner_food_before);
    assert!(game
        .public
        .reaction_execution_guard
        .has_executed("r1-t0-p1"));
    assert_save_load_matches(&game);

    // Finish round 1.
    game.apply(collect(Space::GrainSeeds)).unwrap();
    game.apply(collect(Space::Forest)).unwrap();
    assert_eq!(game.public.round, 2);
    assert!(game.public.reaction_execution_guard.is_empty());

    // Round 2: Fishing refilled to 1 -> other player gets +2 food, owner +1 veg (total +2).
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
    game.apply(collect(Space::ClayPit)).unwrap();
    assert_eq!(game.public.active_player, 1);
    let actor_food_r2 = game.public.players[1].supply.food;
    game.apply(collect(Space::Fishing)).unwrap();
    assert_eq!(game.public.players[1].supply.food, actor_food_r2 + 2);
    assert_eq!(
        game.public.players[0].supply.vegetable,
        owner_veg_before + 2
    );
    assert_eq!(game.public.players[0].supply.food, owner_food_before);
    assert!(game
        .public
        .reaction_execution_guard
        .has_executed("r2-t0-p1"));
    assert_save_load_matches(&game);

    // Finish round 2.
    game.apply(collect(Space::ReedBank)).unwrap();
    game.apply(collect(Space::DayLaborer)).unwrap();
    assert_eq!(game.public.round, 3);

    // Round 3: owner's own Fishing grants only the 1 accumulated food and no vegetable.
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
    game.apply(collect(Space::Fishing)).unwrap();
    assert_eq!(game.public.players[0].supply.food, owner_food_before + 1);
    assert_eq!(
        game.public.players[0].supply.vegetable,
        owner_veg_before + 2
    );
    assert_save_load_matches(&game);
}

#[test]
fn e160_fires_after_other_player_fishing_pauses_for_d073_without_blocking_next_worker() {
    let d073 = card_set_for_game(2, true)
        .definition("D073")
        .expect("D073 must be in the 2p implemented pool")
        .clone();
    let mut definitions = vec![e160(), d073];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2).expect("E160+D073 test set must be valid");
    let mut hands = vec![vec![]; 2];
    for (kind, card, owner) in [
        (CardKind::Occupation, "E160", 0usize),
        (CardKind::MinorImprovement, "D073", 1usize),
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
            players: 2,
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
    assert_eq!(game.public.active_player, 1);
    // Earn the wood and occupation prerequisite through recorded placements.
    game.apply(collect(Space::Forest)).unwrap();
    game.apply(collect(Space::GrainSeeds)).unwrap();
    game.apply(collect(Space::DayLaborer)).unwrap();
    game.apply(collect(Space::ClayPit)).unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E160_FILLER_0_6".into(),
        },
    })
    .unwrap();
    game.apply(collect(Space::ReedBank)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D073".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&3));
    let food = game.public.players[1].supply.food;
    assert_save_load_matches(&game);
    let owner_veg_before = game.public.players[0].supply.vegetable;
    let owner_food_before = game.public.players[0].supply.food;
    let actor_grain_before = game.public.players[1].supply.grain;

    let tr = game.apply_with_decisions(collect(Space::Fishing)).unwrap();
    let Transition::Paused(decision) = tr else {
        panic!("D073 on Fishing must pause before post-worker reactions complete");
    };
    assert!(matches!(
        &decision.kind,
        PendingKind::SpendResource {
            source_card,
            options,
            optional: true,
        } if source_card == "D073" && options.len() == 2
    ));

    assert_eq!(game.public.players[1].supply.food, food + 3);
    assert_eq!(game.public.players[0].supply.vegetable, owner_veg_before);
    assert!(game.public.reaction_execution_guard.is_empty());

    let mut declined = game.clone();
    assert_eq!(
        declined
            .resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
            .unwrap(),
        Transition::Completed
    );
    assert_eq!(declined.public.players[1].supply.food, food + 4);
    assert_eq!(declined.public.players[1].supply.grain, actor_grain_before);
    assert_eq!(
        declined.public.players[0].supply.vegetable,
        owner_veg_before + 1
    );
    assert_eq!(declined.public.players[0].supply.food, owner_food_before);
    assert!(declined
        .public
        .reaction_execution_guard
        .has_executed("r3-t0-p1"));
    assert!(!declined
        .public
        .reaction_execution_guard
        .has_executed("r3-t1-p1"));
    assert!(declined.validate().is_ok());
    assert_save_load_matches(&declined);
    declined.apply(collect(Space::Forest)).unwrap();
    assert_eq!(declined.public.active_player, 1);

    // Buy one grain for one food.
    let mut bought = game;
    assert_eq!(
        bought
            .resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(0),
            })
            .unwrap(),
        Transition::Completed
    );
    assert_eq!(bought.public.players[1].supply.food, food + 3);
    assert_eq!(
        bought.public.players[1].supply.grain,
        actor_grain_before + 1
    );
    assert_eq!(
        bought.public.players[0].supply.vegetable,
        owner_veg_before + 1
    );
    assert_eq!(bought.public.players[0].supply.food, owner_food_before);
    assert!(bought
        .public
        .reaction_execution_guard
        .has_executed("r3-t0-p1"));
    assert!(!bought
        .public
        .reaction_execution_guard
        .has_executed("r3-t1-p1"));
    assert!(bought.validate().is_ok());
    assert_save_load_matches(&bought);
}

#[test]
fn e160_three_player_other_seats_grant_individually_and_non_actor_unchanged() {
    let players = 3usize;
    let mut definitions = vec![e160()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..21 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(players)
        .expect("3p E160 test set must be valid");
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
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
    let p0_veg = game.public.players[0].supply.vegetable;
    let p1_food = game.public.players[1].supply.food;
    let p2_food = game.public.players[2].supply.food;
    let p2_veg = game.public.players[2].supply.vegetable;

    // Seat 1 uses Fishing: seat 1 +2 food, seat 0 +1 veg, seat 2 unchanged.
    assert_eq!(game.public.active_player, 1);
    game.apply(collect(Space::Fishing)).unwrap();
    assert_eq!(game.public.players[1].supply.food, p1_food + 2);
    assert_eq!(game.public.players[0].supply.vegetable, p0_veg + 1);
    assert_eq!(game.public.players[2].supply.food, p2_food);
    assert_eq!(game.public.players[2].supply.vegetable, p2_veg);

    // Finish round 1.
    game.apply(collect(Space::Forest)).unwrap();
    game.apply(collect(Space::GrainSeeds)).unwrap();
    game.apply(collect(Space::ClayPit)).unwrap();
    game.apply(collect(Space::ReedBank)).unwrap();
    assert_eq!(game.public.round, 2);

    // Round 2: seat 2 uses Fishing (pile = 1) -> seat 2 +2 food, seat 0 +1 veg (total +2), seat 1 unchanged.
    game.apply(collect(Space::ClayPit)).unwrap();
    game.apply(collect(Space::Forest)).unwrap();
    assert_eq!(game.public.active_player, 2);
    let p1_food_r2 = game.public.players[1].supply.food;
    let p1_veg_r2 = game.public.players[1].supply.vegetable;
    let p2_food_r2 = game.public.players[2].supply.food;
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
    game.apply(collect(Space::Fishing)).unwrap();
    assert_eq!(game.public.players[2].supply.food, p2_food_r2 + 2);
    assert_eq!(game.public.players[0].supply.vegetable, p0_veg + 2);
    assert_eq!(game.public.players[1].supply.food, p1_food_r2);
    assert_eq!(game.public.players[1].supply.vegetable, p1_veg_r2);
    assert_save_load_matches(&game);
}

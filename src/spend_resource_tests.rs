//! Full-engine integration tests for the `operation: spend_resource` shared
//! foundation (`CardEffect::SpendResource`, `PendingKind::SpendResource`,
//! `ChainStep::BeforePostWork`) and the four verified cards built on it:
//! - B123 屋根付け (Roof Ballaster)
//! - A168 動物訓練士 (Animal Teacher)
//! - B017 森林鋤 (Forest Plow)
//! - E018 種子図鑑 (Seed Almanac)

use std::sync::Arc;

use crate::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_e_cards, CardDefinition,
    CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Animal, Config, Game, Space, Tile};
use crate::pending::{PendingKind, PendingResolution, Transition};
use crate::registry::{build_default_registry, card_set_from_pool, CardPool};

const TARGET_CARDS: [&str; 4] = ["A168", "B017", "B123", "E018"];

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("SPEND_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn game_with_target_cards(players: usize, seed: u64) -> Game {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, players, true);
    let mut card_set = card_set_from_pool(&registry, &pool);

    let mut targets = verified_band_a_cards();
    targets.extend(verified_band_b_cards());
    targets.extend(verified_band_e_cards());
    targets.retain(|c| TARGET_CARDS.contains(&c.id.as_str()));

    for card in targets {
        if players < 4
            && card.effects.iter().any(|e| {
                matches!(
                    e,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(n)
                    } if usize::from(*n) > players
                )
            })
        {
            continue;
        }
        if !card_set.definitions.iter().any(|c| c.id == card.id) {
            card_set.definitions.push(card);
        }
    }

    let needed = players * 7;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .count();
        for i in count..needed {
            card_set.definitions.push(filler_card(kind, i));
        }
    }
    card_set.validate(players).expect("card set validates");
    let mut game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    game
}

fn ensure_in_hand(game: &mut Game, player: usize, card_id: &str) {
    assert!(
        game.card_set.definitions.iter().any(|c| c.id == card_id),
        "card {card_id} must exist in card_set"
    );
    for h in &mut game.cards.hands {
        h.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    game.cards.hands[player].push(card_id.to_owned());
}

fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
    for h in &mut game.cards.hands {
        h.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    let played = &mut game.public.players[player].played_cards;
    if !played.iter().any(|id| id == card_id) {
        played.push(card_id.to_owned());
    }
}

fn add_blank_card(game: &mut Game, player: usize, kind: CardKind, id: &str) -> String {
    let mut next_set = (*game.card_set).clone();
    next_set.definitions.push(CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });
    game.card_set = Arc::new(next_set);
    game.cards.hands[player].push(id.to_owned());
    id.to_owned()
}

fn first_hand_card_of_kind(game: &Game, player: usize, kind: CardKind, exclude: &str) -> String {
    game.cards.hands[player]
        .iter()
        .find(|id| {
            id.as_str() != exclude
                && game
                    .card_set
                    .definitions
                    .iter()
                    .any(|c| c.id == **id && c.kind == kind)
        })
        .cloned()
        .expect("player has matching card in hand")
}

fn field_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

fn apply_interactive(game: &mut Game, action: Action) -> Result<Transition, String> {
    game.apply_with_plans(action, None, None, &SimpleHarvestDetails)
}

// =========================================================================
// 1. B123 屋根付け (Roof Ballaster)
// =========================================================================

#[test]
fn b123_accept_pays_one_food_and_gains_stone_per_room() {
    let mut game = game_with_target_cards(2, 101);
    ensure_in_hand(&mut game, 0, "B123");
    // Give player 0 two extra rooms (total 4 rooms) and 3 food.
    game.public.players[0].farm[10].tile = Tile::Room;
    game.public.players[0].farm[11].tile = Tile::Room;
    assert_eq!(game.public.players[0].rooms(), 4);
    game.public.players[0].supply.food = 3;
    game.public.players[0].supply.stone = 0;

    let transition = apply_interactive(
        &mut game,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B123".to_owned(),
            },
        },
    )
    .expect("playing B123 pauses for optional spend");
    assert!(matches!(transition, Transition::Paused(_)));

    match &game.pending().expect("pending exists").kind {
        PendingKind::SpendResource {
            source_card,
            optional,
            options,
            ..
        } => {
            assert_eq!(source_card, "B123");
            assert!(*optional);
            assert_eq!(options.len(), 1);
        }
        other => panic!("expected SpendResource pending, got {other:?}"),
    }

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
            plow_site_indices: vec![],
            animal_plan: None,
        })
        .expect("accepting B123 resolves cleanly");
    assert_eq!(resumed, Transition::Completed);
    assert!(game.pending().is_none());
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "1 food paid for B123"
    );
    assert_eq!(
        game.public.players[0].supply.stone, 4,
        "1 stone gained per room (4 rooms)"
    );
}

#[test]
fn b123_decline_leaves_food_and_stone_unchanged() {
    let mut game = game_with_target_cards(2, 102);
    ensure_in_hand(&mut game, 0, "B123");
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.stone = 1;

    let transition = apply_interactive(
        &mut game,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B123".to_owned(),
            },
        },
    )
    .expect("playing B123 pauses");
    assert!(matches!(transition, Transition::Paused(_)));

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: None,
            plow_site_indices: vec![],
            animal_plan: None,
        })
        .expect("declining B123 succeeds");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.stone, 1);
}

#[test]
fn b123_skips_pause_when_player_has_no_food_after_occupation_fee() {
    let mut game = game_with_target_cards(2, 103);
    ensure_in_hand(&mut game, 0, "B123");
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.stone = 0;

    let transition = apply_interactive(
        &mut game,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B123".to_owned(),
            },
        },
    )
    .expect("playing B123 with 0 food completes without pause");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending().is_none());
    assert_eq!(game.public.players[0].supply.stone, 0);
}

// =========================================================================
// 2. A168 動物訓練士 (Animal Teacher)
// =========================================================================

#[test]
fn a168_does_not_trigger_on_own_play_turn_then_triggers_on_subsequent_lessons() {
    let mut game = game_with_target_cards(4, 201);
    ensure_in_hand(&mut game, 0, "A168");
    let second_occ = add_blank_card(&mut game, 0, CardKind::Occupation, "A168_BLANK_OCC_1");
    game.public.players[0].supply.food = 5;

    // Playing A168 on Lessons must NOT trigger A168 on the same turn.
    let play_res = apply_interactive(
        &mut game,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A168".to_owned(),
            },
        },
    )
    .expect("playing A168 completes without self-triggering");
    assert_eq!(play_res, Transition::Completed);
    assert!(game.pending().is_none());

    // Subsequent ExtraLessons use by player 0 triggers A168.
    game.public.active_player = 0;
    game.public.used.remove(&Space::ExtraLessons);
    let food_before = game.public.players[0].supply.food;
    let trigger_res = apply_interactive(
        &mut game,
        Action {
            space: Space::ExtraLessons,
            detail: Detail::PlayOccupation {
                card_id: second_occ,
            },
        },
    )
    .expect("subsequent ExtraLessons triggers A168");
    assert!(matches!(trigger_res, Transition::Paused(_)));

    match &game.pending().expect("pending exists").kind {
        PendingKind::SpendResource {
            source_card,
            options,
            ..
        } => {
            assert_eq!(source_card, "A168");
            assert_eq!(options.len(), 3, "sheep (0f), boar (1f), cattle (2f)");
        }
        other => panic!("expected SpendResource pending for A168, got {other:?}"),
    }

    // Choose option 2: Cattle for 2 food (ExtraLessons fee for 2nd occupation is 1 food,
    // plus 2 food for cattle = 3 food spent total).
    let resumed = game
        .resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(2),
            plow_site_indices: vec![],
            animal_plan: None,
        })
        .expect("buying cattle via A168 succeeds");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
    assert_eq!(game.public.players[0].supply.food, food_before - 3);
}

#[test]
fn a168_rejects_unaffordable_boar_or_cattle_but_allows_free_sheep() {
    let mut game = game_with_target_cards(4, 202);
    move_to_played(&mut game, 0, "A168");
    let occ = add_blank_card(&mut game, 0, CardKind::Occupation, "A168_BLANK_OCC_2");
    // 1 food pays the 2nd occupation fee on Lessons, leaving 0 food for A168.
    game.public.players[0].supply.food = 1;

    let res = apply_interactive(
        &mut game,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: occ },
        },
    )
    .expect("Lessons triggers A168 even at 0 remaining food because sheep costs 0");
    assert!(matches!(res, Transition::Paused(_)));
    assert_eq!(game.public.players[0].supply.food, 0);

    // Trying to buy Boar (1 food) or Cattle (2 food) with 0 food must fail cleanly.
    assert!(
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(1),
            plow_site_indices: vec![],
            animal_plan: None,
        })
        .is_err(),
        "boar requires 1 food"
    );
    assert!(
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(2),
            plow_site_indices: vec![],
            animal_plan: None,
        })
        .is_err(),
        "cattle requires 2 food"
    );

    // Buying Sheep (0 food) succeeds.
    let resumed = game
        .resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
            plow_site_indices: vec![],
            animal_plan: None,
        })
        .expect("free sheep succeeds at 0 food");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
}

// =========================================================================
// 3. B017 森林鋤 (Forest Plow)
// =========================================================================

#[test]
fn b017_pays_two_wood_onto_used_accumulation_space_and_plows_field() {
    let mut game = game_with_target_cards(2, 301);
    move_to_played(&mut game, 0, "B017");
    game.public.players[0].supply.wood = 0;
    assert_eq!(
        game.public.accumulations.get(&Space::Forest).copied(),
        Some(3)
    );
    let fields_before = field_count(&game, 0);

    let res = apply_interactive(
        &mut game,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
    )
    .expect("Forest triggers B017");
    assert!(matches!(res, Transition::Paused(_)));

    // After taking Forest's 3 wood, player has 3 wood and Forest has 0.
    assert_eq!(game.public.players[0].supply.wood, 3);
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0),
        0
    );

    let valid_sites = match &game.pending().expect("pending exists").kind {
        PendingKind::SpendResource {
            source_card,
            trigger_space,
            valid_plow_sites,
            ..
        } => {
            assert_eq!(source_card, "B017");
            assert_eq!(*trigger_space, Some(Space::Forest));
            assert!(!valid_plow_sites.is_empty());
            valid_plow_sites.clone()
        }
        other => panic!("expected SpendResource pending for B017, got {other:?}"),
    };

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
            plow_site_indices: vec![0],
            animal_plan: None,
        })
        .expect("accepting B017 plows 1 field and deposits 2 wood on Forest");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(field_count(&game, 0), fields_before + 1);
    assert!(matches!(
        game.public.players[0].farm[valid_sites[0]].tile,
        Tile::Field { .. }
    ));
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "3 wood taken - 2 wood paid = 1 wood"
    );
    assert_eq!(
        game.public.accumulations.get(&Space::Forest).copied(),
        Some(2),
        "paid 2 wood is placed back onto Forest for the next visitor"
    );
}

#[test]
fn b017_does_not_trigger_on_non_wood_space_or_when_wood_under_two() {
    let mut game = game_with_target_cards(2, 302);
    move_to_played(&mut game, 0, "B017");
    game.public.players[0].supply.wood = 5;

    // ClayPit is not a wood accumulation space.
    let clay_res = apply_interactive(
        &mut game,
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
    )
    .expect("ClayPit completes without B017 trigger");
    assert_eq!(clay_res, Transition::Completed);

    // Forest with only 1 wood total after collecting cannot pay 2 wood.
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 0;
    game.public.accumulations.insert(Space::Forest, 1);
    let poor_res = apply_interactive(
        &mut game,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
    )
    .expect("Forest with 1 wood total skips B017 pause");
    assert_eq!(poor_res, Transition::Completed);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0),
        0
    );
}

// =========================================================================
// 4. E018 種子図鑑 (Seed Almanac)
// =========================================================================

#[test]
fn e018_requires_four_occupations_does_not_self_trigger_and_plows_on_later_minor() {
    let mut game = game_with_target_cards(2, 401);
    ensure_in_hand(&mut game, 0, "E018");
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.food = 3;

    // With fewer than 4 occupations, E018 cannot be played.
    assert!(
        apply_interactive(
            &mut game,
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E018".to_owned(),
                },
            },
        )
        .is_err(),
        "E018 requires 4 occupations"
    );

    // Give player 0 four played occupations.
    for _ in 0..4 {
        let occ_id = first_hand_card_of_kind(&game, 0, CardKind::Occupation, "E018");
        move_to_played(&mut game, 0, &occ_id);
    }

    // Playing E018 itself must NOT trigger E018.
    let play_e018 = apply_interactive(
        &mut game,
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E018".to_owned(),
            },
        },
    )
    .expect("playing E018 with 4 occupations and 1 reed succeeds without self-trigger");
    assert_eq!(play_e018, Transition::Completed);
    assert_eq!(game.public.players[0].supply.reed, 0);

    // Add a clean 0-cost minor improvement to test E018 triggering on a later minor.
    let mut next_set = (*game.card_set).clone();
    next_set.definitions.push(CardDefinition {
        use_limit: None,
        id: "E018_TEST_MINOR".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });
    game.card_set = Arc::new(next_set);
    game.cards.hands[0].push("E018_TEST_MINOR".to_owned());
    game.public.active_player = 0;
    game.public.used.remove(&Space::MeetingPlace);
    let fields_before = field_count(&game, 0);
    let food_before = game.public.players[0].supply.food;

    let play_next = apply_interactive(
        &mut game,
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E018_TEST_MINOR".to_owned(),
            },
        },
    )
    .expect("playing a subsequent minor triggers E018");
    assert!(matches!(play_next, Transition::Paused(_)));

    match &game.pending().expect("pending exists").kind {
        PendingKind::SpendResource {
            source_card,
            valid_plow_sites,
            ..
        } => {
            assert_eq!(source_card, "E018");
            assert!(!valid_plow_sites.is_empty());
        }
        other => panic!("expected SpendResource pending for E018, got {other:?}"),
    }

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
            plow_site_indices: vec![0],
            animal_plan: None,
        })
        .expect("accepting E018 pays 1 food and plows 1 field");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(field_count(&game, 0), fields_before + 1);
    // MeetingPlace gives Starting Player (0 food), then E018 spends 1 food -> food_before - 1.
    assert_eq!(game.public.players[0].supply.food, food_before - 1);
}

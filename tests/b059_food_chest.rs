//! Integration tests for B059 食料箱 (Food Chest) through the real engine paths.
//!
//! Covered per Issue #492 and `data/bga-card-specs/B059.json` / `data/bga-card-tests/B059.json`:
//! 1. Registry reachability (`build_default_registry` resolves B059 with cost 1 wood, 0 VP)
//! 2. Major Improvement space (`Space::MajorImprovement` + `Detail::PlayMinor`) grants 4 food
//! 3. Meeting Place (`Space::MeetingPlace` + `Detail::PlayMinor`) grants 2 food
//! 4. Family Growth (`Space::FamilyGrowthWithRoom` + `Detail::GrowWithMinor`) grants 2 food
//! 5. Non-triggering on subsequent spaces once B059 is already in play
//! 6. Save/load resume and full action-log replay reproduce exact state hash and food without double grant

use agricola_re_ai::cards::{verified_band_b_cards, verified_basic_card_set, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::registry::build_default_registry;

fn b059_definition() -> agricola_re_ai::cards::CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|c| c.id == "B059")
        .expect("B059 must be defined in verified_band_b_cards")
}

fn set_with_b059() -> CardSet {
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.push(b059_definition());
    set
}

fn relocate_b059(game: &mut Game, into_play: bool) {
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B059");
    }
    game.cards.undealt.retain(|id| id != "B059");
    if into_play {
        game.public.players[0].played_cards.push("B059".to_owned());
    } else {
        game.cards.hands[0].push("B059".to_owned());
    }
}

fn hands_with_b059(set: &CardSet) -> Vec<Vec<String>> {
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B059")
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= 14 && minors.len() >= 13);

    let mut seat_zero = occupations[..7].to_vec();
    seat_zero.push("B059".to_owned());
    seat_zero.extend_from_slice(&minors[..6]);
    let seat_one = [occupations[7..14].to_vec(), minors[6..13].to_vec()].concat();
    vec![seat_zero, seat_one]
}

#[test]
fn b059_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("B059")
        .expect("B059 must be registered (band B pool)");
    let definition = registry
        .get(card_id)
        .expect("registered B059 resolves")
        .to_card_definition();
    assert_eq!(definition.kind, CardKind::MinorImprovement);
    assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
    assert_eq!(definition.points, 0);
}

/// B059-normal: playing Food Chest on the Major Improvement space grants 4 food.
#[test]
fn b059_major_improvement_space_grants_4_food() {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let mut game = Game::with_cards(config, set).unwrap();
    game.start_round().unwrap();
    if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
        game.public.revealed.push(RoundCard::MajorImprovement);
    }
    relocate_b059(&mut game, false);
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("B059 play via Major Improvement space");

    let p = &game.public.players[0];
    assert_eq!(
        p.supply.food, 4,
        "Major Improvement space must grant 4 food"
    );
    assert_eq!(p.supply.wood, 0, "cost 1 wood must be paid");
    assert!(p.played_cards.iter().any(|id| id == "B059"));
    assert!(!game.cards.hands[0].iter().any(|id| id == "B059"));
}

/// B059-other: playing Food Chest on Meeting Place grants 2 food.
#[test]
fn b059_meeting_place_grants_2_food() {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let mut game = Game::with_cards(config, set).unwrap();
    game.start_round().unwrap();
    relocate_b059(&mut game, false);
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("B059 play via Meeting Place");

    let p = &game.public.players[0];
    assert_eq!(p.supply.food, 2, "Meeting Place must grant 2 food");
    assert_eq!(p.supply.wood, 0, "cost 1 wood must be paid");
    assert!(p.played_cards.iter().any(|id| id == "B059"));
}

/// B059-family-growth: playing Food Chest via Family Growth + GrowWithMinor grants 2 food.
#[test]
fn b059_family_growth_with_minor_grants_2_food() {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let mut game = Game::with_cards(config, set).unwrap();
    game.start_round().unwrap();
    if !game
        .public
        .revealed
        .contains(&RoundCard::FamilyGrowthWithRoom)
    {
        game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    }
    relocate_b059(&mut game, false);
    game.public.active_player = 0;
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;
    let initial_family = game.public.players[0].family;

    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("B059 play via FamilyGrowthWithRoom + GrowWithMinor");

    let p = &game.public.players[0];
    assert_eq!(p.family, initial_family + 1, "family must grow by 1");
    assert_eq!(p.supply.food, 2, "GrowWithMinor must grant 2 food");
    assert_eq!(p.supply.wood, 0, "cost 1 wood must be paid");
    assert!(p.played_cards.iter().any(|id| id == "B059"));
}

/// Once B059 is already in play, taking other action spaces must not trigger it again.
#[test]
fn b059_does_not_retrigger_on_other_spaces() {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let mut game = Game::with_cards(config, set).unwrap();
    game.start_round().unwrap();
    relocate_b059(&mut game, true);
    game.public.active_player = 0;
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("DayLaborer action must succeed");

    assert_eq!(
        game.public.players[0].supply.food, 2,
        "DayLaborer must grant only its own 2 food, not re-trigger B059"
    );
}

/// Pure-action game playing B059 on Major Improvement: save/load resume and
/// full action-log replay reproduce the exact state hash and food count without
/// granting B059's on-play food a second time.
#[test]
fn b059_resume_and_replay_no_double_grant() {
    let config = Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let hands = hands_with_b059(&set);
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with B059 in seat 0's hand");

    // Round 1 (seed 2 reveals Fencing): seat 0 collects wood on Forest, then takes DayLaborer.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("R1 seat 0 Forest");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("R1 seat 1 ClayPit");
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("R1 seat 0 DayLaborer");
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("R1 seat 1 ReedBank");

    // Round 2 (seed 2 reveals MajorImprovement): seat 0 plays B059 on MajorImprovement (+4 food).
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    let food_before = game.public.players[0].supply.food;
    let wood_before = game.public.players[0].supply.wood;

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("R2 seat 0 plays B059 on MajorImprovement");

    let expected_food = food_before + 4;
    assert_eq!(game.public.players[0].supply.food, expected_food);
    assert_eq!(game.public.players[0].supply.wood, wood_before - 1);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059"));

    let expected_hash = game.state_hash();

    let loaded = Game::load_json(&game.save_json().expect("save B059 game"))
        .expect("saved B059 game must resume");
    assert_eq!(
        loaded.state_hash(),
        expected_hash,
        "resume must reproduce state hash"
    );
    assert_eq!(
        loaded.public.players[0].supply.food, expected_food,
        "resume must not double-grant B059 food"
    );

    let replayed = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("recorded B059 game must replay");
    assert_eq!(
        replayed.state_hash(),
        expected_hash,
        "replay must reproduce state hash"
    );
    assert_eq!(
        replayed.public.players[0].supply.food, expected_food,
        "replay must not double-grant B059 food"
    );
}

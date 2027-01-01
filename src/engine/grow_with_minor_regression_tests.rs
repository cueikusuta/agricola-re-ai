use super::*;
use crate::cards::{play, verified_basic_card_set, CardDefinition, CardKind};
use crate::model::{Config, RoundCard, Space};

fn setup_game_with_fgwr() -> (Game, usize) {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(Config::default(), set).unwrap();
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    game.public.players[0].farm[1].tile = Tile::Room;
    (game, 0)
}

fn setup_game_with_modest() -> (Game, usize) {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 123,
            additional_action_space_enabled: true,
        },
        set,
    )
    .unwrap();
    game.public.round = 1;
    game.public.players[0].farm[1].tile = Tile::Room;
    (game, 0)
}

fn add_b010_to_hand(game: &mut Game) {
    game.cards.hands[0].push("B010".to_string());
    game.cards.undealt.retain(|id| id != "B010");
}

fn give_b010_resources(player: &mut Player) {
    player.supply.wood = 3;
    player.supply.food = 3;
}

#[test]
fn grow_with_minor_family_grows_and_card_plays() {
    let (mut game, pid) = setup_game_with_fgwr();
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[pid]);
    let initial_family = game.public.players[pid].family;
    let initial_newborns = game.public.players[pid].newborns;
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(result.is_ok(), "apply should succeed: {:?}", result);
    assert_eq!(
        game.public.players[pid].family,
        initial_family + 1,
        "family should grow 2 to 3"
    );
    assert_eq!(
        game.public.players[pid].newborns,
        initial_newborns + 1,
        "newborns should increase"
    );
    assert!(
        game.public.players[pid]
            .played_cards
            .contains(&"B010".to_string()),
        "B010 should be played"
    );
}

#[test]
fn grow_with_minor_err_no_room() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(Config::default(), set).unwrap();
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[0]);
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(result.is_err(), "should fail with no room: {:?}", result);
    assert_eq!(result.unwrap_err(), "family growth not permitted");
    assert!(
        !game.public.used.contains(&Space::FamilyGrowthWithRoom),
        "worker not consumed on Err"
    );
}

#[test]
fn grow_with_minor_err_family_five() {
    let (mut game, pid) = setup_game_with_fgwr();
    game.public.players[pid].family = 5;
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[pid]);
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(result.is_err(), "should fail at family 5: {:?}", result);
    assert_eq!(result.unwrap_err(), "family growth not permitted");
    assert!(!game.public.used.contains(&Space::FamilyGrowthWithRoom));
}

#[test]
fn grow_with_minor_err_card_set_disabled() {
    let mut game = Game::new(Config::default());
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    game.public.players[0].farm[1].tile = Tile::Room;
    game.cards.hands[0].push("B010".to_string());
    give_b010_resources(&mut game.public.players[0]);
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(
        result.is_err(),
        "should fail with disabled card set: {:?}",
        result
    );
    assert_eq!(
        result.unwrap_err(),
        "card set not enabled for GrowWithMinor"
    );
    assert!(!game.public.used.contains(&Space::FamilyGrowthWithRoom));
}

#[test]
fn grow_with_minor_err_unknown_card() {
    let (mut game, pid) = setup_game_with_fgwr();
    give_b010_resources(&mut game.public.players[pid]);
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "NONEXISTENT".into(),
        },
    };
    let result = game.apply(action);
    assert!(
        result.is_err(),
        "should fail with unknown card: {:?}",
        result
    );
    assert!(!game.public.used.contains(&Space::FamilyGrowthWithRoom));
}

#[test]
fn grow_with_minor_err_validate_action_matches() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(Config::default(), set).unwrap();
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[0]);
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.validate_action(&action);
    assert!(
        result.is_err(),
        "validate_action should also reject no-room case"
    );
    assert_eq!(result.unwrap_err(), "family growth not permitted");
}

#[test]
fn grow_with_minor_b010_order_card_played_same_action_no_room() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(Config::default(), set).unwrap();
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[0]);
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(
        result.is_err(),
        "B010 played same action should not provide room: {:?}",
        result
    );
    assert_eq!(result.unwrap_err(), "family growth not permitted");
    assert!(!game.public.used.contains(&Space::FamilyGrowthWithRoom));
}

#[test]
fn grow_with_minor_b010_order_preplayed_allows_growth() {
    // (c) PREVIOUSLY played B010 DOES provide room (existing behavior preserved)
    // Use verified_basic_card_set which has the full 14 cards per player (7 occupations + 7 minors)
    // Seed-independent setup (PR #385 review R-P1-2): the seed search
    // adopted whichever seed first seats B010 in player 0's hand, and
    // that seed's start player shifted with this batch's card-set
    // composition (the apply then landed on the B010-less opponent).
    // Hands are forced and seat 0 is the explicit start player instead.
    let set = verified_basic_card_set(2).unwrap();
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let seat0_occ: Vec<String> = occs.iter().take(7).cloned().collect();
    let mut seat0_minor = vec!["B010".to_string(), "A063".to_string()];
    seat0_minor.extend(
        minors
            .iter()
            .filter(|id| *id != "B010" && *id != "A063")
            .take(5)
            .cloned(),
    );
    let seat1_occ: Vec<String> = occs
        .iter()
        .filter(|id| !seat0_occ.contains(id))
        .take(7)
        .cloned()
        .collect();
    let seat1_minor: Vec<String> = minors
        .iter()
        .filter(|id| !seat0_minor.contains(id))
        .take(7)
        .cloned()
        .collect();
    assert_eq!(
        (seat0_occ.len(), seat0_minor.len()),
        (7, 7),
        "seat 0 must hold seven occupations and seven minors"
    );
    assert_eq!(
        (seat1_occ.len(), seat1_minor.len()),
        (7, 7),
        "seat 1 must hold seven occupations and seven minors"
    );
    let config = Config {
        players: 2,
        seed: 1,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config,
        set.clone(),
        vec![
            [seat0_occ, seat0_minor].concat(),
            [seat1_occ, seat1_minor].concat(),
        ],
        0,
    )
    .expect("forced hands must build a valid game");
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    // Give player 0 resources to play B010 (wood3, food3)
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.food = 3;
    // Pre-play B010 using the play function directly on the player
    // play() will validate and remove the card from the hand
    let mut hand = game.cards.hands[0].clone();
    play(
        &set,
        &mut hand,
        &mut game.public.players[0],
        "B010",
        CardKind::MinorImprovement,
        0,
        0,
    )
    .unwrap();
    game.cards.hands[0] = hand;
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.food = 3;
    // Now use a DIFFERENT minor (A063) for GrowWithMinor
    // A063 is in verified_extra_simple_cards which is part of verified_basic_card_set
    // Add A063 to hand if not already there
    if !game.cards.hands[0].contains(&"A063".to_string()) {
        if let Some(idx) = game.cards.undealt.iter().position(|id| id == "A063") {
            game.cards.hands[0].push(game.cards.undealt.remove(idx));
        } else {
            game.cards.hands[0].push("A063".to_string());
        }
    }
    game.public.players[0].supply.stone = 2; // A063 costs wood2 stone2

    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "A063".into(),
        },
    };
    let result = game.apply(action);

    assert!(
        result.is_ok(),
        "pre-played B010 should allow growth: {:?}",
        result
    );
    assert_eq!(game.public.players[0].family, 3, "family should grow to 3");
    assert_eq!(game.public.players[0].newborns, 1);
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A063".to_string()));
}

#[test]
fn modest_family_growth_round_gate_still_works() {
    let (mut game, pid) = setup_game_with_modest();
    game.public.round = 4;
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[pid]);
    let action = Action {
        space: Space::ModestFamilyGrowth,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(
        result.is_err(),
        "ModestFamilyGrowth before round 5 should fail: {:?}",
        result
    );
    assert_eq!(
        result.unwrap_err(),
        "modest family growth is only available from round 5"
    );
    assert!(!game.public.used.contains(&Space::ModestFamilyGrowth));
}

/// P2-6 (engine path): A025 Bassinet — the owner may enter the FIRST
/// non-accumulating space occupied by exactly one person, once per round.
/// Occupied spaces are otherwise illegal, so without the flag this action
/// is rejected; accumulating spaces never qualify; start_round resets it.
#[test]
fn a025_bassinet_engine_enters_first_single_occupied_space_once_per_round() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("A025".to_string());

    // Opponent occupies two NON-accumulating single-person spaces:
    // DayLaborer (pool index 4) then GrainSeeds (pool index 5). Fishing is
    // accumulating and never qualifies for Bassinet.
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_ok());
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    assert_eq!(
        game.public.space_occupants.get(&Space::GrainSeeds).copied(),
        Some(1)
    );

    // Only the FIRST qualifying space (DayLaborer) is enterable by player 0.
    game.public.active_player = 0;
    let legal = game.legal_spaces();
    assert!(legal.contains(&Space::DayLaborer));
    assert!(!legal.contains(&Space::GrainSeeds));
    // GrainSeeds is not first: entering it is rejected even though the flag
    // is still unused.
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_err());
    assert!(!game.public.players[0].bassinet_first_occupied_used);
    // Entering DayLaborer consumes the once-per-round ability.
    assert!(game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_ok());
    assert!(game.public.players[0].bassinet_first_occupied_used);
    // GrainSeeds stays illegal after the ability is used this round.
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_err());

    // Round start resets the flag and the occupancy tracker.
    game.start_round().unwrap();
    assert!(!game.public.players[0].bassinet_first_occupied_used);
    assert!(game.public.space_occupants.is_empty());
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    assert!(game.public.players[0].bassinet_first_occupied_used);
}

/// Review Round 1 P1 (fix card t_d3205aae): A025 self-share rejection.
/// The Bassinet covers a space occupied by exactly one OTHER player
/// (「他のプレイヤーが1人で使っている場合」); when the owner's own worker is
/// the single occupant, the base rule (one space may not be used twice in
/// a work phase) stands and the second worker is rejected: no DayLaborer
/// food, no occupant change, the once-per-round ability stays unused.
#[test]
fn a025_bassinet_self_share_rejected() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("A025".to_string());

    // Player 0 places FIRST on DayLaborer: the single occupant is the
    // Bassinet owner themselves.
    let food_before = game.public.players[0].supply.food;
    assert!(game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_ok());
    let food_after_first = game.public.players[0].supply.food;
    assert_eq!(
        game.public.space_occupants.get(&Space::DayLaborer).copied(),
        Some(1)
    );
    assert_eq!(
        game.public
            .space_occupant_owner
            .get(&Space::DayLaborer)
            .copied(),
        Some(0)
    );

    // The owner's second worker may NOT share the space they occupy
    // themselves.
    game.public.active_player = 0;
    assert!(!game.legal_spaces().contains(&Space::DayLaborer));
    assert!(game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_err());
    // No double +2 food, no extra occupant, ability not consumed.
    assert_eq!(game.public.players[0].supply.food, food_after_first);
    assert_ne!(game.public.players[0].supply.food, food_before);
    assert_eq!(
        game.public.space_occupants.get(&Space::DayLaborer).copied(),
        Some(1)
    );
    assert!(!game.public.players[0].bassinet_first_occupied_used);
}

/// Review Round 1 P1 (fix card t_d3205aae): A026 self-share rejection.
/// `occupied_by_others: true` — the Sleeping Corner ignores an occupation
/// by ANOTHER player only; re-entering the Wish-for-Children space the
/// owner's own worker already occupies is rejected and the family does
/// not grow twice in one work phase.
#[test]
fn a026_sleeping_corner_self_share_rejected() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 11,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    // Reveal FamilyGrowthWithRoom in round 2 (revealed.len() must equal
    // round, and revealed + hidden must stay 14).
    game.hidden_round_deck
        .retain(|&c| c != RoundCard::FamilyGrowthWithRoom);
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 2;
    // Four rooms for player 0 so the room-cap check alone cannot reject
    // the second growth — the rejection must come from the self-share
    // gate (family 2 -> 3 is legal, a second 3 -> 4 would be too).
    for cell in [1, 2, 3, 4] {
        game.public.players[0].farm[cell].tile = Tile::Room;
    }
    game.public.players[0].played_cards.push("A026".to_string());
    game.public.players[0].has_sleeping_corner = true;

    // Player 0 places FIRST on FamilyGrowthWithRoom: family 2 -> 3.
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_ok());
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthWithRoom)
            .copied(),
        Some(1)
    );
    assert_eq!(
        game.public
            .space_occupant_owner
            .get(&Space::FamilyGrowthWithRoom)
            .copied(),
        Some(0)
    );

    // The owner's second worker may NOT share the space they occupy
    // themselves: family stays 3.
    game.public.active_player = 0;
    assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_err());
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthWithRoom)
            .copied(),
        Some(1)
    );
}

/// P1-4 (engine path): A025 "first" is CHRONOLOGICAL — the first
/// non-accumulating space actually USED this work phase, not the first in
/// `space_pool` order. Accumulating spaces (Fishing) never qualify as the
/// target and never consume the slot.
#[test]
fn a025_bassinet_engine_chronological_first_used_space() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 23,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("A025".to_string());

    // Opponent uses GrainSeeds (pool index 5) FIRST, then DayLaborer
    // (pool index 4). Chronologically GrainSeeds is "the first used",
    // despite DayLaborer ranking earlier in space_pool order.
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    assert!(game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_ok());
    assert_eq!(
        game.public.space_occupants.get(&Space::DayLaborer).copied(),
        Some(1)
    );
    assert_eq!(
        game.public.space_occupants.get(&Space::GrainSeeds).copied(),
        Some(1)
    );
    assert_eq!(
        game.public.first_non_accum_space_used,
        Some(Space::GrainSeeds)
    );

    // Only GrainSeeds (chronologically first) is enterable by player 0.
    game.public.active_player = 0;
    let legal = game.legal_spaces();
    assert!(legal.contains(&Space::GrainSeeds));
    assert!(!legal.contains(&Space::DayLaborer));
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    assert!(game.public.players[0].bassinet_first_occupied_used);
    assert!(game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .is_err());

    // Round start clears the chronological record too.
    game.start_round().unwrap();
    assert_eq!(game.public.first_non_accum_space_used, None);
}

/// P1-4 (engine path): A025 ignores accumulating spaces when finding the
/// first used space. Fishing used first does not become the target;
/// GrainSeeds used next does.
#[test]
fn a025_bassinet_engine_accumulating_space_never_target() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 29,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("A025".to_string());

    // Fishing (accumulating) first, GrainSeeds second — both occupied by
    // the opponent with exactly 1 person. The active player auto-advances
    // after each placement, so force it back to the opponent before the
    // second one: the Bassinet target must be occupied by ANOTHER player
    // (a self-occupancy is the base rule's double use, not a share).
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .is_ok());
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    assert_eq!(
        game.public
            .space_occupant_owner
            .get(&Space::GrainSeeds)
            .copied(),
        Some(1)
    );
    assert_eq!(
        game.public.first_non_accum_space_used,
        Some(Space::GrainSeeds)
    );

    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .is_ok());
    assert!(game.public.players[0].bassinet_first_occupied_used);
    // Fishing stays illegal (used, not the bassinet target).
    assert!(game
        .apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .is_err());
}

/// P2-6 / P3-7 (engine path): A026 Sleeping Corner covers both Wish for
/// Children spaces — FamilyGrowthWithRoom ("Basic Wish for Children", room
/// required) and FamilyGrowthNoRoom ("Urgent Wish for Children"). The
/// engine-specific extra space ModestFamilyGrowth is a different action
/// space and is intentionally NOT covered.
#[test]
fn a026_sleeping_corner_engine_wish_for_children_only() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 11,
            additional_action_space_enabled: true,
        },
        set,
    )
    .unwrap();
    game.public.revealed.push(RoundCard::MajorImprovement);
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.revealed.push(RoundCard::Fencing);
    game.public.revealed.push(RoundCard::GrainUtilization);
    game.public.round = 5;
    // Keep the 14-card invariant: init drew 1 card during start_round,
    // we pushed 4 more to revealed, so remove those 4 from hidden deck.
    for c in [
        RoundCard::MajorImprovement,
        RoundCard::FamilyGrowthWithRoom,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
    ] {
        game.hidden_round_deck.retain(|&deck_c| deck_c != c);
    }

    // Both players need rooms > family to use family growth spaces.
    // Player 0 also needs 2 grain fields to play A026 (prerequisite).
    for p in game.public.players.iter_mut().take(2) {
        p.farm[1].tile = Tile::Room;
        p.farm[2].tile = Tile::Room;
        p.farm[3].tile = Tile::Room;
    }
    game.public.players[0].farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[5].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].supply.wood = 1; // A026 cost

    // Force A026 into player 0's hand (idempotent: avoid duplicates if
    // the random deal already gave it to someone).
    if !game.cards.hands[0].iter().any(|id| id == "A026") {
        game.cards.hands[0].push("A026".to_string());
    }
    game.cards.undealt.retain(|id| id != "A026");
    for hand in game.cards.hands.iter_mut().skip(1) {
        hand.retain(|id| id != "A026");
    }
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A026".to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("A026 engine play failed: {e}"));
    assert!(game.public.players[0].has_sleeping_corner);

    // Opponent occupies the Wish-for-Children space.
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_ok());
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthWithRoom)
            .copied(),
        Some(1)
    );

    // Player 0 shares the occupied Wish-for-Children space.
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_ok());
    assert_eq!(game.public.players[0].family, 3);

    // Sleeping Corner does NOT cover ModestFamilyGrowth.
    // Manually occupy ModestFamilyGrowth for player 1 (bypassing apply
    // to avoid round-deck validation complexity in this test).
    game.public.used.insert(Space::ModestFamilyGrowth);
    *game
        .public
        .space_occupants
        .entry(Space::ModestFamilyGrowth)
        .or_default() += 1;
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::ModestFamilyGrowth,
            detail: Detail::None,
        })
        .is_err());
}

/// P2-6 (engine path): A085 Homekeeper — exactly one clay or stone room
/// orthogonally adjacent to both a field and a pasture holds one more
/// person; a wood house or a non-adjacent room grants nothing.
#[test]
fn a085_homekeeper_engine_extra_capacity() {
    // Unit-level: homekeeper_extra_capacity itself.
    let mut p = Player::new(0, 0);
    p.farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    p.farm[1].tile = Tile::Room;
    p.farm[2].tile = Tile::Pasture { id: 1 };
    assert_eq!(p.homekeeper_extra_capacity(), 0); // no Homekeeper
    p.has_homekeeper = true;
    assert_eq!(p.homekeeper_extra_capacity(), 0); // wood house: rooms are wood
    p.house = House::Clay;
    assert_eq!(p.homekeeper_extra_capacity(), 1); // clay room next to field+pasture
    p.farm[6].tile = Tile::Room;
    p.farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p.farm[8].tile = Tile::Pasture { id: 2 };
    assert_eq!(p.homekeeper_extra_capacity(), 1); // still exactly one room counted

    // A085-not-triggered contract: a clay room touching a field but no
    // pasture grants nothing — the negative case a wooden house alone
    // does not cover.
    p.farm[2].tile = Tile::Empty;
    p.farm[8].tile = Tile::Empty;
    assert_eq!(p.homekeeper_extra_capacity(), 0);

    // Engine path: rooms == family, no spare room -> Homekeeper makes the
    // difference. Cell 1's neighbors are [0, 2, 6]: field at 0, pasture at 2.
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 13,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    {
        let p0 = &mut game.public.players[0];
        p0.house = House::Clay;
        p0.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p0.farm[1].tile = Tile::Room;
        p0.farm[2].tile = Tile::Pasture { id: 1 };
        p0.farm[5].tile = Tile::Empty; // clear default Room at cell 5
        p0.farm[6].tile = Tile::Room; // adjacent to cell 1 (neighbors [0,2,6])
                                      // Register the pasture so validate_player_state passes.
        p0.pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![2],
            animal: None,
            quantity: 0,
        });
        p0.fences = crate::model::pasture_border(&[2usize]);
        // farm layout: rooms [1,6] connected, field [0], pasture [2]
        // cell 1's neighbors [0,2,6]: field at 0, pasture at 2 → Homekeeper qualifies
        assert_eq!(p0.rooms(), 2);
        assert_eq!(p0.family, 2);
    }
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_err()); // no spare room, no Homekeeper yet
    game.public.players[0].has_homekeeper = true;
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_ok()); // 2 rooms + 1 Homekeeper capacity > 2 family
    assert_eq!(game.public.players[0].family, 3);
}

/// P2-6 (engine path): A087 Conservator — wooden house may be renovated
/// directly to stone at the usual stone renovation cost; without it wood ->
/// clay first, clay -> stone as before.
#[test]
fn a087_conservator_engine_wood_to_stone_renovation() {
    let set = verified_basic_card_set(2).unwrap();
    // With Conservator: play via the engine (Lessons -> PlayOccupation ->
    // Before phase -> handle_passive sets has_conservator).
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 17,
            additional_action_space_enabled: false,
        },
        set.clone(),
    )
    .unwrap();
    game.cards.hands[0].push("A087".to_string());
    game.cards.undealt.retain(|id| id != "A087");
    game.public.active_player = 0;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    assert!(game
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A087".to_string(),
            },
        })
        .is_ok());
    assert!(game.public.players[0].has_conservator);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].rooms(), 2);
    game.public.players[0].supply.stone = 2;
    game.public.players[0].supply.reed = 1; // renovate costs 1 reed
    game.public.active_player = 0; // reset active player after first apply advanced it
    let action = Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    };
    assert!(game.apply(action.clone()).is_ok());
    assert_eq!(game.public.players[0].house, House::Stone);
    assert_eq!(game.public.players[0].supply.stone, 0); // 2 rooms at stone cost

    // Without Conservator: wood -> clay first (normal clay-house path).
    let mut game2 = Game::with_cards(
        Config {
            players: 2,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set.clone(),
    )
    .unwrap();
    {
        let p0 = &mut game2.public.players[0];
        p0.supply.clay = 2;
        p0.supply.reed = 1; // renovate costs 1 reed
        assert!(!p0.has_conservator);
    }
    game2.public.active_player = 0;
    game2.public.revealed.push(RoundCard::HouseRedevelopment);
    assert!(game2.apply(action.clone()).is_ok());
    let p0 = &mut game2.public.players[0];
    assert_eq!(p0.house, House::Clay);
    assert_eq!(p0.supply.clay, 0);
}

/// A026 contract (A026-not-triggered): Sleeping Corner covers only the
/// Wish-for-Children space. An occupied Farmland stays closed even to the
/// card owner, so the contract's negative setup is instantiated directly.
#[test]
fn a026_sleeping_corner_engine_occupied_farmland_stays_closed() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 59,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.players[0].played_cards.push("A026".to_string());

    // Opponent occupies Farmland (plow) with exactly one person.
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 4 },
        })
        .is_ok());
    assert_eq!(
        game.public.space_occupants.get(&Space::Farmland).copied(),
        Some(1)
    );

    // A026 does not extend to Farmland, so the owner cannot share it.
    game.public.active_player = 0;
    assert!(!game.legal_spaces().contains(&Space::Farmland));
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 6 },
        })
        .is_err());
}

/// Reveal `card` as the round-`round` round card while keeping
/// `revealed.len() == round` and the 14-card deck invariant, whatever the
/// seeded first reveal drew. Already-revealed cards stay revealed and `card`
/// ends up last, so it is the current round's card.
fn reveal_round_card_at(game: &mut Game, card: RoundCard, round: u8) {
    assert!((1..=14).contains(&round));
    game.public.revealed.retain(|&c| c != card);
    game.hidden_round_deck.retain(|&c| c != card);
    // The card existed exactly once, so the deck now holds 13 cards.
    assert_eq!(
        game.public.revealed.len() + game.hidden_round_deck.len(),
        13
    );
    let fill_to = round as usize - 1;
    let have = game.public.revealed.len();
    if have > fill_to {
        // Too many cards already revealed for this target round: return the
        // excess cards to the hidden deck.
        let excess = have - fill_to;
        let returned: Vec<RoundCard> = game.public.revealed.drain(..excess).collect();
        game.hidden_round_deck.extend(returned);
    } else {
        for _ in 0..(fill_to - have) {
            let filler = game
                .hidden_round_deck
                .pop()
                .expect("round deck holds enough filler cards");
            game.public.revealed.push(filler);
        }
    }
    game.public.revealed.push(card);
    game.public.round = round;
    assert_eq!(game.public.revealed.len(), round as usize);
    assert_eq!(
        game.public.revealed.len() + game.hidden_round_deck.len(),
        14
    );
}

/// Put `card_id` into `seat`'s hand exactly once, removing it from every
/// other hand and from the undealt pool (mirrors the other A026 tests).
fn force_card_to_hand(game: &mut Game, seat: usize, card_id: &str) {
    if !game.cards.hands[seat].iter().any(|id| id == card_id) {
        game.cards.hands[seat].push(card_id.to_string());
    }
    game.cards.undealt.retain(|id| id != card_id);
    for (i, hand) in game.cards.hands.iter_mut().enumerate() {
        if i != seat {
            hand.retain(|id| id != card_id);
        }
    }
}

/// A026 scenario (cost payment + not-triggered): the printed cost is exactly
/// 1 wood and the prerequisite is 2 grain fields — both gates fail closed
/// through the engine play path, and a successful play charges precisely the
/// printed cost.
#[test]
fn a026_scenario_cost_payment_and_prerequisite_gate() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 47,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    reveal_round_card_at(&mut game, RoundCard::MajorImprovement, 1);
    force_card_to_hand(&mut game, 1, "A026");

    // Not-triggered: only ONE grain field, but the wood to pay — the play is
    // refused before anything is charged.
    game.public.players[1].supply.wood = 1;
    game.public.players[1].farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A026".to_string(),
            },
        })
        .is_err());
    assert_eq!(game.public.players[1].supply.wood, 1);
    assert!(game.cards.hands[1].iter().any(|id| id == "A026"));
    assert!(!game.public.players[1].has_sleeping_corner);

    // Cost gate: player 0 has BOTH grain fields (and the usual rooms at
    // cells 1-3) but 0 wood.
    force_card_to_hand(&mut game, 0, "A026");
    game.public.players[0].farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[5].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[0].farm[2].tile = Tile::Room;
    game.public.players[0].farm[3].tile = Tile::Room;
    game.public.players[0].supply.wood = 0;
    game.public.active_player = 0;
    assert!(game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A026".to_string(),
            },
        })
        .is_err());
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.cards.hands[0].iter().any(|id| id == "A026"));
    assert!(!game.public.players[0].has_sleeping_corner);

    // Payment: with 1 wood available the play succeeds and consumes exactly
    // that wood.
    game.public.players[0].supply.wood = 1;
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A026".to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("A026 play should succeed: {e}"));
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0].has_sleeping_corner);
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A026".to_string()));
    assert!(!game.cards.hands[0].iter().any(|id| id == "A026"));
}

/// A026 scenario (timing): the occupied Basic Wish for Children space stays
/// closed while the card is unplayed, and playing A026 mid-work-phase opens
/// it even though the opponent occupied it BEFORE the card hit the table
/// (the effect reads live state, so occupation/play order does not matter).
#[test]
fn a026_scenario_opens_after_play_for_earlier_occupation() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 53,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    reveal_round_card_at(&mut game, RoundCard::FamilyGrowthWithRoom, 2);
    reveal_round_card_at(&mut game, RoundCard::MajorImprovement, 2);

    // Player 1 will hold A026: two grain fields for the prerequisite, one
    // wood for the cost, and spare rooms so the later growth is legal.
    force_card_to_hand(&mut game, 1, "A026");
    game.public.players[1].supply.wood = 1;
    game.public.players[1].farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[1].farm[5].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    for cell in [1, 2, 3] {
        game.public.players[1].farm[cell].tile = Tile::Room;
    }
    // Player 0 needs a free room to take the Basic Wish space first.
    for cell in [1, 2, 3] {
        game.public.players[0].farm[cell].tile = Tile::Room;
    }

    // The opponent occupies the Wish-for-Children space first.
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap_or_else(|e| panic!("P0 should occupy FamilyGrowthWithRoom: {e}"));
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthWithRoom)
            .copied(),
        Some(1)
    );

    // BEFORE the card is played the space stays closed for the cardless P1.
    game.public.active_player = 1;
    assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .is_err());
    assert_eq!(game.public.players[1].family, 2);

    // Playing A026 mid-phase flips exactly that gate.
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A026".to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("A026 play should succeed: {e}"));
    assert!(game.public.players[1].has_sleeping_corner);
    assert_eq!(game.public.players[1].supply.wood, 0);
    game.public.active_player = 1;
    assert!(game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));

    // AFTER the play the same occupation no longer blocks P1.
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap_or_else(|e| panic!("A026 should allow sharing FamilyGrowthWithRoom: {e}"));
    assert_eq!(game.public.players[1].family, 3);
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthWithRoom)
            .copied(),
        Some(2)
    );
}

/// A026 scenario (scope + boundary): the printed 「子供がほしい」のアクション
/// スペースはすべて covers BOTH wish spaces — the Basic one and the Urgent
/// one (FamilyGrowthNoRoom, rounds 12-13) — while non-wish spaces stay
/// outside the card's scope. The Urgent Wish share also proves the no-room
/// growth that space is printed for: the holder's housing is completely
/// full when the share happens.
#[test]
fn a026_scenario_urgent_wish_covered_and_scope_boundaries() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 61,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    reveal_round_card_at(&mut game, RoundCard::MajorImprovement, 12);
    reveal_round_card_at(&mut game, RoundCard::FamilyGrowthWithRoom, 12);
    reveal_round_card_at(&mut game, RoundCard::FamilyGrowthNoRoom, 12);
    // P1 keeps one spare worker (family 3 / quota 3) so round 12's work
    // phase is still open after the four placements below — otherwise the
    // final placement would end the round and clear the occupancy ledger
    // before the crowded-state assertions can observe it.
    game.public.players[1].family = 3;
    game.public.work_quota = vec![2, 3];

    // Player 0 plays A026 for real (2 grain fields + 1 wood). The housing
    // stays exactly full — the two starting rooms for a family of two — so
    // the Basic Wish space can never open for the holder in this game.
    force_card_to_hand(&mut game, 0, "A026");
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].supply.wood = 1;
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A026".to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("A026 play should succeed: {e}"));
    assert!(game.public.players[0].has_sleeping_corner);
    assert_eq!(game.public.players[0].supply.wood, 0);

    // The opponent occupies a non-wish space (Farmland) and the Urgent Wish
    // space, one worker each.
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 4 },
    })
    .unwrap_or_else(|e| panic!("P1 should plow Farmland: {e}"));
    assert_eq!(
        game.public.space_occupants.get(&Space::Farmland).copied(),
        Some(1)
    );
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .unwrap_or_else(|e| panic!("P1 should take FamilyGrowthNoRoom: {e}"));
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthNoRoom)
            .copied(),
        Some(1)
    );
    // The owner cannot re-enter their own occupied space (base double-use
    // rule — the occupied_by_others condition rejects a self-share here too).
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthNoRoom,
            detail: Detail::None,
        })
        .is_err());

    // Housing is full (2 rooms / family 2): the Basic Wish space stays
    // closed even though it is revealed and unoccupied, while the Urgent
    // Wish share with one other occupant grows WITHOUT a free room.
    game.public.active_player = 0;
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].family, 2);
    assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
    assert!(game.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
    game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .unwrap_or_else(|e| panic!("A026 should allow sharing FamilyGrowthNoRoom: {e}"));
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].rooms(), 2);

    // With TWO occupants the Urgent Wish closes again (the printed effect
    // names one other player's family piece, not a crowd), and the apply
    // gate refuses the crowded share too.
    game.public.active_player = 0;
    assert_eq!(
        game.public
            .space_occupants
            .get(&Space::FamilyGrowthNoRoom)
            .copied(),
        Some(2)
    );
    assert!(!game.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
    assert!(game
        .apply(Action {
            space: Space::FamilyGrowthNoRoom,
            detail: Detail::None,
        })
        .is_err());

    // Boundary: the occupied non-wish Farmland stays closed for the A026
    // holder even with the flag active and exactly one other occupant.
    assert!(!game.legal_spaces().contains(&Space::Farmland));
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 6 },
        })
        .is_err());
}

/// A025 contract (A025-normal / A025-crowded): the Bassinet target is the
/// Farmland space itself. Used first this work phase and occupied by
/// exactly one other player, the owner may share it; occupied by two, the
/// space stays closed even for a player whose Bassinet is still unused.
#[test]
fn a025_bassinet_engine_farmland_contract_shared_or_crowded() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 31,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    // Both seats hold the Bassinet, so the crowded half proves the refusal
    // comes from the occupant count and not from a missing card.
    game.public.players[0].played_cards.push("A025".to_string());
    game.public.players[1].played_cards.push("A025".to_string());

    // The opponent uses Farmland FIRST: it becomes the chronologically
    // first non-accumulating space, occupied by exactly one player.
    game.public.active_player = 1;
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        })
        .is_ok());
    assert_eq!(
        game.public.first_non_accum_space_used,
        Some(Space::Farmland)
    );
    assert_eq!(
        game.public.space_occupants.get(&Space::Farmland).copied(),
        Some(1)
    );

    // A025-normal: the owner may enter that exactly-once-occupied space.
    game.public.active_player = 0;
    assert!(game.legal_spaces().contains(&Space::Farmland));
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .is_ok());
    assert!(game.public.players[0].bassinet_first_occupied_used);
    assert_eq!(
        game.public.space_occupants.get(&Space::Farmland).copied(),
        Some(2)
    );

    // A025-crowded: with two occupants the space is no longer shareable.
    // The opponent's second worker is refused and nothing changes.
    game.public.active_player = 1;
    assert!(!game.legal_spaces().contains(&Space::Farmland));
    assert!(game
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 3 },
        })
        .is_err());
    assert!(!game.public.players[1].bassinet_first_occupied_used);
    assert_eq!(
        game.public.space_occupants.get(&Space::Farmland).copied(),
        Some(2)
    );
    assert!(matches!(game.public.players[1].farm[3].tile, Tile::Empty));
}

/// A087 contract (A087-boundary): Conservator skips the clay stage, but the
/// usual stone renovation cost still applies. The contract's implied house
/// has three rooms (three stone), so two stone are refused and nothing is
/// spent; three stone complete the direct wood-to-stone move.
#[test]
fn a087_conservator_engine_three_room_stone_cost_boundary() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 43,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    // Play the occupation through the engine so has_conservator is set by
    // the passive handler, not by hand.
    if !game.cards.hands[0].iter().any(|id| id == "A087") {
        game.cards.hands[0].push("A087".to_string());
    }
    game.cards.undealt.retain(|id| id != "A087");
    for hand in game.cards.hands.iter_mut().skip(1) {
        hand.retain(|id| id != "A087");
    }
    game.public.active_player = 0;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A087".to_string(),
        },
    })
    .unwrap();
    assert!(game.public.players[0].has_conservator);

    // Grow the wooden house to three rooms: cell 10 touches the room at 5.
    game.public.players[0].farm[10].tile = Tile::Room;
    assert_eq!(game.public.players[0].rooms(), 3);

    let renovate = Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    };

    // A087-boundary: two stone cannot pay the three-stone cost.
    game.public.players[0].supply.stone = 2;
    game.public.players[0].supply.reed = 1;
    game.public.active_player = 0;
    assert!(!game.legal_spaces().contains(&Space::HouseRedevelopment));
    assert!(game.apply(renovate.clone()).is_err());
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].supply.stone, 2);
    assert_eq!(game.public.players[0].supply.reed, 1);

    // A087-normal: three stone pay the cost and the house jumps to stone.
    game.public.players[0].supply.stone = 3;
    game.public.active_player = 0;
    assert!(game.legal_spaces().contains(&Space::HouseRedevelopment));
    game.apply(renovate).unwrap();
    assert_eq!(game.public.players[0].house, House::Stone);
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
}

/// A087 contract (A087-not-triggered): without the occupation the wooden
/// house can only reach clay, so the wood-to-stone move stays illegal even
/// with stone and reed in supply — nothing is paid and the house stays
/// wooden.
#[test]
fn a087_conservator_engine_without_card_stone_move_stays_illegal() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 47,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.active_player = 0;
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    {
        let p0 = &mut game.public.players[0];
        assert!(!p0.has_conservator);
        p0.supply.stone = 3;
        p0.supply.reed = 1;
        // No clay: the only legal target without Conservator is unaffordable.
        p0.supply.clay = 0;
    }
    let renovate = Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    };
    assert!(!game.legal_spaces().contains(&Space::HouseRedevelopment));
    assert!(game.apply(renovate).is_err());
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].supply.stone, 3);
    assert_eq!(game.public.players[0].supply.reed, 1);
}

/// A025 contract (saved replay): the chronological first-space record and
/// the once-per-round consumption survive a save/load round trip, so a
/// resumed game allows exactly the same shared entry — and no more.
///
/// The game is three-player on purpose: with two players the share is
/// always the round's last placement, the round would advance and clear
/// the per-round flag, and no mid-round save of a consumed flag could
/// exist. Every state change is an engine action, because
/// `Game::load_json` replays the recorded event log and rejects
/// hand-edited public state.
#[test]
fn a025_bassinet_engine_first_space_and_once_survive_save_load() {
    // Pad the A/B pool with never-played filler cards so a three-player
    // set validates (the built-in pool is authored for two players).
    let mut set = verified_basic_card_set(2).unwrap();
    let mut filler = 0usize;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        while set.definitions.iter().filter(|c| c.kind == kind).count() < 21 {
            filler += 1;
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("filler_{filler}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
    }
    set.validate(3).unwrap();

    // Explicit hands (recorded as `initial_hands`, so the load-time replay
    // rebuilds the exact deal): seat 1 holds A025 and starts every round.
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.retain(|id| id != "A025");
    let mut seat_minors: Vec<Vec<String>> = vec![Vec::new(), Vec::new(), Vec::new()];
    seat_minors[1].push("A025".to_string());
    seat_minors[1].extend(minors.drain(..6));
    seat_minors[0].extend(minors.drain(..7));
    seat_minors[2].extend(minors.drain(..7));
    let mut occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    let mut seat_occupations: Vec<Vec<String>> = Vec::new();
    for _ in 0..3 {
        seat_occupations.push(occupations.drain(..7).collect());
    }
    let hands: Vec<Vec<String>> = (0..3)
        .map(|seat| {
            let mut hand = seat_occupations[seat].clone();
            hand.extend(seat_minors[seat].clone());
            hand
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 67,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();

    // Round 1: the sharing seat gathers the A025 cost through ordinary
    // worker actions (Forest 3 wood, ReedBank 1 reed).
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap(); // seat 1
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap(); // seat 2
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap(); // seat 0
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap(); // seat 1
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap(); // seat 2
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap(); // seat 0
    assert_eq!(game.public.round, 2);

    // Round 2: seat 1 plays A025 through the engine (MeetingPlace plays
    // minor improvements) using the resources gathered in round 1.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A025".to_string(),
        },
    })
    .unwrap(); // seat 1
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap(); // seat 2
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap(); // seat 0
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap(); // seat 1
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap(); // seat 2
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap(); // seat 0
    assert_eq!(game.public.round, 3);
    assert!(game.public.players[1]
        .played_cards
        .contains(&"A025".to_string()));

    // Round 3: seat 1 opens with an accumulating space (no first-space
    // record), then seat 2 takes GrainSeeds — the chronologically first
    // non-accumulating space, occupied by exactly one other player.
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap(); // seat 1
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap(); // seat 2
    assert_eq!(
        game.public.first_non_accum_space_used,
        Some(Space::GrainSeeds)
    );
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap(); // seat 0

    // Mid-round save: the first-space record and the still-unconsumed
    // once flag are part of the public state the canonical save writes.
    let json = game.save_json().unwrap();
    let mut restored = Game::load_json(&json).unwrap();
    assert_eq!(
        restored.public.first_non_accum_space_used,
        Some(Space::GrainSeeds)
    );
    assert!(!restored.public.players[1].bassinet_first_occupied_used);
    assert!(restored.public.players[1]
        .played_cards
        .contains(&"A025".to_string()));

    // Seat 1 shares the occupied GrainSeeds space: this consumes the
    // once-per-round ability while seats 0 and 2 keep a worker unused, so
    // the round does not advance and the flag stays observable.
    assert!(restored.legal_spaces().contains(&Space::GrainSeeds));
    restored
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
    assert!(restored.public.players[1].bassinet_first_occupied_used);
    assert_eq!(restored.public.round, 3);

    // A second save/load still carries the consumed flag and the record.
    let mut reloaded = Game::load_json(&restored.save_json().unwrap()).unwrap();
    assert_eq!(
        reloaded.public.first_non_accum_space_used,
        Some(Space::GrainSeeds)
    );
    assert!(reloaded.public.players[1].bassinet_first_occupied_used);
    reloaded.public.active_player = 1;
    assert!(!reloaded.legal_spaces().contains(&Space::GrainSeeds));
}

#[test]
fn modest_family_growth_round_5_works() {
    let (mut game, pid) = setup_game_with_modest();
    game.public.round = 5;
    add_b010_to_hand(&mut game);
    give_b010_resources(&mut game.public.players[pid]);
    let action = Action {
        space: Space::ModestFamilyGrowth,
        detail: Detail::GrowWithMinor {
            card_id: "B010".into(),
        },
    };
    let result = game.apply(action);
    assert!(
        result.is_ok(),
        "ModestFamilyGrowth at round 5 should succeed: {:?}",
        result
    );
    assert_eq!(game.public.players[pid].family, 3);
    assert!(game.public.players[pid]
        .played_cards
        .contains(&"B010".to_string()));
}

#[test]
fn detail_none_still_works() {
    let (mut game, pid) = setup_game_with_fgwr();
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    };
    let result = game.apply(action);
    assert!(
        result.is_ok(),
        "Detail::None should still work: {:?}",
        result
    );
    assert_eq!(game.public.players[pid].family, 3);
    assert_eq!(game.public.players[pid].newborns, 1);
    assert!(
        game.public.players[pid].played_cards.is_empty(),
        "no card should be played"
    );
}

#[test]
fn family_growth_no_room_unaffected() {
    let set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(Config::default(), set).unwrap();
    game.public.revealed.push(RoundCard::FamilyGrowthNoRoom);
    game.public.round = 1;
    let action = Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    };
    let result = game.apply(action);
    assert!(
        result.is_ok(),
        "FamilyGrowthNoRoom should work: {:?}",
        result
    );
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].newborns, 1);
}

#[test]
fn b036_counts_the_newborn_before_checking_and_charging_its_price() {
    use crate::cards::card_set_for_game;
    let mut game = Game::with_cards(Config::default(), card_set_for_game(2, true)).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "B036");
    }
    game.cards.undealt.retain(|id| id != "B036");
    game.cards.hands[0].push("B036".into());
    game.public.active_player = 0;
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.players[0].farm[1].tile = Tile::Room;
    let action = Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B036".into(),
        },
    };
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 3;
    assert!(game
        .detail_hints(Space::MeetingPlace)
        .minors
        .contains(&"B036".into()));
    assert!(!game
        .detail_hints(Space::FamilyGrowthWithRoom)
        .minors
        .contains(&"B036".into()));
    assert!(game.apply(action.clone()).is_err());
    assert_eq!(game.public.players[0].family, 2);
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.food, 3);
    game.public.players[0].supply.clay = 3;
    assert!(game
        .detail_hints(Space::FamilyGrowthWithRoom)
        .minors
        .contains(&"B036".into()));
    game.apply(action).unwrap();
    let owner = &game.public.players[0];
    assert_eq!((owner.family, owner.newborns), (3, 1));
    assert_eq!((owner.supply.clay, owner.supply.food), (0, 0));
    assert!(owner.played_cards.contains(&"B036".into()));
    assert_eq!(game.card_set.definition("B036").unwrap().points, 4);
}

// --- A085 家政婦 (Homekeeper) scenario tests ---
// Printed rule summary: the Homekeeper is a 0-cost occupation (0 points). While
// its owner lives in a clay or stone house, exactly one extra housing space is
// added if at least one room is orthogonally adjacent to BOTH a field and a
// pasture. Two qualifying rooms never add more than one space together.
// Note on model approximation: room material is `player.house`, applied to all
// room tiles rather than tracked per individual room cell.

fn a085_homekeeper_game() -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed: 29,
            additional_action_space_enabled: false,
        },
        verified_basic_card_set(2).unwrap(),
    )
    .unwrap()
}

fn a085_put_in_hand(game: &mut Game, seat: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    game.cards.hands[seat].push(card_id.to_string());
}

fn a085_seed_played_occupation(game: &mut Game, seat: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    let points = game.card_set.definition(card_id).unwrap().points;
    let player = &mut game.public.players[seat];
    player.played_cards.push(card_id.to_string());
    player.card_points += points;
}

fn a085_set_empty_field(p: &mut Player, cell: usize) {
    p.farm[cell].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
}

fn a085_set_one_cell_pasture(p: &mut Player, cell: usize, pasture_id: u8) {
    p.farm[cell].tile = Tile::Pasture { id: pasture_id };
    p.pastures.push(crate::model::Pasture {
        id: pasture_id,
        cells: vec![cell],
        animal: None,
        quantity: 0,
    });
    p.fences.extend(crate::model::pasture_border(&[cell]));
}

// Keep round 1 (revealed.len() == 1, revealed + hidden == 14 and distinct)
// while swapping round-1 card FGWR onto the revealed board so FGWR is an
// available action space in round 1.
fn a085_reveal_fgwr_in_round_one(game: &mut Game) {
    assert_eq!(game.public.round, 1);
    game.hidden_round_deck
        .retain(|c| *c != RoundCard::FamilyGrowthWithRoom);
    let replacement = vec![RoundCard::FamilyGrowthWithRoom];
    let previous = std::mem::replace(&mut game.public.revealed, replacement);
    for card in previous {
        if card != RoundCard::FamilyGrowthWithRoom {
            game.hidden_round_deck.push(card);
        }
    }
}

fn a085_homekeeper_lessons_action() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A085".to_string(),
        },
    }
}

fn a085_fgwr_room_action() -> Action {
    Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    }
}

// (1) 発動条件を満たす場合: clay or stone house, room 5 (neighbors {0, 6, 10})
// orthogonally touching a field at 6 and an empty pasture at 10, plus a room
// tile count that stays 2 while housing capacity rises 2 -> 3 via real play.
#[test]
fn a085_homekeeper_scenario_triggers_on_clay_and_stone() {
    for house in [House::Clay, House::Stone] {
        let mut game = a085_homekeeper_game();
        let me = game.public.active_player;
        let other = 1 - me;
        {
            let p = &mut game.public.players[me];
            p.house = house;
            a085_set_empty_field(p, 6);
            a085_set_one_cell_pasture(p, 10, 1);
            assert_eq!(p.rooms(), 2);
            assert_eq!(p.housing_capacity(), 2); // card still unplayed
        }
        let other_capacity_before = game.public.players[other].housing_capacity();
        a085_put_in_hand(&mut game, me, "A085");
        game.validate().unwrap();

        game.apply(a085_homekeeper_lessons_action()).unwrap();

        let p = &game.public.players[me];
        assert!(p.has_homekeeper);
        assert!(p.played_cards.contains(&"A085".to_string()));
        assert!(!game.cards.hands[me].contains(&"A085".to_string()));
        assert_eq!(p.rooms(), 2); // no physical room tile added
        assert_eq!(p.homekeeper_extra_capacity(), 1);
        assert_eq!(p.housing_capacity(), 3);
        assert!(p.housing_capacity() > usize::from(p.family)); // 3 > 2 family
        let other_capacity_after = game.public.players[other].housing_capacity();
        assert_eq!(other_capacity_after, other_capacity_before);
        assert!(game.validate().is_ok());
    }
}

// (2) 満たさない場合: wood house despite adjacent field+pasture; clay house
// with only a field; clay house with only a pasture; field touching a room but
// pasture nowhere near any room; or conditions met on board without Homekeeper.
// Wood house and field-only cases also go through real FGWR apply and fail.
#[test]
fn a085_homekeeper_scenario_inactive_without_required_conditions() {
    // Pure condition matrix on initial rooms {0, 5} (base housing capacity 2).
    let wood_with_both = {
        let mut p = Player::new(0, 0);
        a085_set_empty_field(&mut p, 6);
        a085_set_one_cell_pasture(&mut p, 10, 1);
        p.has_homekeeper = true; // house stays House::Wood by default
        p.homekeeper_extra_capacity()
    };
    assert_eq!(wood_with_both, 0);

    let field_only = {
        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        a085_set_empty_field(&mut p, 6);
        p.has_homekeeper = true;
        p.homekeeper_extra_capacity()
    };
    assert_eq!(field_only, 0);

    let pasture_only = {
        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        a085_set_one_cell_pasture(&mut p, 10, 1);
        p.has_homekeeper = true;
        p.homekeeper_extra_capacity()
    };
    assert_eq!(pasture_only, 0);

    // Field at 6 touches room 5, but the pasture at 3 (neighbors {2, 4, 8})
    // touches neither room 0 (neighbors {1, 5}) nor room 5 (neighbors {0, 6, 10}).
    let separated_pasture = {
        let mut p = Player::new(0, 0);
        p.house = House::Stone;
        a085_set_empty_field(&mut p, 6);
        a085_set_one_cell_pasture(&mut p, 3, 1);
        p.has_homekeeper = true;
        assert_eq!(p.rooms(), 2);
        p.homekeeper_extra_capacity()
    };
    assert_eq!(separated_pasture, 0);

    let unplayed_card_no_bonus = {
        let mut p = Player::new(0, 0);
        p.house = House::Stone;
        a085_set_empty_field(&mut p, 6);
        a085_set_one_cell_pasture(&mut p, 10, 1);
        assert!(!p.has_homekeeper);
        assert_eq!(p.housing_capacity(), 2);
        p.homekeeper_extra_capacity()
    };
    assert_eq!(unplayed_card_no_bonus, 0);

    // Engine path: even with has_homekeeper set, FGWR cannot use the bonus
    // that these boards do not grant (rooms 0 and 5 give capacity 2 = family 2).
    for case_wood in [true, false] {
        let mut game = a085_homekeeper_game();
        a085_reveal_fgwr_in_round_one(&mut game);
        let me = game.public.active_player;
        {
            let p = &mut game.public.players[me];
            if case_wood {
                p.house = House::Wood;
                a085_set_empty_field(p, 6);
                a085_set_one_cell_pasture(p, 10, 1);
            } else {
                p.house = House::Clay;
                a085_set_empty_field(p, 6); // field only, cell 10 still Empty
            }
            p.has_homekeeper = true;
            assert_eq!(p.homekeeper_extra_capacity(), 0);
            assert_eq!(p.housing_capacity(), 2);
        }
        game.validate().unwrap();
        let spaces = game.available_spaces();
        assert!(spaces.contains(&Space::FamilyGrowthWithRoom));
        assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        let before = game.state_hash();
        assert!(game.apply(a085_fgwr_room_action()).is_err());
        assert_eq!(game.state_hash(), before);
        assert_eq!(game.public.players[me].family, 2);
    }
}

// (3) 対象範囲の境界: diagonal pasture at 11 touches field 6 but is not in
// room 5's neighbors {0, 6, 10} (nor room 0's {1, 5}) -> +0; moving only that
// pasture to orthogonal cell 10 flips it to +1. Also two qualifying rooms
// (1 and 5) together still grant only +1 total capacity above rooms().
#[test]
fn a085_homekeeper_scenario_boundary_diagonal_and_single_bonus() {
    // Diagonal boundary through the engine, then orthogonal control.
    for pasture_cell in [11usize, 10usize] {
        let mut game = a085_homekeeper_game();
        a085_reveal_fgwr_in_round_one(&mut game);
        let me = game.public.active_player;
        {
            let p = &mut game.public.players[me];
            p.house = House::Clay;
            a085_set_empty_field(p, 6);
            a085_set_one_cell_pasture(p, pasture_cell, 1);
            p.has_homekeeper = true;
            assert_eq!(p.rooms(), 2);
            if pasture_cell == 11 {
                assert_eq!(p.homekeeper_extra_capacity(), 0);
                assert_eq!(p.housing_capacity(), 2);
            } else {
                assert_eq!(p.homekeeper_extra_capacity(), 1);
                assert_eq!(p.housing_capacity(), 3);
            }
        }
        game.validate().unwrap();
        if pasture_cell == 11 {
            let before = game.state_hash();
            assert!(game.apply(a085_fgwr_room_action()).is_err());
            assert_eq!(game.state_hash(), before);
            assert_eq!(game.public.players[me].family, 2);
        } else {
            game.apply(a085_fgwr_room_action()).unwrap();
            assert_eq!(game.public.players[me].family, 3);
            assert_eq!(game.public.players[me].newborns, 1);
            assert!(game.validate().is_ok());
        }
    }

    // Two rooms both qualify simultaneously:
    // Rooms {0, 1, 5} form one connected L-shape (0 touches both 1 and 5).
    // Room 1 neighbors {0 (Room), 2 (Pasture), 6 (Field)}.
    // Room 5 neighbors {0 (Room), 6 (Field), 10 (Pasture)}.
    // The pasture path {2, 7, 12, 11, 10} is edge-connected and reaches both
    // rooms, so both rooms touch a field and a pasture, yet total bonus is
    // capped at +1.
    let mut game = a085_homekeeper_game();
    let me = game.public.active_player;
    let other = 1 - me;
    {
        let p = &mut game.public.players[me];
        p.farm[1].tile = Tile::Room;
        p.house = House::Clay;
        a085_set_empty_field(p, 6);
        let cells = vec![2usize, 7, 12, 11, 10];
        for &cell in &cells {
            p.farm[cell].tile = Tile::Pasture { id: 1 };
        }
        p.pastures.push(crate::model::Pasture {
            id: 1,
            cells: cells.clone(),
            animal: None,
            quantity: 0,
        });
        p.fences.extend(crate::model::pasture_border(&cells));
        p.has_homekeeper = true;
        assert_eq!(p.rooms(), 3);
        assert_eq!(p.homekeeper_extra_capacity(), 1);
        assert_eq!(p.housing_capacity(), 4);
        assert_eq!(p.housing_capacity() - p.rooms(), 1);
    }
    assert_eq!(
        crate::persistent_effects::effective_housing_capacity(
            &game.public.players[me],
            game.public.round,
        ),
        4
    );
    assert_eq!(game.public.players[other].housing_capacity(), 2);
    game.validate().unwrap();
}

// (4) コストの支払い: A085's printed cost is empty (0) and points 0; the food
// paid on Lessons is the space's occupation fee (0 food for the first played
// occupation, 1 food once 1+ occupation is already played). Insufficient food
// rejects the play transactionally with no state mutation.
#[test]
fn a085_homekeeper_scenario_cost_payment_on_lessons() {
    {
        let game = a085_homekeeper_game();
        let card = game.card_set.definition("A085").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.post_play == crate::cards::PostPlayDestination::PlayedArea);
    }

    // First occupation played -> Lessons food fee is 0 (play with 0 food).
    let mut first = a085_homekeeper_game();
    let me = first.public.active_player;
    let other = 1 - me;
    assert!(first.public.players[me].played_cards.is_empty());
    a085_put_in_hand(&mut first, me, "A085");
    first.public.players[me].supply.food = 0;
    first.validate().unwrap();

    first.apply(a085_homekeeper_lessons_action()).unwrap();
    assert_eq!(first.public.players[me].supply.food, 0); // paid 0 food
    assert!(first.public.players[me]
        .played_cards
        .contains(&"A085".to_string()));
    assert!(!first.cards.hands[me].contains(&"A085".to_string()));
    assert!(first.public.players[me].has_homekeeper);
    assert!(!first.public.players[other].has_homekeeper); // not passed left
    assert!(first.validate().is_ok());

    // One prior occupation already played -> Lessons food fee is 1 food.
    let mut paid = a085_homekeeper_game();
    let me = paid.public.active_player;
    let other = 1 - me;
    a085_seed_played_occupation(&mut paid, me, "A110"); // cost 0, 0 points
    a085_put_in_hand(&mut paid, me, "A085");
    paid.public.players[me].supply.food = 2;
    let other_food_before = paid.public.players[other].supply.food;
    paid.validate().unwrap();

    paid.apply(a085_homekeeper_lessons_action()).unwrap();
    assert_eq!(paid.public.players[me].supply.food, 1); // paid exactly 1 food
    assert_eq!(paid.public.players[other].supply.food, other_food_before);
    assert!(paid.public.players[me]
        .played_cards
        .contains(&"A085".to_string()));
    assert!(paid.public.players[me]
        .played_cards
        .contains(&"A110".to_string()));
    assert!(!paid.cards.hands[me].contains(&"A085".to_string()));
    assert!(paid.validate().is_ok());

    // Same 1 prior occupation (fee 1 food) but food = 0 -> Err, state unchanged.
    let mut poor = a085_homekeeper_game();
    let me = poor.public.active_player;
    a085_seed_played_occupation(&mut poor, me, "A110");
    a085_put_in_hand(&mut poor, me, "A085");
    poor.public.players[me].supply.food = 0;
    poor.validate().unwrap();
    let hand_before = poor.cards.hands[me].clone();
    let before = poor.state_hash();

    assert!(poor.apply(a085_homekeeper_lessons_action()).is_err());

    assert_eq!(poor.state_hash(), before);
    assert_eq!(poor.public.players[me].supply.food, 0);
    assert_eq!(poor.cards.hands[me], hand_before); // stays in hand
    assert!(!poor.public.players[me]
        .played_cards
        .contains(&"A085".to_string()));
    assert!(!poor.public.players[me].has_homekeeper);
    assert!(!poor.public.used.contains(&Space::Lessons));
}

// (5) タイミングの前後: while A085 is only in hand (housing capacity 2 = family
// 2), FGWR is structurally on the board yet rejected by the room gate. Playing
// A085 via Lessons raises capacity to 3, and once it is again `me`'s turn FGWR
// succeeds (family 2 -> 3, newborns 0 -> 1). Losing the adjacent field later
// drops derived capacity back to 2 without shrinking the grown family.
#[test]
fn a085_homekeeper_scenario_timing_before_and_after_play() {
    let mut game = a085_homekeeper_game();
    a085_reveal_fgwr_in_round_one(&mut game);
    let me = game.public.active_player;
    let other = 1 - me;
    {
        let p = &mut game.public.players[me];
        p.house = House::Clay;
        a085_set_empty_field(p, 6);
        a085_set_one_cell_pasture(p, 10, 1);
        assert_eq!(p.rooms(), 2);
        assert_eq!(p.family, 2);
    }
    a085_put_in_hand(&mut game, me, "A085");
    game.validate().unwrap();

    // Before: FGWR space is revealed/unused, but Homekeeper is not played yet.
    let spaces = game.available_spaces();
    assert!(spaces.contains(&Space::FamilyGrowthWithRoom));
    assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
    assert_eq!(game.public.players[me].housing_capacity(), 2);
    let before_failed_fgwr = game.state_hash();
    assert!(game.apply(a085_fgwr_room_action()).is_err());
    assert_eq!(game.state_hash(), before_failed_fgwr);
    assert_eq!(game.public.players[me].family, 2);

    // Play A085 on Lessons (0 occupations played so far -> 0 food fee).
    assert_eq!(game.public.active_player, me);
    game.apply(a085_homekeeper_lessons_action()).unwrap();
    assert!(game.public.players[me].has_homekeeper);
    assert_eq!(game.public.players[me].housing_capacity(), 3);
    assert_eq!(game.public.players[me].family, 2); // play itself does not grow
    assert_eq!(game.public.players[me].rooms(), 2); // still 2 room tiles
    assert_eq!(game.public.active_player, other);

    // Let the other seat place on Forest (Detail::None) so turn order legally
    // returns to `me` without editing active_player, workers or used spaces.
    let other_forest = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    game.apply(other_forest).unwrap();
    assert_eq!(game.public.active_player, me);
    assert_eq!(game.public.round, 1);
    assert!(game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));

    // After A085: FGWR now succeeds via the derived +1 capacity.
    game.apply(a085_fgwr_room_action()).unwrap();
    assert_eq!(game.public.players[me].family, 3);
    assert_eq!(game.public.players[me].newborns, 1);
    assert_eq!(game.public.players[me].housing_capacity(), 3);
    assert_eq!(game.public.players[me].rooms(), 2);
    assert!(game.validate().is_ok());

    // Live re-check: removing the field (cell 6) drops the bonus immediately.
    game.public.players[me].farm[6].tile = Tile::Empty;
    assert!(game.public.players[me].has_homekeeper);
    assert_eq!(game.public.players[me].homekeeper_extra_capacity(), 0);
    assert_eq!(game.public.players[me].housing_capacity(), 2);
    assert_eq!(game.public.players[me].family, 3);
}

fn growth_game_with_band_c_card(card_id: &str) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.extend(
        crate::cards::verified_band_c_cards()
            .into_iter()
            .filter(|card| card.id == card_id),
    );
    let mut game = Game::with_cards(Config::default(), set).unwrap();
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    game.public.players[0].farm[1].tile = Tile::Room;
    game.cards.hands[0].push(card_id.to_string());
    game.cards.undealt.retain(|id| id != card_id);
    game
}

#[test]
fn c040_canvas_sack_pays_explicit_choice_on_family_growth() {
    let mut game = growth_game_with_band_c_card("C040");
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.reed = 0;
    game.public.players[0].supply.vegetable = 0;
    let before_family = game.public.players[0].family;
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::PlayMinorChoice {
            card_id: "C040".into(),
            option: 0,
        },
    })
    .expect("C040 option 0 must work as a family-growth minor");
    let owner = &game.public.players[0];
    assert_eq!(owner.family, before_family + 1);
    assert_eq!(owner.supply.grain, 0);
    assert_eq!(owner.supply.vegetable, 1);
    assert!(owner.played_cards.contains(&"C040".to_string()));
}

#[test]
fn c040_invalid_family_growth_payment_leaves_state_unchanged() {
    let mut game = growth_game_with_band_c_card("C040");
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.reed = 0;
    let before = game.state_hash();
    let before_family = game.public.players[0].family;
    let err = game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::PlayMinorChoice {
                card_id: "C040".into(),
                option: 0,
            },
        })
        .expect_err("unaffordable C040 must be rejected");
    assert!(!err.is_empty());
    assert_eq!(game.state_hash(), before);
    assert_eq!(game.public.players[0].family, before_family);
    assert!(game.cards.hands[0].contains(&"C040".to_string()));
}

#[test]
fn c065_granary_pays_explicit_choice_on_family_growth() {
    let mut game = growth_game_with_band_c_card("C065");
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.clay = 0;
    let before_family = game.public.players[0].family;
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::PlayMinorChoice {
            card_id: "C065".into(),
            option: 0,
        },
    })
    .expect("C065 option 0 must work as a family-growth minor");
    let owner = &game.public.players[0];
    assert_eq!(owner.family, before_family + 1);
    assert_eq!(owner.supply.wood, 0);
    assert!(owner.played_cards.contains(&"C065".to_string()));
}

#[test]
fn c065_invalid_family_growth_payment_leaves_state_unchanged() {
    let mut game = growth_game_with_band_c_card("C065");
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.clay = 0;
    let before = game.state_hash();
    let before_family = game.public.players[0].family;
    let err = game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::PlayMinorChoice {
                card_id: "C065".into(),
                option: 1,
            },
        })
        .expect_err("unaffordable C065 must be rejected");
    assert!(!err.is_empty());
    assert_eq!(game.state_hash(), before);
    assert_eq!(game.public.players[0].family, before_family);
    assert!(game.cards.hands[0].contains(&"C065".to_string()));
}

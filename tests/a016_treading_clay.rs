//! A016 踏み粘土 (Rammed Clay): on_play gain 1 clay, and while played the owner
//! may pay fence-building wood cost in clay instead (printed: "clay may replace
//! wood when building fences").
//!
//! Tests cover:
//! - immediate on_play gain (clay +1)
//! - continuous substitution: 4 new fence segments cost 4 clay (wood untouched)
//! - free_fence_wood (A088) combination: free wood first, then clay substitution
//! - existing fences are never charged again
//! - resource insufficiency: cannot fence if neither wood nor clay covers the due
//! - save/load/replay does not lose the substitution flag

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_basic_card_set, verified_passive_cards, CardDefinition,
    CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, RoundCard, Space};

fn a016_definition() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A016")
        .expect("A016 must exist in verified_band_a_cards")
}

/// CardSet containing only A016 for dispatcher unit tests.
fn set_a016_only() -> CardSet {
    CardSet {
        definitions: vec![a016_definition()],
    }
}

/// Full 2-player preset with A016 added, hands built to include A016 in seat 0's hand.
fn full_set_with_a016() -> (CardSet, Vec<Vec<String>>) {
    let mut set = verified_basic_card_set(2).unwrap();
    if !set.definitions.iter().any(|c| c.id == "A016") {
        set.definitions.push(a016_definition());
    }
    // Build 7+7 hands per seat from the set
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    assert!(
        occupations.len() >= 14 && minors.len() >= 14,
        "enough cards for 2p hands"
    );
    // Ensure A016 is in seat 0's minor hand (replace one of the first 7 minors)
    if let Some(pos) = minors.iter().position(|id| id == "A016") {
        if pos >= 7 {
            minors.swap(pos, 6);
        }
    }
    let hands = vec![
        [occupations[..7].to_vec(), minors[..7].to_vec()].concat(),
        [occupations[7..14].to_vec(), minors[7..14].to_vec()].concat(),
    ];
    (set, hands)
}

#[test]
fn a016_on_play_gains_one_clay() {
    let set = set_a016_only();
    let mut player = Player::new(0, 0);
    let mut hand = vec!["A016".to_string()];
    agricola_re_ai::cards::play(
        &set,
        &mut hand,
        &mut player,
        "A016",
        CardKind::MinorImprovement,
        0,
        0,
    )
    .expect("play A016");
    assert_eq!(player.supply.clay, 1, "on_play: gain 1 clay");
    assert!(player.played_cards.contains(&"A016".to_string()));
}

#[test]
fn a016_four_fence_segments_cost_four_clay() {
    // Single-cell pasture [14] adds 4 new fence segments.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    // Ensure Fencing is available in round 1 for this seed
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }

    // Seat 0 plays A016 at MeetingPlace, seat 1 takes a dummy action, then seat 0 fences.
    game.public.players[0].supply.clay = 5; // 4 needed + 1 on_play gain = 5 total
    game.public.players[0].supply.wood = 0;

    // Action 1 (seat 0): play A016 from hand at MeetingPlace (no extra food fee)
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");
    assert_eq!(
        game.public.players[0].supply.clay, 6,
        "on_play +1 clay -> 6"
    );
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A016".to_string()));
    assert!(game.public.players[0].fence_material_substitution);

    // Action 2 (seat 1): dummy action to pass turn back to seat 0
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Now seat 0's turn again - build 4 fence segments: cell 14 (4 edges) as a single pasture
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 0,
        },
    })
    .expect("build 4-segment fence");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 2, "4 clay spent, wood unchanged at 0");
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.fences.len(), 4);
}

#[test]
fn a016_engine_play_then_fence_pays_clay() {
    // 6 new segments test (cells 13,14 = 6 edges) already covered above logic
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.clay = 10;
    game.public.players[0].supply.wood = 0;

    // Seat 0 plays A016
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");
    assert_eq!(game.public.players[0].supply.clay, 11, "on_play +1 clay");
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A016".to_string()));
    assert!(game.public.players[0].fence_material_substitution);

    // Seat 1 passes
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Seat 0 fences 6 segments
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13, 14]],
            clay_segments: 0,
        },
    })
    .expect("build 6-segment fence");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 5, "6 clay spent, wood unchanged at 0");
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.fences.len(), 6);
}

#[test]
fn a016_free_fence_wood_combination() {
    // A088 gives 3 free fence wood per action; A016 substitution applies after free wood.
    // 6 new segments: free 3 wood covers first 3, due=3 -> clay pays 3
    let (set, hands) = full_set_with_a016();
    // Add A088 to the set (already in verified_passive_cards, but ensure it's there)
    let mut set_with_both = set.clone();
    if !set_with_both.definitions.iter().any(|c| c.id == "A088") {
        let a088_def = verified_passive_cards()
            .into_iter()
            .find(|card| card.id == "A088")
            .expect("A088 must exist in verified_passive_cards");
        set_with_both.definitions.push(a088_def);
    }

    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        set_with_both.clone(),
        hands.clone(),
        1,
    )
    .expect("game setup with A016 and A088");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    // Manually set up both cards as played with their passive effects active
    game.public.players[0].played_cards.push("A016".to_string());
    game.public.players[0].played_cards.push("A088".to_string());
    game.public.players[0].fence_material_substitution = true;
    game.public.players[0].free_fence_wood = 3;
    game.public.players[0].supply.clay = 10;
    game.public.players[0].supply.wood = 0;

    // Seat 1 passes to give turn to seat 0
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Seat 0 fences 6 segments (cells 13, 14 = 6 edges)
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13, 14]],
            clay_segments: 0,
        },
    })
    .expect("build 6-segment fence");
    let p = &game.public.players[0];
    assert_eq!(
        p.supply.clay, 7,
        "3 clay spent (6 segments - 3 free wood), wood unchanged at 0"
    );
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.fences.len(), 6);
    assert!(p.fence_material_substitution);
    assert_eq!(p.free_fence_wood, 3);
}

#[test]
fn a016_existing_fences_never_charged() {
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.clay = 10;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .unwrap();
    // Seat 1 acts to pass turn back to seat 0
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // First fencing: build one 2-cell pasture (cells 13,14 = 6 edges)
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13, 14]],
            clay_segments: 0,
        },
    })
    .unwrap();
    let clay_after_first = game.public.players[0].supply.clay;
    assert_eq!(clay_after_first, 5, "first fence 6 clay");

    // Seat 1 acts again to pass turn
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();

    // Second fencing: build a SEPARATE new pasture adjacent to the first one (cell 8, above 13)
    // This adds new fence segments without demolishing the existing fence between 13 and 14.
    // Cell 8 shares a boundary with cell 13, so the new pasture [8] needs 4 edges minus 1 shared = 3 new segments.
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![8]],
            clay_segments: 0,
        },
    })
    .unwrap();
    let clay_after_second = game.public.players[0].supply.clay;
    // 6 clay for first + 3 clay for second = 9 clay spent, 10+1-9 = 2 remaining
    assert_eq!(
        clay_after_second, 2,
        "second fence adds 3 new segments -> 3 clay"
    );
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn a016_insufficient_resources_cannot_fence() {
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.clay = 2; // only 2 clay (need 6 after free wood=0)
    game.public.players[0].supply.wood = 0;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .unwrap();
    // Seat 1 acts to pass turn
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // Try to build 6 segments (needs 6 clay after free wood=0) -> should fail
    // After on_play gain, player has 3 clay total
    let err = game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13, 14]],
            clay_segments: 0,
        },
    });
    assert!(err.is_err(), "insufficient clay must reject fencing");
    // State unchanged (clay is 3 after on_play +1)
    assert_eq!(game.public.players[0].supply.clay, 3);
    assert_eq!(game.public.players[0].fences.len(), 0);
}

#[test]
fn a016_wood_fallback_when_clay_insufficient() {
    // Clay below the due but wood sufficient: the default split (clay_segments
    // == 0) pays wood first and never auto-consumes clay. Here clay (2 after
    // on_play) is below the due (6), so wood pays the full due.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.clay = 1; // only 1 clay (< due=6)
    game.public.players[0].supply.wood = 10; // plenty of wood

    // Seat 0 plays A016
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");
    assert_eq!(game.public.players[0].supply.clay, 2, "on_play +1 clay");
    assert!(game.public.players[0].fence_material_substitution);

    // Seat 1 passes
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Seat 0 fences 6 segments - clay below the due, so the wood-first default pays 6
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13, 14]],

            clay_segments: 0,
        },
    })
    .expect("build 6-segment fence");
    let p = &game.public.players[0];
    assert_eq!(
        p.supply.clay, 2,
        "clay untouched by the wood-first default split"
    );
    assert_eq!(p.supply.wood, 4, "6 wood spent (was 10, now 4)");
    assert_eq!(p.fences.len(), 6);
}

#[test]
fn a016_save_load_replay_preserves_substitution() {
    let (set, hands) = full_set_with_a016();
    // Seed 2 naturally has Fencing in round 1 and a minor play space available
    let config = Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup");
    assert_eq!(
        game.public.revealed[0],
        RoundCard::Fencing,
        "seed 2 should have Fencing in round 1"
    );

    // Play A016 - gains 1 clay on play
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .unwrap();
    let clay_after_play = game.public.players[0].supply.clay;
    assert_eq!(clay_after_play, 1, "on_play should gain 1 clay");
    assert!(game.public.players[0].fence_material_substitution);

    // Seat 1 acts to pass turn
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    let hash_after_actions = game.state_hash();

    // Save and load
    let json = game.save_json().expect("save");
    let loaded = Game::load_json(&json).expect("load");
    assert_eq!(loaded.state_hash(), hash_after_actions);
    assert!(loaded.public.players[0].fence_material_substitution);
    assert_eq!(loaded.public.players[0].supply.clay, clay_after_play);

    // Replay
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("replay");
    assert_eq!(replayed.state_hash(), hash_after_actions);
    assert!(replayed.public.players[0].fence_material_substitution);
    assert_eq!(replayed.public.players[0].supply.clay, clay_after_play);
}

#[test]
fn a016_mixed_wood_and_clay_payment() {
    // comment #2054: brick only / wood only / mixed are all legal; the owner
    // picks the wood/clay split of each fence due.
    // First fence (6 segments): explicit mixed split clay 2 + wood 4.
    // Second fence (3 new segments): the default split pays wood 2 first and
    // fills the remaining 1 with clay.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    // Before on_play: clay 4, wood 6 -> after on_play: clay 5, wood 6
    game.public.players[0].supply.clay = 4;
    game.public.players[0].supply.wood = 6;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");
    assert_eq!(game.public.players[0].supply.clay, 5, "on_play +1 clay");
    assert!(game.public.players[0].fence_material_substitution);

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // First fence: 6 segments, explicit mixed split clay 2 + wood 4
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13, 14]],
            clay_segments: 2,
        },
    })
    .expect("build 6-segment fence with an explicit mixed payment");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 3, "2 clay spent by the explicit split");
    assert_eq!(p.supply.wood, 2, "4 wood spent by the explicit split");
    assert_eq!(p.fences.len(), 6);

    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Second fence: cell 8 adds 3 new segments; default split pays wood 2
    // first and covers the remaining 1 segment with clay.
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![8]],
            clay_segments: 0,
        },
    })
    .expect("build 3-segment fence with the default split");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 2, "1 clay filled in by the default split");
    assert_eq!(p.supply.wood, 0, "2 wood spent first by the default split");
    assert_eq!(p.fences.len(), 9, "6 + 3 segments");
}

#[test]
fn a016_default_split_preserves_clay_when_wood_covers_due() {
    // clay_segments == 0 means wood first: clay is untouched when wood alone
    // covers the due (no clay automatic priority).
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    // After on_play: clay 5, wood 5
    game.public.players[0].supply.clay = 4;
    game.public.players[0].supply.wood = 5;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");
    assert_eq!(game.public.players[0].supply.clay, 5, "on_play +1 clay");

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Cell 14: 4 new segments, due=4, wood covers it all -> no clay spent
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 0,
        },
    })
    .expect("build 4-segment fence");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 5, "clay preserved when wood covers the due");
    assert_eq!(p.supply.wood, 1, "4 wood spent");
    assert_eq!(p.fences.len(), 4);
}

#[test]
fn a016_explicit_clay_payment_spends_clay_even_when_wood_available() {
    // The owner may choose to pay everything in clay although wood is available.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    // After on_play: clay 5, wood 5
    game.public.players[0].supply.clay = 4;
    game.public.players[0].supply.wood = 5;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Cell 14: 4 new segments, explicit all-clay payment
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 4,
        },
    })
    .expect("build 4-segment fence paid in clay");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 1, "4 clay spent");
    assert_eq!(p.supply.wood, 5, "wood untouched");
    assert_eq!(p.fences.len(), 4);
}

#[test]
fn a016_clay_payment_cannot_exceed_due() {
    // clay_segments beyond the due is rejected without touching state.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.clay = 4; // -> 5 after on_play
    game.public.players[0].supply.wood = 0;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Due is 4; asking for 5 clay must fail.
    let err = game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 5,
        },
    });
    assert!(err.is_err(), "clay payment beyond the due must be rejected");
    assert_eq!(
        game.public.players[0].supply.clay, 5,
        "state unchanged on rejection"
    );
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].fences.len(), 0);
}

#[test]
fn a016_mixed_insufficient_even_with_substitution() {
    // wood + clay below the due cannot fence, even though substitution is on.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with A016");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.clay = 1; // -> 2 after on_play
    game.public.players[0].supply.wood = 1;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    })
    .expect("play A016");

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 acts");

    // Due 4, wood+clay = 3 < 4 -> unaffordable under either material.
    let err = game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 0,
        },
    });
    assert!(err.is_err(), "wood + clay below the due must be rejected");
    assert_eq!(
        game.public.players[0].supply.clay, 2,
        "state unchanged on rejection"
    );
    assert_eq!(game.public.players[0].fences.len(), 0);
}

#[test]
fn a016_clay_share_requires_the_substitution() {
    // A player WITHOUT A016 must pay the full wood due; an explicit clay
    // share is rejected and leaves the state unchanged.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup");
    if game.public.revealed[0] != RoundCard::Fencing {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::Fencing)
            .unwrap();
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::Fencing;
    }
    game.public.players[0].supply.wood = 6;
    game.public.players[0].supply.clay = 3;

    let err = game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 2,
        },
    });
    assert!(err.is_err(), "clay share without A016 must be rejected");
    let p = &game.public.players[0];
    assert_eq!(p.supply.wood, 6, "state unchanged on rejection");
    assert_eq!(p.supply.clay, 3, "state unchanged on rejection");
    assert_eq!(p.fences.len(), 0);

    // The same construction without the clay share pays the full wood due.
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 0,
        },
    })
    .expect("build 4-segment fence in wood");
    let p = &game.public.players[0];
    assert_eq!(p.supply.wood, 2, "full due 4 paid in wood");
    assert_eq!(p.supply.clay, 3, "clay untouched without A016");
    assert_eq!(p.fences.len(), 4);
}

#[test]
fn a016_save_load_replay_preserves_explicit_split() {
    // Explicit clay/wood choices survive save/load and replay. Every state
    // change here comes from LOGGED actions: the replay verifier recomputes
    // each event prestate hash from the initial state, so a direct supply
    // mutation between actions breaks load_json with a prestate hash
    // mismatch. Seat 0 takes Forest (3 wood/round), plays A016 (+1 clay) and
    // digs the Clay Pit (accumulated 2 by round 3); the fence then pays an
    // explicit clay 3 + wood 1 for the 4-segment due.
    let (set, hands) = full_set_with_a016();
    let config = Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup");
    assert_eq!(
        game.public.revealed[0],
        RoundCard::Fencing,
        "seed 2 should have Fencing in round 1"
    );
    fn act(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail })
            .unwrap_or_else(|e| panic!("apply {space:?} failed: {e}"));
    }

    // Round 1: seat 0 takes Forest (3 wood); seat 1 fishes and digs clay.
    act(&mut game, Space::Forest, Detail::None);
    act(&mut game, Space::Fishing, Detail::None);
    act(&mut game, Space::ReedBank, Detail::None);
    act(&mut game, Space::ClayPit, Detail::None);
    assert_eq!(game.public.players[0].supply.wood, 3);
    // Round 2: seat 0 plays A016 (+1 clay) and fishes; seat 1 dummies.
    act(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A016".to_string(),
        },
    );
    assert!(game.public.players[0].fence_material_substitution);
    act(&mut game, Space::Forest, Detail::None);
    act(&mut game, Space::Fishing, Detail::None);
    act(&mut game, Space::ReedBank, Detail::None);
    assert_eq!(game.public.players[0].supply.clay, 1);
    // Round 3: seat 0 digs the clay accumulated over rounds 2-3 (+2).
    act(&mut game, Space::ClayPit, Detail::None);
    act(&mut game, Space::Forest, Detail::None);
    act(&mut game, Space::Fishing, Detail::None);
    act(&mut game, Space::ReedBank, Detail::None);
    assert_eq!(
        game.public.players[0].supply.clay, 3,
        "A016 +1 and 2 from the Clay Pit"
    );
    // Round 4: the fence pays the due 4 as explicit clay 3 + wood 1. The
    // final placement of round 4 completes the round, so the harvest feeding
    // runs: seat 0 holds 2+1+1+1=5 food and seat 1 holds 3+1=4 food for
    // 2 workers each.
    act(
        &mut game,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![14]],
            clay_segments: 3,
        },
    );
    act(&mut game, Space::Forest, Detail::None);
    act(&mut game, Space::Fishing, Detail::None);
    act(&mut game, Space::ReedBank, Detail::None);

    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 0, "3 clay spent");
    assert_eq!(p.supply.wood, 2, "1 wood spent of the 3 taken");
    assert_eq!(p.fences.len(), 4);
    assert!(p.fence_material_substitution);
    assert_eq!(p.begging, 0, "no begging: seat 0 could feed");
    assert_eq!(game.public.players[1].begging, 0);
    let hash_after_actions = game.state_hash();

    // Save and load
    let json = game.save_json().expect("save");
    let loaded = Game::load_json(&json).expect("load");
    assert_eq!(loaded.state_hash(), hash_after_actions);
    assert!(loaded.public.players[0].fence_material_substitution);
    assert_eq!(loaded.public.players[0].supply.clay, 0);
    assert_eq!(loaded.public.players[0].supply.wood, 2);

    // Replay
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("replay");
    assert_eq!(replayed.state_hash(), hash_after_actions);
    assert!(replayed.public.players[0].fence_material_substitution);
    assert_eq!(replayed.public.players[0].supply.clay, 0);
    assert_eq!(replayed.public.players[0].supply.wood, 2);
}

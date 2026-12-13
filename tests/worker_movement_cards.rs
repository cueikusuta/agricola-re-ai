//! Scenario tests for the worker movement, reuse, recall, card-placement, and
//! dual-space foundation covering all 13 cards (Issue #593 / t_4a260a0c):
//! A129, A130, B130, B150, B152, C022, C023, C150, D093, D094, D103, D150, E010.

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Improvement, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn all_band_cards(players: usize) -> Vec<CardDefinition> {
    let mut defs = Vec::new();
    defs.extend(verified_band_a_cards());
    defs.extend(verified_band_b_cards());
    defs.extend(verified_band_c_cards());
    defs.extend(verified_band_d_cards());
    defs.extend(verified_band_e_cards());
    defs.into_iter()
        .filter(|d| {
            let eligible = !d.effects.iter().any(|e| {
                matches!(
                    e,
                    agricola_re_ai::cards::CardEffect::Prerequisite {
                        rule: agricola_re_ai::cards::CardRequirement::MinimumPlayers(min)
                    } if usize::from(*min) > players
                ) || matches!(
                    e,
                    agricola_re_ai::cards::CardEffect::Prerequisite {
                        rule: agricola_re_ai::cards::CardRequirement::MaximumPlayers(max)
                    } if usize::from(*max) < players
                )
            });
            eligible
                && CardSet {
                    definitions: vec![d.clone()],
                }
                .projected_for_players(players)
                .is_ok()
        })
        .collect()
}

fn game_with_cards(players: usize, seed: u64) -> Game {
    let set = CardSet {
        definitions: all_band_cards(players),
    };
    let mut game = Game::with_cards(
        Config {
            seed,
            additional_action_space_enabled: false,
            players,
        },
        set,
    )
    .expect("valid game");
    // Give each player plenty of base food/resources only when tests explicitly set them.
    game.public.start_player = 0;
    game.public.active_player = 0;
    game
}

fn give_played(game: &mut Game, player: usize, card_id: &str) {
    // Remove from any hand/deck first if dealt, then place in played_cards.
    for h in &mut game.cards.hands {
        h.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    game.public.players[player]
        .played_cards
        .push(card_id.to_owned());
    let pts = game
        .card_set
        .definition(card_id)
        .map(|d| d.points)
        .unwrap_or(0);
    game.public.players[player].card_points += pts;
}

fn give_in_hand(game: &mut Game, player: usize, card_id: &str) {
    for h in &mut game.cards.hands {
        h.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    game.cards.hands[player].push(card_id.to_owned());
}

fn ensure_revealed(game: &mut Game, card: RoundCard) {
    if !game.public.revealed.contains(&card) {
        if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == card) {
            game.hidden_round_deck.remove(pos);
            let swapped = game.public.revealed.pop().expect("at least 1 revealed");
            game.hidden_round_deck.push(swapped);
            game.public.revealed.push(card);
        }
    }
}

#[test]
fn a129_swagman_jumps_between_farm_expansion_and_grain_seeds_even_when_occupied() {
    let mut game = game_with_cards(3, 101);
    give_played(&mut game, 1, "A129");
    // Player 0 occupies GrainSeeds first.
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("p0 uses GrainSeeds");
    assert!(game.public.used.contains(&Space::GrainSeeds));

    // Player 1 has wood & reed to build a stable on FarmExpansion, then jumps
    // to already-occupied GrainSeeds with the SAME person!
    game.public.players[1].supply.wood = 2;
    let t = game
        .apply_interruptible(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![1],
            },
        })
        .expect("p1 uses FarmExpansion");
    let Transition::Paused(pending) = t else {
        panic!("expected WorkerSpaceJump pause for A129");
    };
    match &pending.kind {
        PendingKind::WorkerSpaceJump {
            source_card,
            from_space,
            candidate_spaces,
            food_cost,
            even_occupied,
        } => {
            assert_eq!(source_card, "A129");
            assert_eq!(*from_space, Space::FarmExpansion);
            assert_eq!(*candidate_spaces, vec![Space::GrainSeeds]);
            assert_eq!(*food_cost, 0);
            assert!(*even_occupied);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let res = game
        .resolve_pending_and_resume(PendingResolution::WorkerSpaceJump {
            chosen: Some(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }),
        })
        .expect("resolve A129 jump");
    assert_eq!(res, Transition::Completed);
    // Player 1 gained 1 grain from GrainSeeds, built the stable, vacated FarmExpansion,
    // and now shares GrainSeeds (2 occupants) while still having placed only 1 worker.
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert!(game.public.players[1].farm[1].stable);
    assert_eq!(game.public.workers_placed[1], 1);
    assert!(!game.public.used.contains(&Space::FarmExpansion));
    assert_eq!(
        game.public.space_occupants.get(&Space::GrainSeeds),
        Some(&2)
    );
    game.validate().expect("valid state after A129 jump");
}

#[test]
fn a130_mummys_boy_third_person_reuses_second_person_space_once_per_round() {
    let mut game = game_with_cards(3, 102);
    give_played(&mut game, 0, "A130");
    // Give player 0 four family members so we can test 3rd and 4th placement.
    game.public.players[0].family = 4;
    game.public.work_quota[0] = 4;

    // 1st person: p0 -> DayLaborer (+2 food)
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // p1, p2 take other spaces
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();

    // 2nd person: p0 -> GrainSeeds (+1 grain)
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    // p1, p2 take other spaces
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();

    // 3rd person: p0 may reuse 2nd person's space (GrainSeeds)!
    let legal = game.legal_spaces();
    assert!(
        legal.contains(&Space::GrainSeeds),
        "A130 should allow 3rd person to reuse 2nd person's space"
    );
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("p0 3rd person reuses GrainSeeds via A130");
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(
        game.public.space_occupants.get(&Space::GrainSeeds),
        Some(&2)
    );

    // 4th person: once-per-round limit prevents reusing GrainSeeds a second time.
    let legal_4th = game.legal_spaces();
    assert!(
        !legal_4th.contains(&Space::GrainSeeds),
        "A130 is once per round"
    );
    game.validate().expect("valid state after A130");
}

#[test]
fn b130_full_peasant_jumps_from_grain_utilization_to_unoccupied_fencing_for_one_food() {
    let mut game = game_with_cards(3, 103);
    // Advance revealed list to 2 round cards so both GrainUtilization and Fencing are active.
    game.public.round = 2;
    let next_rc = game.hidden_round_deck.remove(0);
    game.public.revealed.push(next_rc);
    ensure_revealed(&mut game, RoundCard::GrainUtilization);
    if !game.public.revealed.contains(&RoundCard::Fencing) {
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == RoundCard::Fencing)
        {
            game.hidden_round_deck.remove(pos);
            let swapped = game.public.revealed.remove(0);
            game.hidden_round_deck.push(swapped);
            game.public.revealed.push(RoundCard::Fencing);
        }
    }
    give_played(&mut game, 0, "B130");
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.wood = 4;
    game.public.players[0].supply.food = 2;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };

    let t = game
        .apply_interruptible(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .expect("p0 uses GrainUtilization");
    let Transition::Paused(pending) = t else {
        panic!("expected WorkerSpaceJump pause for B130");
    };
    assert!(matches!(
        &pending.kind,
        PendingKind::WorkerSpaceJump {
            source_card,
            candidate_spaces,
            food_cost: 1,
            even_occupied: false,
            ..
        } if source_card == "B130" && candidate_spaces == &vec![Space::Fencing]
    ));

    game.resolve_pending_and_resume(PendingResolution::WorkerSpaceJump {
        chosen: Some(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![1]],
            },
        }),
    })
    .expect("resolve B130 jump to Fencing");

    assert_eq!(game.public.players[0].supply.food, 1); // paid 1 food
    assert_eq!(game.public.players[0].pastures.len(), 1);
    assert!(!game.public.used.contains(&Space::GrainUtilization));
    assert!(game.public.used.contains(&Space::Fencing));
    assert_eq!(game.public.workers_placed[0], 1);
    game.validate().expect("valid state after B130");
}

#[test]
fn b150_large_scale_farmer_jumps_between_farm_expansion_and_major_improvement() {
    let mut game = game_with_cards(4, 104);
    ensure_revealed(&mut game, RoundCard::MajorImprovement);
    give_played(&mut game, 0, "B150");
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 2;

    let t = game
        .apply_interruptible(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![1],
            },
        })
        .expect("p0 uses FarmExpansion");
    let Transition::Paused(pending) = t else {
        panic!("expected WorkerSpaceJump pause for B150");
    };
    assert!(matches!(
        &pending.kind,
        PendingKind::WorkerSpaceJump {
            source_card,
            candidate_spaces,
            food_cost: 1,
            even_occupied: false,
            ..
        } if source_card == "B150" && candidate_spaces == &vec![Space::MajorImprovement]
    ));

    game.resolve_pending_and_resume(PendingResolution::WorkerSpaceJump {
        chosen: Some(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        }),
    })
    .expect("resolve B150 jump to MajorImprovement");

    assert_eq!(game.public.players[0].supply.food, 1);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(!game.public.used.contains(&Space::FarmExpansion));
    assert!(game.public.used.contains(&Space::MajorImprovement));
    game.validate().expect("valid state after B150");
}

#[test]
fn b152_junior_artist_jumps_from_day_laborer_to_traveling_players_or_lessons() {
    let mut game = game_with_cards(4, 105);
    give_played(&mut game, 0, "B152");
    game.public.players[0].supply.food = 0; // DayLaborer grants +2 food, enough to pay 1 food

    let t = game
        .apply_interruptible(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("p0 uses DayLaborer");
    let Transition::Paused(pending) = t else {
        panic!("expected WorkerSpaceJump pause for B152");
    };
    match &pending.kind {
        PendingKind::WorkerSpaceJump {
            source_card,
            candidate_spaces,
            food_cost,
            even_occupied,
            ..
        } => {
            assert_eq!(source_card, "B152");
            assert!(candidate_spaces.contains(&Space::TravelingPlayers));
            assert_eq!(*food_cost, 1);
            assert!(!*even_occupied);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let tp_food = game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);
    game.resolve_pending_and_resume(PendingResolution::WorkerSpaceJump {
        chosen: Some(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        }),
    })
    .expect("resolve B152 jump to TravelingPlayers");

    assert_eq!(game.public.players[0].supply.food, 2 - 1 + tp_food);
    assert!(!game.public.used.contains(&Space::DayLaborer));
    assert!(game.public.used.contains(&Space::TravelingPlayers));
    game.validate().expect("valid state after B152");
}

#[test]
fn c022_basket_chair_moves_first_person_to_card_and_grants_immediate_extra_turn() {
    let mut game = game_with_cards(2, 106);
    game.public.players[0].family = 3;
    game.public.work_quota[0] = 3;
    game.public.players[0].supply.reed = 1;
    give_in_hand(&mut game, 0, "C022");

    // 1st person: p0 -> GrainSeeds
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    // p1 -> Forest
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // 2nd person: p0 -> MeetingPlace playing C022 Basket Chair!
    let t = game
        .apply_interruptible(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C022".to_owned(),
            },
        })
        .expect("p0 plays C022");
    let Transition::Paused(pending) = t else {
        panic!("expected MoveFirstPersonToCard pause for C022");
    };
    assert!(matches!(
        &pending.kind,
        PendingKind::MoveFirstPersonToCard {
            source_card,
            from_space: Space::GrainSeeds,
        } if source_card == "C022"
    ));

    game.resolve_pending_and_resume(PendingResolution::MoveFirstPersonToCard { confirmed: true })
        .expect("confirm C022 move");

    // GrainSeeds is now vacated, 1 worker is on C022, and p0 gets an immediate
    // consecutive turn (still active_player == 0)!
    assert!(!game.public.used.contains(&Space::GrainSeeds));
    assert_eq!(
        game.public
            .workers_on_cards
            .get(&0)
            .and_then(|m| m.get("C022")),
        Some(&1)
    );
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].card_points, 1);
    game.validate().expect("valid state after C022");
}

#[test]
fn c023_job_contract_prerequisite_and_dual_space_day_laborer_lessons() {
    let mut game = game_with_cards(2, 107);
    // Verify prerequisite: playable with 0 occupations, rejected with 1 occupation.
    let c023_def = game.card_set.definition("C023").expect("C023 registered");
    assert!(agricola_re_ai::cards::can_play(
        &game.card_set,
        c023_def,
        &game.public.players[0],
        game.public.round,
        0
    ));

    // Give p0 an occupation in play and verify C023 cannot be played.
    let occ_id = game
        .card_set
        .definitions
        .iter()
        .find(|d| d.kind == CardKind::Occupation && d.id != "D150")
        .unwrap()
        .id
        .clone();
    let mut p_with_occ = game.public.players[0].clone();
    p_with_occ.played_cards.push(occ_id.clone());
    assert!(!agricola_re_ai::cards::can_play(
        &game.card_set,
        c023_def,
        &p_with_occ,
        game.public.round,
        0
    ));

    // Now test dual-space use with C023 already in play and an occupation in hand.
    give_played(&mut game, 0, "C023");
    give_in_hand(&mut game, 0, "D093"); // 2-4p occupation, free
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::DualDayLaborerLessons {
            card_id: "D093".to_owned(),
        },
    })
    .expect("C023 uses DayLaborer + Lessons with 1 person");

    assert_eq!(game.public.players[0].supply.food, 2);
    assert!(game.public.players[0]
        .played_cards
        .contains(&"D093".to_owned()));
    assert!(game.public.used.contains(&Space::DayLaborer));
    assert!(game.public.used.contains(&Space::Lessons));
    assert_eq!(game.public.workers_placed[0], 1);
    assert_eq!(game.public.dual_space_uses, 1);
    game.validate().expect("valid state after C023");
}

#[test]
fn c150_parrot_breeder_pays_grain_to_reuse_right_neighbors_space_not_empty_accum() {
    let mut game = game_with_cards(4, 108);
    give_played(&mut game, 1, "C150");
    game.public.players[1].supply.grain = 2;

    // Player 0 (right neighbor of player 1 in clockwise 0->1->2->3) uses DayLaborer.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Player 1 can reuse DayLaborer via C150!
    assert!(game.legal_spaces().contains(&Space::DayLaborer));
    let food_before = game.public.players[1].supply.food;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("p1 reuses DayLaborer via C150");
    assert_eq!(game.public.players[1].supply.grain, 1); // paid 1 grain
    assert_eq!(game.public.players[1].supply.food, food_before + 2);
    assert_eq!(
        game.public.space_occupants.get(&Space::DayLaborer),
        Some(&2)
    );

    // Next cycle: p2, p3 take spaces, then p0 takes Forest (emptying accumulation).
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    // Forest is now an empty accumulation space -> C150 must NOT allow reusing it.
    assert!(
        !game.legal_spaces().contains(&Space::Forest),
        "C150 cannot reuse an empty accumulation space"
    );
    game.validate().expect("valid state after C150");
}

#[test]
fn d093_sheep_inspector_pays_sheep_and_food_to_recall_other_person_home() {
    let mut game = game_with_cards(2, 109);
    give_played(&mut game, 0, "D093");
    game.public.players[0].pet = Some(Animal::Sheep);
    game.public.players[0].supply.food = 3;

    // 1st person: p0 -> GrainSeeds
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    // p1 -> Forest
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // 2nd person: p0 -> DayLaborer -> triggers D093 pause offering placement 0 (GrainSeeds)
    let t = game
        .apply_interruptible(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("p0 uses DayLaborer");
    let Transition::Paused(pending) = t else {
        panic!("expected RecallPlacedPerson pause for D093");
    };
    assert!(matches!(
        &pending.kind,
        PendingKind::RecallPlacedPerson {
            source_card,
            candidates,
            sheep_cost: 1,
            food_cost: 2,
        } if source_card == "D093" && candidates == &vec![(0, Space::GrainSeeds)]
    ));

    game.resolve_pending_and_resume(PendingResolution::RecallPlacedPerson {
        chosen_placement_index: Some(0),
    })
    .expect("resolve D093 recall");

    // Paid 1 sheep + 2 food (had 3 + 2 from DayLaborer - 2 = 3), GrainSeeds is
    // vacated, and p0 now has workers_placed == 1 (so p0 can place again this round!).
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[0].supply.food, 3);
    assert!(!game.public.used.contains(&Space::GrainSeeds));
    assert_eq!(game.public.workers_placed[0], 1);
    game.validate().expect("valid state after D093");
}

#[test]
fn d094_henpecked_husband_recalls_first_person_on_second_person_build_rooms() {
    let mut game = game_with_cards(2, 110);
    give_played(&mut game, 0, "D094");
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;

    // 1st person: p0 -> GrainSeeds (not MeetingPlace)
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    // p1 -> Forest
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // 2nd person: p0 builds a room on FarmExpansion -> 1st person recalled home!
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("p0 builds room with 2nd person");

    assert!(!game.public.used.contains(&Space::GrainSeeds));
    assert_eq!(game.public.workers_placed[0], 1);
    game.validate().expect("valid state after D094");
}

#[test]
fn d094_henpecked_husband_does_not_recall_from_meeting_place() {
    let mut game = game_with_cards(2, 111);
    give_played(&mut game, 0, "D094");
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;

    // 1st person: p0 -> MeetingPlace
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::None,
    })
    .unwrap();
    // p1 -> Forest
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // 2nd person: p0 builds a room -> 1st person is on MeetingPlace, so NOT recalled.
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .unwrap();

    assert!(game.public.used.contains(&Space::MeetingPlace));
    assert_eq!(game.public.workers_placed[0], 2);
    game.validate()
        .expect("valid state after D094 MeetingPlace guard");
}

#[test]
fn d103_canal_boatman_places_unplaced_person_on_card_for_stone_or_grain_veg() {
    let mut game = game_with_cards(2, 112);
    give_played(&mut game, 0, "D103");
    game.public.players[0].supply.food = 1;

    let t = game
        .apply_interruptible(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("p0 uses Fishing");
    let Transition::Paused(pending) = t else {
        panic!("expected PlacePersonOnCardForGain pause for D103");
    };
    assert!(matches!(
        &pending.kind,
        PendingKind::PlacePersonOnCardForGain {
            source_card,
            food_cost: 1,
            options,
        } if source_card == "D103" && options.len() == 2
    ));

    // Choose option 0: 3 stone.
    game.resolve_pending_and_resume(PendingResolution::PlacePersonOnCardForGain {
        chosen_option: Some(0),
    })
    .expect("resolve D103 stone option");

    assert_eq!(game.public.players[0].supply.stone, 3);
    assert_eq!(game.public.workers_placed[0], 2); // 1 on Fishing + 1 on D103
    assert_eq!(
        game.public
            .workers_on_cards
            .get(&0)
            .and_then(|m| m.get("D103")),
        Some(&1)
    );
    game.validate().expect("valid state after D103");

    // Finish round 1 (p1 places both workers) -> round 2 clears workers_on_cards!
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 2);
    assert!(game.public.workers_on_cards.is_empty());
    game.validate()
        .expect("valid state in round 2 after D103 homecoming");
}

#[test]
fn d150_godly_spouse_recalls_first_person_on_second_person_family_growth() {
    let mut game = game_with_cards(4, 113);
    ensure_revealed(&mut game, RoundCard::FamilyGrowthWithRoom);
    give_played(&mut game, 0, "D150");
    // Give player 0 a 3rd room so FamilyGrowthWithRoom is legal.
    game.public.players[0].farm[1].tile = Tile::Room;

    // 1st person: p0 -> GrainSeeds
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    for sp in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        game.apply(Action {
            space: sp,
            detail: Detail::None,
        })
        .unwrap();
    }

    // 2nd person: p0 -> FamilyGrowthWithRoom -> 1st person recalled home!
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .expect("p0 grows family with 2nd person");

    assert_eq!(game.public.players[0].family, 3);
    assert!(!game.public.used.contains(&Space::GrainSeeds));
    assert_eq!(game.public.workers_placed[0], 1);
    game.validate().expect("valid state after D150");
}

#[test]
fn e010_straw_hat_moves_from_farmland_at_end_of_round_3_or_takes_food() {
    let mut game = game_with_cards(2, 114);
    give_played(&mut game, 0, "E010");
    // Advance to round 3 directly by completing rounds 1 and 2.
    for _ in 0..2 {
        for sp in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 3);

    // Round 3: p0 places on Farmland (cell 2) and DayLaborer; p1 places on Forest and ClayPit.
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Last worker of round 3 triggers E010 at end of work phase!
    let t = game
        .apply_interruptible(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("last worker of round 3 triggers E010");
    let Transition::Paused(pending) = t else {
        panic!("expected WorkPhaseEndMove pause for E010 in round 3");
    };
    assert_eq!(pending.player, 0);
    match &pending.kind {
        PendingKind::WorkPhaseEndMove {
            source_card,
            from_space,
            candidate_spaces,
            fallback_food,
        } => {
            assert_eq!(source_card, "E010");
            assert_eq!(*from_space, Space::Farmland);
            assert!(candidate_spaces.contains(&Space::GrainSeeds));
            assert_eq!(*fallback_food, 1);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let grain_before = game.public.players[0].supply.grain;
    let res = game
        .resolve_pending_and_resume(PendingResolution::WorkPhaseEndMove {
            chosen: Some(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }),
            take_fallback_food: false,
        })
        .expect("resolve E010 move to GrainSeeds");
    assert_eq!(res, Transition::Completed);
    assert_eq!(game.public.players[0].supply.grain, grain_before + 1);
    assert_eq!(game.public.round, 4); // Round 3 completed and advanced to round 4!
    game.validate().expect("valid state after E010");
}

#[test]
fn c150_parrot_breeder_reuses_right_neighbor_last_space_even_when_skipped() {
    let mut game = game_with_cards(4, 118);
    give_played(&mut game, 1, "C150");
    // Give player 1 three workers (more than right neighbor player 0's two workers).
    game.public.players[1].family = 3;
    game.public.work_quota[1] = 3;
    game.public.players[1].supply.grain = 2;

    // Cycle 1: p0 -> Farmland, p1 -> Forest, p2 -> ClayPit, p3 -> ReedBank
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();

    // Cycle 2: p0 (2nd & last worker) -> GrainSeeds, p1 -> Fishing, p2 -> ResourceMarket, p3 -> DayLaborer
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Now p0 has 0 workers left and is skipped; it is p1's 3rd turn!
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.workers_placed[0], game.public.work_quota[0]);
    assert!(
        game.legal_spaces().contains(&Space::GrainSeeds),
        "C150 should still allow reusing p0's last-used space (GrainSeeds) even after p0 was skipped"
    );
    let grain_before = game.public.players[1].supply.grain;
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("p1 reuses p0's GrainSeeds via C150 after p0 was skipped");
    // Paid 1 grain, gained 1 grain -> net 0 change
    assert_eq!(game.public.players[1].supply.grain, grain_before);
    game.validate()
        .expect("valid state after C150 skipped-neighbor reuse");
}

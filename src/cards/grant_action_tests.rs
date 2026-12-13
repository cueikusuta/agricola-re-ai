use crate::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_c_grant_action_cards, verified_band_d_cards, CardSet,
};
use crate::engine::{Action, Detail, Plant};
use crate::harvest::{FeedingPlan, SimpleHarvestDetails};
use crate::model::{Config, Crop, Game, Good, House, Improvement, RoundCard, Space, Tile};
use crate::pending::{
    GrantActionResolution, GrantActionType, PendingKind, PendingResolution, Transition,
};

fn grant_card_set(players: usize) -> CardSet {
    let mut target = vec!["B092", "C024", "C072", "D002", "D003"];
    if players >= 3 {
        target.push("A139");
    }
    if players >= 4 {
        target.push("C151");
    }
    let mut definitions: Vec<crate::cards::CardDefinition> = Vec::new();
    let mut extra = Vec::new();
    extra.extend(verified_band_a_cards());
    extra.extend(verified_band_b_cards());
    extra.extend(verified_band_c_cards());
    extra.extend(verified_band_c_grant_action_cards());
    extra.extend(verified_band_d_cards());
    for card in extra {
        if target.contains(&card.id.as_str()) && !definitions.iter().any(|c| c.id == card.id) {
            definitions.push(card);
        }
    }
    // Pad with simple filler cards so any player count (2..=4) has >= 7 of each kind per seat.
    let needed = players * 7;
    for i in 0..needed {
        definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            id: format!("filler_occ_{i}"),
            kind: crate::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![crate::cards::CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            id: format!("filler_minor_{i}"),
            kind: crate::cards::CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![crate::cards::CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    CardSet { definitions }
}

fn new_game_with_cards(players: usize, seed: u64) -> Game {
    let mut g = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        grant_card_set(players),
    )
    .expect("game should initialize");
    g.public.active_player = 0;
    g
}

#[test]
fn d002_on_play_grants_renovation_and_supports_decline_and_rollback() {
    let mut game = new_game_with_cards(2, 101);
    game.cards.hands[0] = vec!["D002".into()];
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    let play_d002 = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D002".into(),
        },
    };
    let transition = game
        .apply_with_plans(play_d002, None, None, &SimpleHarvestDetails)
        .expect("playing D002 should pause on GrantAction");
    let Transition::Paused(pending) = transition else {
        panic!("expected Paused(GrantAction), got {transition:?}");
    };
    assert_eq!(pending.player, 0);
    assert_eq!(
        pending.kind,
        PendingKind::GrantAction {
            source_card: "D002".into(),
            action_type: GrantActionType::Renovation,
        }
    );

    // Clone to test Decline path.
    let mut declined = game.clone();
    let res = declined
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Decline,
        })
        .expect("declining D002 renovation should succeed");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(declined.public.players[0].house, House::Wood);
    assert_eq!(declined.public.players[0].supply.clay, 2);

    // Resolve with Renovation on the main game.
    let res = game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Renovation,
        })
        .expect("renovation via D002 should succeed");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(game.public.players[0].supply.food, 0);

    // Insufficient resources: renovation fails atomically and leaves pending intact.
    let mut poor = new_game_with_cards(2, 102);
    poor.cards.hands[0] = vec!["D002".into()];
    poor.public.players[0].supply.food = 1;
    poor.public.players[0].supply.clay = 0;
    poor.public.players[0].supply.reed = 0;
    let t = poor
        .apply_with_plans(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "D002".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pause");
    assert!(matches!(t, Transition::Paused(_)));
    assert!(poor
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Renovation,
        })
        .is_err());
    assert!(poor.pending.is_some());
    assert!(poor
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Decline,
        })
        .is_ok());

    // Headless one-shot `apply` auto-declines without stalling.
    let mut headless = new_game_with_cards(2, 103);
    headless.cards.hands[0] = vec!["D002".into()];
    headless.public.players[0].supply.food = 1;
    headless
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D002".into(),
            },
        })
        .expect("headless apply should complete via default Decline");
    assert_eq!(headless.public.players[0].house, House::Wood);
    assert!(headless.pending.is_none());
}

#[test]
fn d003_on_play_grants_single_field_sow_without_harvesting_existing_fields() {
    let mut game = new_game_with_cards(2, 201);
    game.cards.hands[0] = vec!["D003".into()];
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    // Existing sown field must NOT be harvested when playing D003.
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    game.public.players[0].supply.grain = 2;

    let transition = game
        .apply_with_plans(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "D003".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("playing D003 should pause");
    let Transition::Paused(pending) = transition else {
        panic!("expected Paused");
    };
    assert_eq!(
        pending.kind,
        PendingKind::GrantAction {
            source_card: "D003".into(),
            action_type: GrantActionType::Sow { fields: 1 },
        }
    );
    // Existing sown field remained untouched (no premature field phase).
    assert_eq!(
        game.public.players[0].farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );

    // Attempting to sow 2 fields must be rejected.
    assert!(game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Sow {
                plantings: vec![
                    Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    },
                    Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    },
                ],
            },
        })
        .is_err());

    // Sowing 1 field succeeds.
    let res = game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }],
            },
        })
        .expect("sowing 1 field via D003 should succeed");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    assert_eq!(game.public.players[0].supply.grain, 1);
}

#[test]
fn a139_hollow_warden_grants_fireplace_only_and_hollow_food_bonus() {
    // 2-player game: A139 requires 3+ players, so it is rejected from a 2p pool.
    assert!(Game::with_cards(
        Config {
            players: 2,
            seed: 301,
            additional_action_space_enabled: false,
        },
        grant_card_set(3),
    )
    .is_err());

    // 3-player game: play A139, buy Fireplace2 (reject Hearth4), then test Hollow bonus.
    let mut game = new_game_with_cards(3, 302);
    game.cards.hands[0] = vec!["A139".into()];
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.food = 0;

    let transition = game
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A139".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("playing A139 in 3p should pause");
    let Transition::Paused(pending) = transition else {
        panic!("expected Paused");
    };
    assert_eq!(
        pending.kind,
        PendingKind::GrantAction {
            source_card: "A139".into(),
            action_type: GrantActionType::MajorImprovementFireplaceOnly,
        }
    );

    // Non-fireplace major improvement must be rejected.
    assert!(game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::MajorImprovement {
                improvement: Some(Improvement::Hearth4),
            },
        })
        .is_err());

    // Fireplace2 succeeds, paying 2 clay and removing it from market.
    let res = game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::MajorImprovement {
                improvement: Some(Improvement::Fireplace2),
            },
        })
        .expect("buying Fireplace2 via A139 should succeed");
    assert!(matches!(res, Transition::Completed));
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(!game
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2));
    assert_eq!(game.public.players[0].supply.clay, 3);

    // Advance turn back to player 0 and use Hollow -> +1 food.
    game.public.active_player = 0;
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Hollow,
        detail: Detail::None,
    })
    .expect("player 0 uses Hollow");
    assert_eq!(game.public.players[0].supply.food, food_before + 1);

    // Using Forest does not grant food.
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    let food_before_forest = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("player 0 uses Forest");
    assert_eq!(game.public.players[0].supply.food, food_before_forest);
}

#[test]
fn b092_little_stick_knitter_grants_family_growth_from_round_5_on_sheep_market() {
    // Round 4: Sheep Market does NOT trigger B092.
    let mut r4 = new_game_with_cards(2, 401);
    r4.public.round = 4;
    if !r4.public.revealed.contains(&RoundCard::SheepMarket) {
        r4.public.revealed.push(RoundCard::SheepMarket);
    }
    r4.public.animal_accumulations.insert(Space::SheepMarket, 1);
    r4.public.players[0].played_cards.push("B092".into());
    r4.public.players[0].farm[1].tile = Tile::Room;
    let t = r4
        .apply_with_plans(
            Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(crate::engine::AnimalPlan {
                    animal: crate::model::Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("round 4 sheep market should complete without B092 grant");
    assert!(matches!(t, Transition::Completed));
    assert_eq!(r4.public.players[0].family, 2);

    // Round 5 with empty room: Sheep Market pauses for FamilyGrowth { requires_room: true }.
    let mut r5 = new_game_with_cards(2, 402);
    r5.public.round = 5;
    if !r5.public.revealed.contains(&RoundCard::SheepMarket) {
        r5.public.revealed.push(RoundCard::SheepMarket);
    }
    r5.public.animal_accumulations.insert(Space::SheepMarket, 1);
    r5.public.players[0].played_cards.push("B092".into());
    r5.public.players[0].farm[1].tile = Tile::Room; // 3 rooms for 2 family
    let t = r5
        .apply_with_plans(
            Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(crate::engine::AnimalPlan {
                    animal: crate::model::Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("round 5 sheep market should pause on B092");
    let Transition::Paused(pending) = t else {
        panic!("expected Paused");
    };
    assert_eq!(pending.player, 0);
    assert_eq!(
        pending.kind,
        PendingKind::GrantAction {
            source_card: "B092".into(),
            action_type: GrantActionType::FamilyGrowth {
                requires_room: true
            },
        }
    );
    let res = r5
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::FamilyGrowth,
        })
        .expect("B092 family growth with empty room should succeed");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(r5.public.players[0].family, 3);
    assert_eq!(r5.public.players[0].newborns, 1);

    // Round 5 without empty room: FamilyGrowth is rejected, Decline succeeds.
    let mut no_room = new_game_with_cards(2, 403);
    no_room.public.round = 5;
    if !no_room.public.revealed.contains(&RoundCard::SheepMarket) {
        no_room.public.revealed.push(RoundCard::SheepMarket);
    }
    no_room
        .public
        .animal_accumulations
        .insert(Space::SheepMarket, 1);
    no_room.public.players[0].played_cards.push("B092".into());
    let t = no_room
        .apply_with_plans(
            Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(crate::engine::AnimalPlan {
                    animal: crate::model::Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pause");
    assert!(matches!(t, Transition::Paused(_)));
    assert!(no_room
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::FamilyGrowth,
        })
        .is_err());
    assert!(no_room
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Decline,
        })
        .is_ok());
    assert_eq!(no_room.public.players[0].family, 2);
}

#[test]
fn c151_sowing_director_triggers_only_when_other_player_uses_grain_utilization() {
    // 3-player game: C151 requires 4+ players, so it is rejected from a 3p pool.
    assert!(Game::with_cards(
        Config {
            players: 3,
            seed: 501,
            additional_action_space_enabled: false,
        },
        grant_card_set(4),
    )
    .is_err());

    // 4-player game: Player 0 owns C151.
    let mut game = new_game_with_cards(4, 502);
    game.public.players[0].played_cards.push("C151".into());
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 2;
    if !game.public.revealed.contains(&RoundCard::GrainUtilization) {
        game.public.revealed.push(RoundCard::GrainUtilization);
    }

    // Owner using GrainUtilization does NOT trigger C151.
    let mut owner_use = game.clone();
    owner_use.public.active_player = 0;
    let t = owner_use
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("owner using GrainUtilization");
    assert!(matches!(t, Transition::Completed));

    // Another player using Farmland does NOT trigger C151.
    let mut other_farmland = game.clone();
    other_farmland.public.active_player = 1;
    let t = other_farmland
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("other player using Farmland");
    assert!(matches!(t, Transition::Completed));

    // Another player (Player 1) using GrainUtilization grants unlimited Sow to Player 0!
    game.public.active_player = 1;
    game.public.players[1].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[1].supply.grain = 1;
    let t = game
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("other player using GrainUtilization should pause for owner's C151");
    let Transition::Paused(pending) = t else {
        panic!("expected Paused");
    };
    assert_eq!(pending.player, 0);
    assert_eq!(
        pending.kind,
        PendingKind::GrantAction {
            source_card: "C151".into(),
            action_type: GrantActionType::Sow { fields: 0 },
        }
    );

    let res = game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::Sow {
                plantings: vec![
                    Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    },
                    Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    },
                ],
            },
        })
        .expect("owner sowing 2 fields via C151 should succeed");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn c024_bed_in_the_grain_field_prereq_and_next_harvest_only_family_growth() {
    // Prerequisite: 1 grain field.
    let mut prereq_game = new_game_with_cards(2, 601);
    for h in &mut prereq_game.cards.hands {
        h.retain(|id| id != "C024");
    }
    prereq_game.cards.undealt.retain(|id| id != "C024");
    prereq_game.cards.hands[0].push("C024".into());
    assert!(prereq_game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C024".into(),
            },
        })
        .is_err());
    prereq_game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    prereq_game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C024".into(),
            },
        })
        .expect("C024 should be playable with 1 grain field");

    // Case 1: Empty room at first harvest -> family grows by 1, second harvest does NOT grow again.
    let mut game = new_game_with_cards(2, 602);
    game.public.round = 4; // Harvest round
    game.public.players[0].played_cards.push("C024".into());
    game.public.players[0].farm[1].tile = Tile::Room; // 3 rooms, 2 family
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    let plans = vec![FeedingPlan::default(), FeedingPlan::default()];
    game.harvest(
        &plans,
        &[
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
            },
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
            },
        ],
    )
    .expect("first harvest");
    assert_eq!(game.public.players[0].family, 3);

    // Add a 4th room and run a second harvest: C024 must NOT trigger again.
    game.public.players[0].farm[2].tile = Tile::Room;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game.harvest(
        &plans,
        &[
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
            },
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
            },
        ],
    )
    .expect("second harvest");
    assert_eq!(game.public.players[0].family, 3);

    // Case 2: No empty room at first harvest -> no growth, and still consumed for later harvests.
    let mut no_room = new_game_with_cards(2, 603);
    no_room.public.round = 4;
    no_room.public.players[0].played_cards.push("C024".into());
    no_room.public.players[0].supply.food = 10;
    no_room.public.players[1].supply.food = 10;
    no_room
        .harvest(
            &plans,
            &[
                crate::breeding::BreedingPlan {
                    births: vec![],
                    before_birth: None,
                },
                crate::breeding::BreedingPlan {
                    births: vec![],
                    before_birth: None,
                },
            ],
        )
        .expect("first harvest without room");
    assert_eq!(no_room.public.players[0].family, 2);
    // Build a 3rd room before the second harvest: still must NOT trigger.
    no_room.public.players[0].farm[1].tile = Tile::Room;
    no_room.public.players[0].supply.food = 10;
    no_room.public.players[1].supply.food = 10;
    no_room
        .harvest(
            &plans,
            &[
                crate::breeding::BreedingPlan {
                    births: vec![],
                    before_birth: None,
                },
                crate::breeding::BreedingPlan {
                    births: vec![],
                    before_birth: None,
                },
            ],
        )
        .expect("second harvest after missed first harvest");
    assert_eq!(no_room.public.players[0].family, 2);
}

#[test]
fn c072_end_to_end_yields_fields_and_executes_granted_major_improvement() {
    let mut game = new_game_with_cards(3, 701);
    game.cards.hands[0] = vec!["C072".into()];
    // Two dummy occupations in played_cards to satisfy MinimumOccupations(2).
    game.public.players[0].played_cards.push("B092".into());
    game.public.players[0].played_cards.push("A139".into());
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };

    let t = game
        .apply_with_plans(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C072".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("playing C072 should yield fields and pause on GrantAction");
    let Transition::Paused(pending) = t else {
        panic!("expected Paused");
    };
    assert_eq!(
        pending.kind,
        PendingKind::GrantAction {
            source_card: "C072".into(),
            action_type: GrantActionType::MajorOrMinorImprovement,
        }
    );
    // Field phase already yielded 1 grain.
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);

    // Resolve the granted Major Improvement action to buy Fireplace2.
    let res = game
        .resolve_pending_and_resume(PendingResolution::GrantAction {
            chosen_action: GrantActionResolution::MajorImprovement {
                improvement: Some(Improvement::Fireplace2),
            },
        })
        .expect("C072 granted Fireplace2 purchase should succeed");
    assert!(matches!(res, Transition::Completed));
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(game.public.players[0].supply.clay, 0);
}

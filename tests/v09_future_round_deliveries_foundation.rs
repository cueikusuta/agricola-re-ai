use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination, RoundCountSource,
    RoundSpaceBuildTrigger, RoundSpacePlacementPattern, RoundSpacePlacementSpec, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, House, Improvement, Player, RoundSpaceAction,
    RoundSpacePayload, Space, Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution};

fn make_card(
    id: &str,
    kind: CardKind,
    effects: Vec<CardEffect>,
    post_play: PostPlayDestination,
) -> CardDefinition {
    CardDefinition {
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects,
        post_play,
        use_limit: None,
    }
}

fn game_with_cards(seed: u64, players: usize, mut defs: Vec<CardDefinition>) -> Game {
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
    let mut occ_in_hand0 = 0usize;
    let mut minor_in_hand0 = 0usize;
    for def in &defs {
        hands[0].push(def.id.clone());
        match def.kind {
            CardKind::Occupation => occ_in_hand0 += 1,
            CardKind::MinorImprovement => minor_in_hand0 += 1,
        }
    }
    let mut pad_idx = 0usize;
    for (p, hand) in hands.iter_mut().enumerate() {
        let occ_needed = 7usize.saturating_sub(if p == 0 { occ_in_hand0 } else { 0 });
        for _ in 0..occ_needed {
            let id = format!("PAD_OCC_{pad_idx}");
            pad_idx += 1;
            defs.push(make_card(
                &id,
                CardKind::Occupation,
                vec![],
                PostPlayDestination::PlayedArea,
            ));
            hand.push(id);
        }
        let minor_needed = 7usize.saturating_sub(if p == 0 { minor_in_hand0 } else { 0 });
        for _ in 0..minor_needed {
            let id = format!("PAD_MIN_{pad_idx}");
            pad_idx += 1;
            defs.push(make_card(
                &id,
                CardKind::MinorImprovement,
                vec![],
                PostPlayDestination::PlayedArea,
            ));
            hand.push(id);
        }
    }
    let card_set = CardSet { definitions: defs };
    let config = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards_and_hands_with_start_player(config, card_set, hands, 0)
        .expect("create game with custom card set")
}

fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
    game.cards.hands[player].retain(|id| id != card_id);
    game.cards.undealt.retain(|id| id != card_id);
    if !game.public.players[player]
        .played_cards
        .iter()
        .any(|id| id == card_id)
    {
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
    }
}

fn advance_to_next_round(game: &mut Game) {
    let start_round = game.public.round;
    let mut guard = 0;
    while game.public.round == start_round && !game.public.finished {
        guard += 1;
        assert!(guard < 200, "stuck advancing round {start_round}");
        if let Some(pending) = game.pending.clone() {
            match pending.kind {
                PendingKind::RoundSpace { .. } => {
                    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
                        entry: 0,
                        detail: None,
                    })
                    .expect("decline pending round space");
                }
                _ => panic!("unexpected pending decision: {:?}", pending.kind),
            }
            continue;
        }
        let legal = game.legal_spaces();
        let space = *legal
            .iter()
            .find(|s| {
                matches!(
                    s,
                    Space::DayLaborer
                        | Space::Forest
                        | Space::ClayPit
                        | Space::ReedBank
                        | Space::Fishing
                        | Space::GrainSeeds
                        | Space::Copse
                        | Space::Grove
                )
            })
            .unwrap_or(&legal[0]);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("apply simple worker action");
    }
}

#[test]
fn ledger_driven_auto_collection_works_after_pass_left_and_isolates_owners() {
    let card = make_card(
        "T_PASS_LEFT",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayPlaceOnRoundSpacesSpec {
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 2,
                }),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::LeftNeighborHand,
    );
    let mut game = game_with_cards(101, 2, vec![card]);
    let food_before = game.public.players[0].supply.food;

    // Player 0 plays T_PASS_LEFT in round 1; card moves to player 1's hand.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_PASS_LEFT".to_owned(),
        },
    })
    .expect("player 0 plays pass-left card");
    assert!(!game.public.players[0]
        .played_cards
        .contains(&"T_PASS_LEFT".to_owned()));
    assert!(game.cards.hands[1].contains(&"T_PASS_LEFT".to_owned()));
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&2)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&3)
            .map(Vec::len),
        Some(1)
    );

    // Advance into round 2: player 0 receives 2 food despite card no longer in played_cards.
    advance_to_next_round(&mut game);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&2));

    // Player 1 now plays the same passed card in round 2 -> schedules R3 and R4 for player 1 only.
    let p1_food_before = game.public.players[1].supply.food;
    let p0_food_r2 = game.public.players[0].supply.food;
    // Player 0 takes a filler turn first so player 1 can take MeetingPlace.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("p0 filler");
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_PASS_LEFT".to_owned(),
        },
    })
    .expect("player 1 plays passed card");
    assert_eq!(
        game.public.players[1]
            .round_space_deliveries
            .get(&3)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        game.public.players[1]
            .round_space_deliveries
            .get(&4)
            .map(Vec::len),
        Some(1)
    );

    // Advance into round 3: both players collect their own isolated R3 deliveries.
    advance_to_next_round(&mut game);
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.food, p0_food_r2 + 2);
    assert_eq!(game.public.players[1].supply.food, p1_food_before + 2);
}

#[test]
fn round_14_overflow_preserves_per_round_positions_and_alternating_phase() {
    // B046-style PerRound: R+1..4 food 1, R+5 stone 1. Played in R11 -> R12..14 food 1, stone discarded.
    let per_round_card = make_card(
        "T_PER_ROUND",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayPlaceOnRoundSpacesSpec {
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5]),
                pattern: RoundSpacePlacementPattern::PerRound(vec![
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Stone,
                        amount: 1,
                    },
                ]),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    // E120-style Alternating: wood / clay for 6 rounds. Played in R11 -> R12=wood, R13=clay, R14=wood.
    let alternating_card = make_card(
        "T_ALTERNATING",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayPlaceOnRoundSpacesSpec {
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5, 6]),
                pattern: RoundSpacePlacementPattern::Alternating(vec![
                    RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    },
                ]),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(102, 2, vec![per_round_card, alternating_card]);
    while game.public.round < 11 {
        game.start_round().unwrap();
    }

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_PER_ROUND".to_owned(),
        },
    })
    .expect("play per_round card in R11");

    let ledger = &game.public.players[0].round_space_deliveries;
    assert_eq!(ledger.keys().copied().collect::<Vec<_>>(), vec![12, 13, 14]);
    for r in [12, 13, 14] {
        assert_eq!(
            ledger[&r][0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1
            }
        );
    }

    // Play alternating card in R11 via MajorImprovement (minor play)
    game.public.players[0].round_space_deliveries.clear();
    game.public.used.clear();
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_ALTERNATING".to_owned(),
        },
    })
    .expect("play alternating card in R11");

    let ledger = &game.public.players[0].round_space_deliveries;
    assert_eq!(ledger.keys().copied().collect::<Vec<_>>(), vec![12, 13, 14]);
    assert_eq!(
        ledger[&12][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1
        }
    );
    assert_eq!(
        ledger[&13][0].payload,
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1
        }
    );
    assert_eq!(
        ledger[&14][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1
        }
    );

    // Zero-delivery play in R14 must remain legal and leave the ledger empty.
    while game.public.round < 14 {
        game.start_round().unwrap();
    }
    game.public.players[0].round_space_deliveries.clear();
    game.public.players[0]
        .played_cards
        .retain(|id| id != "T_PER_ROUND");
    game.cards.hands[0].push("T_PER_ROUND".to_owned());
    game.public.used.clear();
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_PER_ROUND".to_owned(),
        },
    })
    .expect("zero-delivery play in R14 must be legal");
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

#[test]
fn next_n_from_set_and_remaining_targets_resolve_correctly() {
    let p = Player::new(0, 2);
    // D067: first 3 upcoming rounds in {4, 7, 9, 11, 13, 14}
    let set_target = RoundSpaceTargets::NextNFromSet {
        rounds: vec![4, 7, 9, 11, 13, 14],
        count: 3,
    };
    assert_eq!(set_target.resolve(4, &p), vec![Some(7), Some(9), Some(11)]);
    assert_eq!(set_target.resolve(11, &p), vec![Some(13), Some(14)]);
    assert_eq!(set_target.resolve(14, &p), Vec::<Option<u8>>::new());

    assert_eq!(
        RoundSpaceTargets::Remaining.resolve(11, &p),
        vec![Some(12), Some(13), Some(14)]
    );
    assert_eq!(
        RoundSpaceTargets::RemainingEven.resolve(10, &p),
        vec![Some(12), Some(14)]
    );
    assert_eq!(
        RoundSpaceTargets::RemainingOdd.resolve(10, &p),
        vec![Some(11), Some(13)]
    );
}

#[test]
fn bundle_pattern_places_multiple_goods_on_same_round_and_collects_all() {
    // E119-style Bundle: place 4 wood AND 4 clay on R9.
    let bundle_card = make_card(
        "T_BUNDLE",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayPlaceOnRoundSpacesSpec {
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Absolute(vec![2]),
                pattern: RoundSpacePlacementPattern::Bundle(vec![
                    RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 4,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 4,
                    },
                ]),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(103, 2, vec![bundle_card]);
    let wood_before = game.public.players[0].supply.wood;
    let clay_before = game.public.players[0].supply.clay;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_BUNDLE".to_owned(),
        },
    })
    .expect("play bundle card");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&2)
            .map(Vec::len),
        Some(2)
    );

    advance_to_next_round(&mut game);
    assert_eq!(game.public.round, 2);
    assert!(game.public.players[0].supply.wood >= wood_before + 4);
    assert!(game.public.players[0].supply.clay >= clay_before + 4);
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&2));
}

#[test]
fn dynamic_next_n_resolves_wood_sheep_sown_and_fences_built_delta() {
    let mut prev = Player::new(0, 2);
    prev.supply.wood = 3;
    let mut curr = prev.clone();
    curr.supply.wood = 3;
    curr.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    curr.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    curr.fences.insert((0, 1));
    curr.fences.insert((1, 2));
    curr.fences.insert((2, 3));

    assert_eq!(
        RoundSpaceTargets::DynamicNextN(RoundCountSource::WoodInStock).resolve(12, &curr),
        vec![Some(13), Some(14), None]
    );
    assert_eq!(
        RoundSpaceTargets::DynamicNextN(RoundCountSource::SownFields).resolve(5, &curr),
        vec![Some(6), Some(7)]
    );
    assert_eq!(
        RoundSpaceTargets::DynamicNextN(RoundCountSource::FencesBuiltThisEvent).resolve_with_delta(
            4,
            &curr,
            Some(&prev)
        ),
        vec![Some(5), Some(6), Some(7)]
    );
}

#[test]
fn after_worker_multi_use_stacking_mixes_goods_and_animals_across_rounds() {
    // D147-style: after using DayLaborer, place R+1 food 1, R+2 food 1, R+3 boar 1.
    let trapper = make_card(
        "T_TRAPPER",
        CardKind::Occupation,
        vec![CardEffect::AfterWorkerPlaceOnRoundSpaces {
            spaces: vec![Space::DayLaborer],
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                pattern: RoundSpacePlacementPattern::PerRound(vec![
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1,
                    },
                ]),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(104, 2, vec![trapper]);
    move_to_played(&mut game, 0, "T_TRAPPER");

    // Round 1: player 0 uses DayLaborer -> R2 food 1, R3 food 1, R4 boar 1.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("R1 DayLaborer");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&2)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&3)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&4)
            .map(Vec::len),
        Some(1)
    );

    // Advance to Round 2 (R2 food 1 collected).
    advance_to_next_round(&mut game);
    assert_eq!(game.public.round, 2);

    // Round 2: player 0 uses DayLaborer again -> R3 gets 2nd food 1, R4 gets food 1 stacked with boar 1, R5 gets boar 1.
    if game.public.active_player != 0 {
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("p1 filler");
    }
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("R2 DayLaborer");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&3)
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&4)
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&5)
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn after_good_gain_same_round_multi_fire_stacks_on_next_round() {
    // E047-style: each time owner gains >=1 wood from an action space, place 1 food on R+1.
    let sap_collector = make_card(
        "T_SAP",
        CardKind::MinorImprovement,
        vec![CardEffect::AfterGoodGainPlaceOnRoundSpaces {
            good: Good::Wood,
            min_amount: 1,
            from_action_space_only: true,
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(105, 3, vec![sap_collector]);
    move_to_played(&mut game, 0, "T_SAP");

    // Round 1: player 0 visits Forest (wood) -> 1st stack entry on R2.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("p0 Forest");
    // Player 1 & 2 take non-wood filler actions.
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("p1");
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("p2");

    // Player 0 visits Grove (2nd wood space in the same round) -> 2nd stack entry on R2.
    game.apply(Action {
        space: Space::Grove,
        detail: Detail::None,
    })
    .expect("p0 Grove");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&2)
            .map(Vec::len),
        Some(2)
    );

    let food_before = game.public.players[0].supply.food;
    advance_to_next_round(&mut game);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
}

#[test]
fn buy_payload_action_accept_reject_insufficient_and_decline() {
    let greenhouse = make_card(
        "T_GREENHOUSE",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayPlaceOnRoundSpacesSpec {
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Vegetable,
                    amount: 1,
                }),
                action: Some(RoundSpaceAction::BuyPayload {
                    cost: vec![(Good::Food, 1)],
                }),
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::LeftNeighborHand,
    );
    let mut game = game_with_cards(106, 2, vec![greenhouse]);
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.vegetable = 0;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_GREENHOUSE".to_owned(),
        },
    })
    .expect("play greenhouse");

    // Advance to R2 -> PendingKind::RoundSpace offered to player 0.
    let mut guard = 0;
    while game.public.round == 1 {
        guard += 1;
        assert!(guard < 50);
        let legal = game.legal_spaces();
        let space = *legal
            .iter()
            .find(|s| {
                matches!(
                    s,
                    Space::Forest | Space::ClayPit | Space::ReedBank | Space::GrainSeeds
                )
            })
            .unwrap_or(&legal[0]);
        let _ = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .expect("filler");
    }
    assert_eq!(game.public.round, 2);
    assert!(matches!(
        game.pending.as_ref().map(|p| &p.kind),
        Some(PendingKind::RoundSpace { round: 2, .. })
    ));

    // Accept BuyPayload in R2: pays 1 food, gains 1 vegetable.
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(Detail::None),
    })
    .expect("accept BuyPayload");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.vegetable, 1);

    // Advance to R3 with 0 food: accepting must fail, declining must discard without gaining vegetable.
    while game.public.round == 2 {
        let legal = game.legal_spaces();
        let space = *legal
            .iter()
            .find(|s| {
                matches!(
                    s,
                    Space::Forest | Space::ClayPit | Space::ReedBank | Space::GrainSeeds
                )
            })
            .unwrap_or(&legal[0]);
        let _ = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .expect("filler");
    }
    assert_eq!(game.public.round, 3);
    assert!(game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::None),
        })
        .is_err());
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    })
    .expect("decline BuyPayload");
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&3));
}

#[test]
fn save_load_replay_verifies_automatic_round_space_deliveries() {
    let card = make_card(
        "T_AUTO_REPLAY",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayPlaceOnRoundSpacesSpec {
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![2]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Clay,
                    amount: 3,
                }),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(107, 2, vec![card]);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "T_AUTO_REPLAY".to_owned(),
        },
    })
    .expect("play card");

    // Clean save/load roundtrip succeeds.
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load valid save");
    assert_eq!(
        loaded.public.players[0].round_space_deliveries,
        game.public.players[0].round_space_deliveries
    );

    // Tampering with an automatic (`action: None`) delivery in the save JSON must be rejected by F9 replay check.
    let mut tampered: serde_json::Value = serde_json::from_str(&saved).expect("parse save");
    tampered["public"]["players"][0]["round_space_deliveries"]["3"][0]["payload"]["amount"] =
        serde_json::json!(99);
    let tampered_json = serde_json::to_string(&tampered).expect("serialize tampered");
    assert!(
        Game::load_json(&tampered_json).is_err(),
        "tampered automatic round-space delivery must fail load replay verification"
    );
}

#[test]
fn after_renovation_multi_use_stacking_vs_once_per_game() {
    let stacking = make_card(
        "T_RENO_STACK",
        CardKind::Occupation,
        vec![CardEffect::AfterRenovationPlaceOnRoundSpacesSpec {
            require_non_wood: true,
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let once = make_card(
        "T_RENO_ONCE",
        CardKind::Occupation,
        vec![CardEffect::AfterRenovationPlaceOnRoundSpacesSpec {
            require_non_wood: true,
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                }),
                action: None,
                from_supply: false,
                once_per_game: true,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(108, 2, vec![stacking, once]);
    move_to_played(&mut game, 0, "T_RENO_STACK");
    move_to_played(&mut game, 0, "T_RENO_ONCE");
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.stone = 5;
    game.public.players[0].supply.reed = 5;
    while !game
        .public
        .revealed
        .contains(&agricola_re_ai::model::RoundCard::HouseRedevelopment)
    {
        game.start_round().unwrap();
    }
    let r1 = game.public.round;

    // 1st renovation: Wood -> Clay in r1.
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("1st renovation");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&(r1 + 1))
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&(r1 + 2))
            .map(Vec::len),
        Some(2)
    );

    // 2nd renovation: Clay -> Stone in r1 + 1.
    game.start_round().unwrap();
    game.public.used.clear();
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("2nd renovation");
    assert_eq!(game.public.players[0].house, House::Stone);
    // r1 + 2 had 1 T_RENO_STACK + 1 T_RENO_ONCE from r1, and now gets a 2nd T_RENO_STACK from r1 + 1
    // (T_RENO_ONCE does NOT refire because once_per_game == true).
    let r7_stack_count = game.public.players[0]
        .round_space_deliveries
        .get(&(r1 + 2))
        .map(|v| v.iter().filter(|d| d.card_id == "T_RENO_STACK").count())
        .unwrap_or(0);
    let r7_once_count = game.public.players[0]
        .round_space_deliveries
        .get(&(r1 + 2))
        .map(|v| v.iter().filter(|d| d.card_id == "T_RENO_ONCE").count())
        .unwrap_or(0);
    assert_eq!(r7_stack_count, 2);
    assert_eq!(r7_once_count, 1);
}

#[test]
fn after_build_major_improvement_places_on_round_spaces() {
    let card = make_card(
        "T_AFTER_MAJOR",
        CardKind::MinorImprovement,
        vec![CardEffect::AfterBuildPlaceOnRoundSpaces {
            kind: RoundSpaceBuildTrigger::MajorImprovement,
            spec: RoundSpacePlacementSpec {
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                pattern: RoundSpacePlacementPattern::Uniform(RoundSpacePayload::Good {
                    good: Good::Grain,
                    amount: 1,
                }),
                action: None,
                from_supply: false,
                once_per_game: false,
            },
        }],
        PostPlayDestination::PlayedArea,
    );
    let mut game = game_with_cards(109, 2, vec![card]);
    move_to_played(&mut game, 0, "T_AFTER_MAJOR");
    game.public.players[0].supply.clay = 5;
    while !game
        .public
        .revealed
        .contains(&agricola_re_ai::model::RoundCard::MajorImprovement)
    {
        game.start_round().unwrap();
    }
    let r = game.public.round;

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    })
    .expect("buy Fireplace2");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&(r + 1))
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .get(&(r + 2))
            .map(Vec::len),
        Some(1)
    );
}

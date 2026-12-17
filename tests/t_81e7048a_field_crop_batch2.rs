use agricola_re_ai::breeding::{BirthChoice, BirthDestination, BreedingPlan};
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_basic_card_set,
    CardKind,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::{B165HarvestPlan, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Improvement, Observation, RoundCard, Space, Tile,
};
use agricola_re_ai::pending::{MajorOrMinorChoice, PendingKind, PendingResolution, Transition};

fn setup_game(target_ids: &[&str]) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    for def in verified_band_a_cards()
        .into_iter()
        .chain(verified_band_b_cards())
        .chain(verified_band_c_cards())
    {
        if target_ids.contains(&def.id.as_str()) {
            set.definitions.push(def);
        }
    }
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !target_ids.contains(&c.id.as_str()));
        for hand in &mut hands {
            for _ in 0..7 {
                if let Some(c) = cards.next() {
                    hand.push(c.id.clone());
                }
            }
        }
    }
    let mut occ_idx = 0usize;
    let mut minor_idx = 7usize;
    for &id in target_ids {
        let kind = set.definition(id).unwrap().kind;
        if kind == CardKind::Occupation {
            hands[0][occ_idx] = id.to_owned();
            occ_idx += 1;
        } else {
            hands[0][minor_idx] = id.to_owned();
            minor_idx += 1;
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn a113_places_under_crop_vegetable_on_lesson_and_promotes_on_harvest() {
    let mut game = setup_game(&["A113"]);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };

    // Playing A113 itself uses Lessons, which triggers A113 after play on eligible
    // >= 3 grain fields (cell 1 gets under-crop vegetable, cell 2 does not).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A113".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].under_crop_overlay.get(1), 1);
    assert_eq!(game.public.players[0].under_crop_overlay.get(2), 0);

    // Harvest cell 1 three times via C072/overlay promotion check: after 3rd grain
    // is harvested, under-crop vegetable promotes to top of field 1.
    for _ in 0..2 {
        let p = &mut game.public.players[0];
        let res = p
            .under_crop_overlay
            .harvest_one_with_promotion(&mut p.farm, &mut p.supply, 1)
            .unwrap();
        assert_eq!(res, Some((Crop::Grain, false)));
    }
    let res3 = {
        let p = &mut game.public.players[0];
        p.under_crop_overlay
            .harvest_one_with_promotion(&mut p.farm, &mut p.supply, 1)
            .unwrap()
    };
    assert_eq!(res3, Some((Crop::Grain, true)));
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );
}

#[test]
fn b165_exchanges_grain_fields_for_boar_before_harvest() {
    let mut game = setup_game(&["B165"]);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[4].stable = true;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B165".into(),
        },
    })
    .unwrap();

    // Advance to end of round 4 (first harvest).
    game.public.round = 4;
    while game.public.revealed.len() < 4 {
        let card = game.hidden_round_deck.remove(0);
        game.public.revealed.push(card);
    }
    game.public.workers_placed = vec![2, 1];
    game.public.active_player = 1;

    let mut feeding = vec![FeedingPlan::default(); 2];
    feeding[0].b165_boar_exchange = Some(B165HarvestPlan {
        fields: vec![1, 2, 3],
        animal_plan: AnimalPlan {
            animal: Animal::Boar,
            to_pastures: vec![],
            to_stables: vec![4, 4],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        },
    });
    // Wait: stable holds 1 animal; place 1 in stable 4 and 1 as pet!
    feeding[0].b165_boar_exchange.as_mut().unwrap().animal_plan = AnimalPlan {
        animal: Animal::Boar,
        to_pastures: vec![],
        to_stables: vec![4],
        pet: true,
        cook: 0,
        discard: 0,
        to_cards: vec![],
    };

    struct FixedFeedingPolicy(FeedingPlan);
    impl HarvestDetailPolicy for FixedFeedingPolicy {
        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
            if obs.player_id == 0 {
                self.0.clone()
            } else {
                FeedingPlan::default()
            }
        }
        fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
            if obs.player_id == 0 {
                BreedingPlan {
                    births: vec![BirthChoice {
                        species: Animal::Boar,
                        destination: BirthDestination::Discard,
                    }],
                    before_birth: None,
                }
            } else {
                BreedingPlan {
                    births: vec![],
                    before_birth: None,
                }
            }
        }
    }
    let policy = FixedFeedingPolicy(feeding[0].clone());
    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &policy,
    )
    .unwrap();

    // Discarded 1 grain each from fields 1, 2, 3 (leaving 1 each, then field phase harvests 1 each -> 0).
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 2);
    assert_eq!(game.public.players[0].supply.grain, 3);
}

#[test]
fn c018_and_c069_anytime_field_actions() {
    let mut game = setup_game(&["C018", "C069"]);
    if let Some(pos) = game
        .hidden_round_deck
        .iter()
        .position(|&c| c == RoundCard::MajorImprovement)
    {
        let card = game.hidden_round_deck.remove(pos);
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
    }
    game.public.players[0].supply.wood = 2;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    // Play C018 (costs 2 wood)
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C018".into(),
        },
    })
    .unwrap();
    // P1 takes a turn
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // Now it's P0's turn: apply C069 after playing it, and apply C018!
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C069".into(),
        },
    })
    .unwrap();
    // P1 takes turn, back to round 2 P0's turn
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();

    // C069: replace 3 grain in field 1 with 1 vegetable
    game.apply_c069_land_consolidation(0, 1).unwrap();
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );

    // C018: >= 3 planted fields (1, 2, 3) -> clear field 2 and plow empty cell 4
    let discarded = game.apply_c018_turnplow(0, 2, 4).unwrap();
    assert_eq!(discarded, (Crop::Grain, 1));
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
    assert_eq!(
        game.public.players[0].farm[4].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
}

#[test]
fn c072_runs_field_harvest_and_grants_major_or_minor_improvement_action() {
    let mut game = setup_game(&["C072"]);
    if let Some(pos) = game
        .hidden_round_deck
        .iter()
        .position(|&c| c == RoundCard::MajorImprovement)
    {
        let card = game.hidden_round_deck.remove(pos);
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
    }
    let mut moved = 0;
    for prefix in ['A', 'B', 'C', 'D', 'E'] {
        for num in 85..=168 {
            if moved >= 2 {
                break;
            }
            let id = format!("{prefix}{num:03}");
            if game
                .card_set
                .definition(&id)
                .is_some_and(|c| c.kind == CardKind::Occupation)
                && !game.public.players[0].played_cards.contains(&id)
            {
                game.public.players[0].played_cards.push(id);
                moved += 1;
            }
        }
    }
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.clay = 2; // enough for Fireplace2
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };

    let transition = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".into(),
            },
        })
        .unwrap();

    // Field harvest already ran on play!
    assert_eq!(game.public.players[0].supply.grain, 1);
    let Transition::Paused(pending) = transition else {
        panic!("expected HarvestFestivalImprovementAction pending decision");
    };
    let PendingKind::HarvestFestivalImprovementAction {
        available_majors, ..
    } = &pending.kind
    else {
        panic!("unexpected pending kind: {:?}", pending.kind);
    };
    let fp_idx = available_majors
        .iter()
        .position(|opt| opt.improvement_id == Improvement::Fireplace2.id())
        .expect("Fireplace2 should be payable");

    game.resolve_pending_and_resume(PendingResolution::HarvestFestivalImprovementAction {
        choice: Some(MajorOrMinorChoice::Major {
            improvement_index: fp_idx,
        }),
    })
    .unwrap();

    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
}

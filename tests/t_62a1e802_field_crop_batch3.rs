use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, verified_band_e_cards, verified_basic_card_set,
    CardKind,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Crop, Game, Observation, RoundCard, Space, Tile};

fn setup_game(target_ids: &[&str]) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    for def in verified_band_c_cards()
        .into_iter()
        .chain(verified_band_d_cards())
        .chain(verified_band_e_cards())
    {
        if target_ids.contains(&def.id.as_str()) && set.definition(&def.id).is_none() {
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

struct P0FeedingPolicy(FeedingPlan);
impl HarvestDetailPolicy for P0FeedingPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == 0 {
            self.0.clone()
        } else {
            FeedingPlan::default()
        }
    }
}

#[test]
fn c108_skips_next_harvest_then_disarms() {
    let mut game = setup_game(&["C108"]);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C108".into(),
        },
    })
    .unwrap();
    assert!(game.public.players[0].c108_next_harvest_skip.armed);

    // Trigger round 4 harvest.
    game.public.round = 4;
    while game.public.revealed.len() < 4 {
        let card = game.hidden_round_deck.remove(0);
        game.public.revealed.push(card);
    }
    game.public.workers_placed = vec![2, 1];
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Player 0 skipped field harvest (grain untouched) and feeding (no begging cards),
    // and C108 is now disarmed for subsequent harvests.
    assert!(!game.public.players[0].c108_next_harvest_skip.armed);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].begging, 0);
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        }
    );
}

#[test]
fn d071_replants_last_remaining_crop_after_harvest() {
    let mut game = setup_game(&["D071"]);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].supply.vegetable = 1;
    game.public.players[0].supply.food = 4;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D071".into(),
        },
    })
    .unwrap();

    game.public.round = 4;
    while game.public.revealed.len() < 4 {
        let card = game.hidden_round_deck.remove(0);
        game.public.revealed.push(card);
    }
    game.public.workers_placed = vec![2, 1];
    game.public.active_player = 1;

    let plan = FeedingPlan {
        d071_replants: vec![(1, Crop::Vegetable)],
        ..FeedingPlan::default()
    };
    let policy = P0FeedingPolicy(plan);
    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &policy,
    )
    .unwrap();

    // Regular harvest took 1 grain (leaving 1), then D071 discarded that 1 grain
    // and sowed 1 vegetable from supply (placing 2 vegetables on field 1).
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        }
    );
}

#[test]
fn d072_harvests_extra_crops_up_to_unfenced_stables() {
    let mut game = setup_game(&["D072"]);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    game.public.players[0].farm[4].stable = true;
    game.public.players[0].farm[9].stable = true;
    game.public.players[0].supply.food = 4;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D072".into(),
        },
    })
    .unwrap();

    game.public.round = 4;
    while game.public.revealed.len() < 4 {
        let card = game.hidden_round_deck.remove(0);
        game.public.revealed.push(card);
    }
    game.public.workers_placed = vec![2, 1];
    game.public.active_player = 1;

    let plan = FeedingPlan {
        d072_extra_harvest_fields: vec![1, 2],
        ..FeedingPlan::default()
    };
    let policy = P0FeedingPolicy(plan);
    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &policy,
    )
    .unwrap();

    // Regular harvest yielded 1 grain + 1 veg; D072 harvested 1 extra from each field.
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 2);
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }
    );
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
}

#[test]
fn e017_reduces_sow_yield_by_one_and_grants_bonus_plow() {
    let mut game = setup_game(&["E017"]);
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
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.grain = 1;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    if let Some(pos) = game
        .hidden_round_deck
        .iter()
        .position(|&c| c == RoundCard::GrainUtilization)
    {
        let card = game.hidden_round_deck.remove(pos);
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
    }

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E017".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].sow_yield_delta, -1);

    // Player 1 takes DayLaborer so turn returns to player 0.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Sowing grain normally places 3; with E017 (`sow_yield_delta = -1`) it places 2.
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::SowDetailed {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            baking: vec![],
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        }
    );
}

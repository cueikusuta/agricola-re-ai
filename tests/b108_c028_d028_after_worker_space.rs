use agricola_re_ai::cards::{
    verified_b_afterworker_simple_cards, verified_band_c_cards, verified_band_d_cards,
    verified_basic_card_set, CardKind,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn setup_game(target_id: &str, extra_defs: Vec<agricola_re_ai::cards::CardDefinition>) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.extend(extra_defs);
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != target_id);
        for hand in &mut hands {
            hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
        }
    }
    if let Some(target_def) = set.definitions.iter().find(|c| c.id == target_id) {
        if target_def.kind == CardKind::Occupation {
            hands[0][0] = target_id.to_string();
        } else {
            hands[0][7] = target_id.to_string();
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn b108_grants_bake_bread_on_forest_when_player_has_oven_and_grain() {
    let b108 = verified_b_afterworker_simple_cards()
        .into_iter()
        .find(|c| c.id == "B108")
        .unwrap();
    let mut game = setup_game("B108", vec![b108]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B108".into(),
        },
    })
    .unwrap();

    // Give seat 0 a fireplace and 1 grain so Bake Bread is meaningful.
    game.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    game.public.players[0].supply.grain = 1;
    let food_before = game.public.players[0].supply.food;

    // Seat 1 takes a turn so seat 0 is active again.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(pending) = transition else {
        panic!("B108 should pause with BakeBread decision after Forest");
    };
    match &pending.kind {
        PendingKind::BakeBread {
            source_card,
            trigger_space,
        } => {
            assert_eq!(source_card, "B108");
            assert_eq!(*trigger_space, Space::Forest);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
        .unwrap();
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
}

#[test]
fn c028_plays_extra_occupation_after_major_improvement_or_declines() {
    let c028 = verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C028")
        .unwrap();
    let mut game = setup_game("C028", vec![c028]);
    let occ_for_prereq = game.cards.hands[0][0].clone();
    let extra_occ = game.cards.hands[0][1].clone();

    // Play 1 occupation to satisfy C028 prerequisite.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: occ_for_prereq,
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Give seat 0 wood to play C028, clay for Fireplace2, and food for extra occupation.
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 3;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C028".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();

    // Advance to round 2 and reveal MajorImprovement space.
    game.public.round = 2;
    if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
        game.public.revealed.push(RoundCard::MajorImprovement);
    }
    game.public.workers_placed = vec![0, 0];
    game.public.used.clear();
    game.public.active_player = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
    let Transition::Paused(pending) = transition else {
        panic!("C028 should pause with PlayOccupation decision");
    };
    match &pending.kind {
        PendingKind::PlayOccupation {
            source_card,
            available_occupations,
            food_cost,
            trigger_space,
        } => {
            assert_eq!(source_card, "C028");
            assert_eq!(*food_cost, 1);
            assert_eq!(*trigger_space, Space::MajorImprovement);
            assert!(available_occupations.contains(&extra_occ));
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let food_before = game.public.players[0].supply.food;
    game.resolve_pending_and_resume(PendingResolution::PlayOccupation {
        card_id: Some(extra_occ.clone()),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food_before - 1);
    assert!(game.public.players[0].played_cards.contains(&extra_occ));
}

#[test]
fn d028_plays_extra_occupation_after_lessons_and_supports_decline() {
    let d028 = verified_band_d_cards()
        .into_iter()
        .find(|c| c.id == "D028")
        .unwrap();
    assert_eq!(d028.cost, vec![(Good::Wood, 1)]);
    assert_eq!(d028.points, 1);

    let mut game = setup_game("D028", vec![d028]);
    let occ1 = game.cards.hands[0][0].clone();
    let occ2 = game.cards.hands[0][1].clone();
    let occ3 = game.cards.hands[0][2].clone();
    let occ4 = game.cards.hands[0][3].clone();

    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 10;

    // Play 2 occupations to satisfy D028 prerequisite.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: occ1 },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    game.public.round = 2;
    game.public.workers_placed = vec![0, 0];
    game.public.used.clear();
    game.public.active_player = 0;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: occ2 },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D028".into(),
        },
    })
    .unwrap();

    // Round 3: use Lessons to play occ3 (1 food), then D028 pauses to offer occ4 for 2 food.
    game.public.round = 3;
    game.public.workers_placed = vec![0, 0];
    game.public.used.clear();
    game.public.active_player = 0;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: occ3.clone(),
            },
        })
        .unwrap();
    let Transition::Paused(pending) = transition else {
        panic!("D028 should pause with PlayOccupation decision after Lessons");
    };
    match &pending.kind {
        PendingKind::PlayOccupation {
            source_card,
            available_occupations,
            food_cost,
            trigger_space,
        } => {
            assert_eq!(source_card, "D028");
            assert_eq!(*food_cost, 2);
            assert_eq!(*trigger_space, Space::Lessons);
            assert!(available_occupations.contains(&occ4));
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let food_before = game.public.players[0].supply.food;
    game.resolve_pending_and_resume(PendingResolution::PlayOccupation {
        card_id: Some(occ4.clone()),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food_before - 2);
    assert!(game.public.players[0].played_cards.contains(&occ3));
    assert!(game.public.players[0].played_cards.contains(&occ4));
}

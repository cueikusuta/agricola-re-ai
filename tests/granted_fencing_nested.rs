use agricola_re_ai::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, GrantedFencePlan, GrantedFencePricing};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

const MINOR: &str = "TESTFENCENESTED";

fn fixture() -> Game {
    fixture_with_portmonger(false)
}

fn fixture_with_portmonger(with_portmonger: bool) -> Game {
    let mut definitions = vec![
        verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A095")
            .unwrap(),
        CardDefinition {
            id: MINOR.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::OnPlayOptionalFence {
                    pricing: GrantedFencePricing::Normal,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        },
    ];
    let mut hands = vec![vec!["A095".to_string(), MINOR.to_string()], Vec::new()];
    if with_portmonger {
        definitions.push(
            verified_band_a_cards()
                .into_iter()
                .find(|card| card.id == "A103")
                .unwrap(),
        );
        hands[0].push("A103".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let filled = usize::from(seat == 0)
                + usize::from(seat == 0 && kind == CardKind::Occupation && with_portmonger);
            for index in 0..7 - filled {
                let id = format!("FILL_{kind:?}_{seat}_{index}");
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    cost: Vec::new(),
                    points: 0,
                    effects: Vec::new(),
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.accumulations[&Space::Fishing], 1);
    game
}

#[test]
fn angler_buys_once_and_preserves_the_nested_granted_fence_decision() {
    let mut game = fixture();
    let food = game.public.players[0].supply.food;
    let Transition::Paused(angler) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("ordinary Fishing must offer A095");
    };
    let PendingKind::MajorOrMinorImprovementAction { options, .. } = &angler.kind else {
        panic!("not a real granted improvement action");
    };
    let option = options
        .iter()
        .position(|o| {
            matches!(
                o, MajorOrMinorOption::Minor { card_id, .. } if card_id == MINOR
            )
        })
        .expect("the payable minor must be offered");
    let answer = PendingResolution::MajorOrMinorImprovementAction {
        option: Some(option),
    };
    let child = game.resolve_pending_and_resume(answer).unwrap();
    let Transition::Paused(child) = child else {
        panic!("the purchased minor's fencing grant was skipped: {child:?}");
    };
    assert_ne!(child.id, angler.id);
    assert!(
        matches!(child.kind, PendingKind::NestedGrantedFence { ref source_card, .. } if source_card == MINOR)
    );
    assert_eq!(
        game.public.players[0].supply.food, food,
        "one food from Fishing, one spent on the card"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 4,
        "the purchase's OnPlay ran once"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| *id == MINOR)
            .count()
            == 1
    );

    let saved = game.save_json().unwrap();
    for build in [false, true] {
        let mut from_save = Game::load_json(&saved).unwrap();
        let invalid = PendingResolution::GrantedFence {
            plan: Some(GrantedFencePlan {
                pastures: vec![vec![0]],
                occupancy: None,
                substitution: None,
            }),
        };
        assert!(from_save.resolve_pending_and_resume(invalid).is_err());
        assert_eq!(from_save.save_json().unwrap(), saved);
        let plan = build.then(|| GrantedFencePlan {
            pastures: vec![vec![2]],
            occupancy: None,
            substitution: None,
        });
        assert_eq!(
            from_save
                .resolve_pending_and_resume(PendingResolution::GrantedFence { plan })
                .unwrap(),
            Transition::Completed,
        );
        assert_eq!(from_save.public.workers_placed[0], 2);
        assert!(from_save.public.used.contains(&Space::Fishing));
        assert!(!from_save.public.used.contains(&Space::Fencing));
        assert_eq!(from_save.public.players[0].supply.food, food);
        assert_eq!(
            from_save.public.players[0].supply.wood,
            if build { 0 } else { 4 }
        );
        assert_eq!(
            from_save.public.players[0].fences.len(),
            if build { 4 } else { 0 }
        );
        let finished = from_save.save_json().unwrap();
        assert_eq!(
            Game::load_json(&finished).unwrap().save_json().unwrap(),
            finished
        );
    }
}

fn round_four_final_fishing() -> Game {
    let mut game = fixture();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        // R2: keep Fishing fresh and give the human sufficient food.
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        // R3: pass the start-player marker to the other seat.
        (Space::Forest, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        // R4: leave the last worker and the eligible pile to A095's owner.
        (Space::GrainSeeds, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.accumulations[&Space::Fishing], 1);
    assert!(game.will_harvest_after_work());
    game
}

#[test]
fn angler_last_worker_resolves_child_before_harvest_once() {
    let mut game = round_four_final_fishing();
    let before_stock = game.public.players[0].supply.wood;
    let Transition::Paused(angler) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("the final worker should present A095 before harvest");
    };
    let PendingKind::MajorOrMinorImprovementAction { options, .. } = &angler.kind else {
        panic!("not the outer A095 offer");
    };
    let option = options
        .iter()
        .position(|o| {
            matches!(
                o, MajorOrMinorOption::Minor { card_id, .. } if card_id == MINOR
            )
        })
        .expect("the payable minor");
    let Transition::Paused(fence) = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(option),
        })
        .unwrap()
    else {
        panic!("the purchased card should produce its own choice before harvest");
    };
    assert!(matches!(fence.kind, PendingKind::NestedGrantedFence { .. }));
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.wood, before_stock + 4);
    let paused = game.save_json().unwrap();
    for build in [false, true] {
        let mut from_save = Game::load_json(&paused).unwrap();
        let plan = build.then(|| GrantedFencePlan {
            pastures: vec![vec![1]],
            occupancy: None,
            substitution: None,
        });
        assert_eq!(
            from_save
                .resolve_pending_and_resume(PendingResolution::GrantedFence { plan })
                .unwrap(),
            Transition::Completed,
        );
        assert_eq!(from_save.public.round, 5);
        assert_eq!(
            from_save.public.players[0].supply.wood,
            before_stock + if build { 0 } else { 4 }
        );
        assert_eq!(
            from_save.public.players[0].fences.len(),
            if build { 4 } else { 0 }
        );
        assert_eq!(
            from_save.public.players[0]
                .played_cards
                .iter()
                .filter(|id| *id == MINOR)
                .count(),
            1
        );
        let finished = from_save.save_json().unwrap();
        assert_eq!(
            Game::load_json(&finished).unwrap().save_json().unwrap(),
            finished
        );
    }
}

fn both_fishing_triggers() -> Game {
    let mut game = fixture_with_portmonger(true);
    for (space, detail) in [
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A103".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.accumulations[&Space::Fishing], 1);
    game
}

#[test]
fn angler_nested_choice_does_not_skip_or_repeat_portmonger_in_either_order() {
    let mut game = both_fishing_triggers();
    let before_vegetable = game.public.players[0].supply.vegetable;
    let Transition::Paused(order) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("the real combined A095/A103 work must ask for order");
    };
    let PendingKind::ChooseTriggerOrder { triggers, .. } = &order.kind else {
        panic!("not the shared order decision");
    };
    assert_eq!(triggers.len(), 2);
    let ang = triggers.iter().position(|(id, _, _)| id == "A095").unwrap();
    let por = triggers.iter().position(|(id, _, _)| id == "A103").unwrap();
    let start = game.save_json().unwrap();
    for order in [vec![ang, por], vec![por, ang]] {
        for build in [false, true] {
            let mut game = Game::load_json(&start).unwrap();
            let angler_first = order[0] == ang;
            let Transition::Paused(angler) = game
                .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order: order.clone(),
                })
                .unwrap()
            else {
                panic!("the grant must be interactive in both orders");
            };
            let expected_in_flight = before_vegetable + u32::from(!angler_first);
            assert_eq!(game.public.players[0].supply.vegetable, expected_in_flight);
            let PendingKind::MajorOrMinorImprovementAction { options, .. } = &angler.kind else {
                panic!("the prompt must be the actual A095 action");
            };
            let candidate = options
                .iter()
                .position(|o| {
                    matches!(
                        o, MajorOrMinorOption::Minor { card_id, .. } if card_id == MINOR
                    )
                })
                .unwrap();
            let Transition::Paused(child) = game
                .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                    option: Some(candidate),
                })
                .unwrap()
            else {
                panic!("the nested fence choice must precede the remaining ordered effects");
            };
            assert!(matches!(child.kind, PendingKind::NestedGrantedFence { .. }));
            assert_eq!(game.public.players[0].supply.vegetable, expected_in_flight);
            let paused = game.save_json().unwrap();
            let mut game = Game::load_json(&paused).unwrap();
            let plan = build.then(|| GrantedFencePlan {
                pastures: vec![vec![2]],
                occupancy: None,
                substitution: None,
            });
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::GrantedFence { plan })
                    .unwrap(),
                Transition::Completed,
            );
            assert_eq!(
                game.public.players[0].supply.vegetable,
                before_vegetable + 1
            );
            assert_eq!(
                game.public.players[0].fences.len(),
                if build { 4 } else { 0 }
            );
            let done = game.save_json().unwrap();
            assert_eq!(Game::load_json(&done).unwrap().save_json().unwrap(), done);
        }
    }
}

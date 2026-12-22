use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::Config;

const ID: &str = "D099";

fn make(owner: usize, first: usize, cube: bool, drill: bool) -> Game {
    let set = card_set_for_game(2, true);
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(|card| card.kind == kind && !matches!(card.id.as_str(), ID | "C098" | "D017"))
            .map(|card| card.id.clone())
            .collect::<Vec<_>>()
    };
    let occ = ids(CardKind::Occupation);
    let minor = ids(CardKind::MinorImprovement);
    let mut hands: Vec<Vec<_>> = (0..2)
        .map(|i| {
            occ[i * 7..i * 7 + 7]
                .iter()
                .chain(&minor[i * 7..i * 7 + 7])
                .cloned()
                .collect()
        })
        .collect();
    hands[owner][0] = ID.to_owned();
    if cube {
        hands[owner][1] = "C098".to_owned();
    }
    if drill {
        hands[0][7] = "D017".to_owned();
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        first,
    )
    .unwrap()
}

fn gather(game: &Game, owner: usize, clay: bool) -> Action {
    let legal = game.available_spaces();
    let priority = if game.public.active_player == owner && clay {
        [
            Space::ClayPit,
            Space::DayLaborer,
            Space::Fishing,
            Space::GrainSeeds,
            Space::ReedBank,
        ]
    } else {
        [
            Space::DayLaborer,
            Space::Fishing,
            Space::GrainSeeds,
            Space::ReedBank,
            Space::Forest,
        ]
    };
    Action {
        space: priority
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap(),
        detail: Detail::None,
    }
}

fn ready(play_round: u8, owner: usize, first: usize, clay: bool) -> Game {
    ready_with_cube(play_round, owner, first, clay, false)
}

fn ready_with_cube(play_round: u8, owner: usize, first: usize, clay: bool, cube: bool) -> Game {
    let mut game = make(owner, first, cube, false);
    while game.public.round != 14 || !game.will_harvest_after_work() {
        let play = game.public.round == play_round
            && game.public.active_player == owner
            && game.available_spaces().contains(&Space::Lessons)
            && game.cards.hands[owner].iter().any(|s| s == ID);
        let play_cube = cube
            && game.public.round == 3
            && game.public.active_player == owner
            && game.available_spaces().contains(&Space::Lessons)
            && game.cards.hands[owner].iter().any(|s| s == "C098");
        game.apply(if play_cube {
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            }
        } else if play {
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation { card_id: ID.into() },
            }
        } else if cube
            && game.public.active_player == owner
            && game.public.players[owner].supply.food < 2
            && game.available_spaces().contains(&Space::Fishing)
        {
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            }
        } else {
            gather(&game, owner, clay)
        })
        .unwrap();
        assert!(!game.has_pending() && !game.public.finished);
    }
    assert_eq!(
        game.public.players[owner].played_card_rounds.get(ID),
        Some(&play_round)
    );
    game
}

fn roundtrip(game: &Game) -> Game {
    let json = game.save_json().unwrap();
    let loaded = Game::load_json(&json).unwrap();
    assert_eq!(loaded.save_json().unwrap(), json);
    loaded
}

#[test]
fn final_offer_round_four_and_each_legal_amount_across_seats() {
    for owner in 0..2 {
        for first in 0..2 {
            let mut game = ready(4, owner, first, true);
            let action = gather(&game, owner, true);
            let mut headless = game.clone();
            headless.apply(action.clone()).unwrap();
            assert!(headless.public.finished);
            let Transition::Paused(pending) = game.apply_with_decisions(action).unwrap() else {
                panic!("missing final harvest offer");
            };
            assert_eq!(pending.player, owner);
            assert_eq!(
                pending.kind,
                PendingKind::FinalHarvestBonus {
                    card_id: ID.into(),
                    maximum: 2
                }
            );
            assert!(!game.public.finished);
            let game = roundtrip(&game);
            let paused = game.save_json().unwrap();
            for count in 0..=3 {
                let mut branch = game.clone();
                let answer = branch
                    .resolve_pending_and_resume(PendingResolution::FinalHarvestBonus { count });
                if count == 3 {
                    assert!(answer.is_err());
                    assert_eq!(branch.save_json().unwrap(), paused);
                    continue;
                }
                assert_eq!(answer.unwrap(), Transition::Completed);
                assert!(branch.public.finished);
                assert_eq!(branch.public.players[owner].bonus_points, count as i32);
                assert_eq!(
                    branch.public.players[owner].supply.clay + count,
                    game.public.players[owner].supply.clay
                );
                assert_eq!(branch.public.players[owner].card_points, 0);
                assert_eq!(
                    branch.public.players[1 - owner],
                    game.public.players[1 - owner]
                );
                if count == 0 {
                    assert_eq!(branch.save_json().unwrap(), headless.save_json().unwrap());
                }
                roundtrip(&branch);
            }
        }
    }
}

#[test]
fn no_offer_when_played_in_round_five_or_without_clay() {
    for (round, clay) in [(5, true), (4, false)] {
        let mut game = ready(round, 0, 0, clay);
        assert!(game.public.players[0].supply.clay == 0 || round == 5);
        assert_eq!(
            game.apply_with_decisions(gather(&game, 0, clay)).unwrap(),
            Transition::Completed
        );
        assert!(game.public.finished);
        assert_eq!(game.public.players[0].bonus_points, 0);
        roundtrip(&game);
    }
}

#[test]
fn registered_in_experiment_only() {
    let expected = card_set_for_game(2, true).definition(ID).unwrap().clone();
    for n in 2..=4 {
        assert_eq!(card_set_for_game(n, true).definition(ID), Some(&expected));
        assert!(card_set_for_game(n, false).definition(ID).is_none());
    }
    assert!(verified_basic_card_set(2).unwrap().definition(ID).is_none());
}

#[test]
fn played_round_and_offer_are_verified_by_replay() {
    let mut game = ready(4, 0, 0, true);
    let original = game.save_json().unwrap();
    let mut altered: serde_json::Value = serde_json::from_str(&original).unwrap();
    altered["public"]["players"][0]["played_card_rounds"][ID] = serde_json::json!(5);
    assert!(Game::load_json(&altered.to_string()).is_err());

    assert!(matches!(
        game.apply_with_decisions(gather(&game, 0, true)).unwrap(),
        Transition::Paused(_)
    ));
    let original = game.save_json().unwrap();
    let mut altered: serde_json::Value = serde_json::from_str(&original).unwrap();
    altered["public"]["players"][0]["bonus_points"] = serde_json::json!(1);
    assert!(Game::load_json(&altered.to_string()).is_err());
}

#[test]
fn cube_cutter_feeding_and_breeding_finish_before_the_final_exchange() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};

    let mut game = ready_with_cube(4, 0, 1, true, true);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C098"));
    let Transition::Paused(first) = game.apply_with_decisions(gather(&game, 0, true)).unwrap()
    else {
        panic!("missing the C098 field-phase offer");
    };
    assert!(
        matches!(first.kind, PendingKind::HarvestDecisionWindow(payload)
        if payload.offer.card_id == "C098" && payload.offer.stage == HarvestSubStage::FieldPhaseAfterFields)
    );
    game.resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans {
        choice: HarvestDecisionChoice::Accept,
    })
    .unwrap();
    assert!(matches!(
        game.pending().unwrap().kind,
        PendingKind::HarvestFeedingPlans
    ));
    game.resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans {
        plans: vec![FeedingPlan::default(); 2],
    })
    .unwrap();
    assert!(matches!(
        game.pending().unwrap().kind,
        PendingKind::HarvestBreedingPlans
    ));
    let plans = game
        .public
        .players
        .iter()
        .map(BreedingPlan::simple)
        .collect();
    game.resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans { plans })
        .unwrap();
    assert!(matches!(
        game.pending().unwrap().kind,
        PendingKind::FinalHarvestBonus { maximum: 2, .. }
    ));
    assert_eq!(game.public.players[0].bonus_points, 1);
    roundtrip(&game);
    game.resolve_pending_and_resume(PendingResolution::FinalHarvestBonus { count: 2 })
        .unwrap();
    assert!(game.public.finished);
    assert_eq!(game.public.players[0].bonus_points, 3);
    roundtrip(&game);
}

#[test]
fn a_final_ordinary_sow_keeps_the_older_drill_decision_before_d099() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::engine::Plant;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::model::Crop;
    use agricola_re_ai::web::Session;

    let mut without_exchange = None;
    for play_round in [5, 1] {
        let mut game = make(1, 1, false, true);
        while game.public.round != 14 || !game.will_harvest_after_work() {
            let round = game.public.round;
            let player = game.public.active_player;
            let legal = game.available_spaces();
            let take = |space| Action {
                space,
                detail: Detail::None,
            };
            let action = match (round, player) {
                (r, 1) if r == play_round && legal.contains(&Space::Lessons) => Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation { card_id: ID.into() },
                },
                (1, 0) if legal.contains(&Space::Forest) => take(Space::Forest),
                (2, 0) if legal.contains(&Space::MeetingPlace) => Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "D017".into(),
                    },
                },
                (3, 1) if legal.contains(&Space::MeetingPlace) => take(Space::MeetingPlace),
                _ => {
                    let order = if player == 1 {
                        [
                            Space::ClayPit,
                            Space::ReedBank,
                            Space::Forest,
                            Space::GrainSeeds,
                        ]
                    } else if round == 1 {
                        [
                            Space::GrainSeeds,
                            Space::DayLaborer,
                            Space::Fishing,
                            Space::ReedBank,
                        ]
                    } else {
                        [
                            Space::DayLaborer,
                            Space::Fishing,
                            Space::GrainSeeds,
                            Space::Forest,
                        ]
                    };
                    take(order.into_iter().find(|s| legal.contains(s)).unwrap())
                }
            };
            game.apply(action).unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0].supply.food >= 3);
        assert!(game.public.players[1].supply.clay >= 2);
        let action = Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(2),
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
            },
        };
        let mut probe = game.clone();
        let Transition::Paused(first) = probe.apply_with_decisions(action.clone()).unwrap() else {
            panic!("the original D017 must offer its extra field first");
        };
        assert!(
            matches!(first.kind,PendingKind::PlowFields {source_card, ..} if source_card=="D017")
        );

        let mut session = Session::new(game.config.clone()).unwrap();
        let envelope = serde_json::json!({
            "format":"agricola-web-save","schema_version":1,"session":{"mcts":false,"budget":8},
            "game":serde_json::from_str::<serde_json::Value>(&game.save_json().unwrap()).unwrap()
        });
        session.import_save(&envelope).unwrap();
        session
            .play(&serde_json::to_value(action).unwrap())
            .unwrap();
        session
            .harvest(&serde_json::json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        session
            .harvest(&serde_json::json!({"breeding":BreedingPlan::simple(&game.public.players[0])}))
            .unwrap();
        let view = session.view();
        assert_eq!(view["decision"], serde_json::Value::Null);
        assert_eq!(view["public"]["finished"], true);
        if let Some(previous) = &without_exchange {
            assert_eq!(&view["public"]["players"][0], previous);
            assert_eq!(view["public"]["players"][1]["bonus_points"], 2);
        } else {
            assert!(
                view["public"]["players"][1]["bonus_points"]
                    .as_i64()
                    .unwrap_or_default()
                    == 0
            );
            without_exchange = Some(view["public"]["players"][0].clone());
        }
        let save = session.export_save().unwrap();
        session.import_save(&save).unwrap();
        assert_eq!(session.export_save().unwrap(), save);
    }
}

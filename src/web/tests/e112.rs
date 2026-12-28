use super::*;

fn e112_before_r4_web_harvest(second_occupation: Option<&str>, human_last: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard};

    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["E112".to_owned()], Vec::new()];
    if let Some(occupation) = second_occupation {
        hands[0].push(occupation.to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|d| {
            d.id != "E112" && second_occupation != Some(d.id.as_str()) && d.kind == kind
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let size = if seat == 0 && kind == CardKind::Occupation {
                if second_occupation.is_some() {
                    5
                } else {
                    6
                }
            } else {
                7
            };
            hand.extend(pool.by_ref().take(size).map(|d| d.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let early = game.public.revealed.contains(&RoundCard::GrainUtilization)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|c| *c == RoundCard::GrainUtilization);
            early.then_some(game)
        })
        .expect("a legal third-round sow space");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (first, detail) = if round == 1 {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E112".into(),
                },
            )
        } else {
            (Space::GrainSeeds, Detail::None)
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        let (second, detail) = match round {
            1 | 2 => (Space::Farmland, Detail::Plow { cell: round + 1 }),
            _ => (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: [2, 3]
                        .into_iter()
                        .map(|cell| Plant {
                            cell,
                            crop: Crop::Grain,
                            extra: false,
                        })
                        .collect(),
                    bake: 0,
                },
            ),
        };
        work(&mut game, 0, second, detail);
        let opponent_work = if round == 3 && human_last {
            Space::MeetingPlace
        } else {
            Space::Forest
        };
        work(&mut game, 1, opponent_work, Detail::None);
    }
    if human_last {
        assert!(
            second_occupation.is_none(),
            "two-card regressions use the CPU final worker"
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        assert!(game.will_harvest_after_work());
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::ReedBank,"detail":Detail::None}))
            .unwrap();
        return session;
    }
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    if let Some(occupation) = second_occupation {
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: occupation.into(),
            },
        );
    } else {
        work(&mut game, 0, Space::ReedBank, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Forest,
        detail: Detail::None
    }));
    session.bind_stage_id();
    session
}

#[test]
fn e112_normal_web_only_fires_d126_for_fields_actually_harvested_and_replays() {
    use crate::model::{Crop, Tile};
    let mut session = e112_before_r4_web_harvest(Some("D126"), false);
    let stock_before = session.game.public.players[0].supply.clone();
    // The second Lessons action costs one food. This R4 harvest must
    // feed two adults with three food plus exactly one of the two grains.
    assert_eq!(stock_before.food, 3);
    let tokens_before = crate::card_stack::get_stack(&session.game.public.card_stacks, 0, "D126")
        .expect("playing D126 installs its seven-token stack");
    assert_eq!(tokens_before.len(), 7);
    assert!(crate::card_stack::get_stack(&session.game.public.card_stacks, 1, "D126").is_none());
    assert_eq!(session.view()["harvest"]["e112_fields"], json!([2, 3]));
    assert!(session
        .harvest(&json!({"feeding": FeedingPlan {
            e112_leave_crop_fields: vec![2,2], ..FeedingPlan::default()
        }}))
        .is_err());
    assert_eq!(session.view()["harvest"]["e112_fields"], json!([2, 3]));

    for retained in [vec![], vec![2], vec![2, 3]] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({"feeding": FeedingPlan {
                e112_leave_crop_fields: retained.clone(),
                ..FeedingPlan::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding after E112");
        };
        let preview = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding": BreedingPlan::simple(&preview.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let owner = &branch.game.public.players[0];
        for cell in [2, 3] {
            let expected = if retained.contains(&cell) { 3 } else { 2 };
            assert_eq!(
                owner.farm[cell].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: expected
                }
            );
        }
        let actual_harvests = 2 - retained.len();
        let stack = crate::card_stack::get_stack(&branch.game.public.card_stacks, 0, "D126")
            .expect("the stack is not exhausted in this round");
        assert_eq!(stack.len(), 7 - actual_harvests);
        assert_eq!(owner.supply.grain, stock_before.grain + 2 - 1);
        assert_eq!(owner.supply.food, 0);
        assert_eq!(
            owner.supply.wood,
            stock_before.wood + u32::from(actual_harvests >= 1)
        );
        assert_eq!(
            owner.supply.clay,
            stock_before.clay + u32::from(actual_harvests == 2)
        );
        assert!(crate::card_stack::get_stack(&branch.game.public.card_stacks, 1, "D126").is_none());
        let result = branch.game.public.clone();
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        assert_eq!(branch.game.public, result);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, result);
    }
}

#[test]
fn e112_retention_precedes_the_real_c098_choice_and_stays_frozen() {
    use crate::model::{Crop, Tile};
    let mut session = e112_before_r4_web_harvest(Some("C098"), false);
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["type"], "cube_cutter");
    assert_eq!(c098["source_card"], "C098");
    assert_eq!(c098["e112_fields"], json!([2, 3]));
    let id = c098["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({
            "cube_cutter":true,"decision_id":id,"confirmed":true,"e112_leave_crop_fields":[2,2]
        }))
        .is_err());
    assert_eq!(session.view()["decision"], c098);
    for (confirmed, fields, remaining) in [(true, vec![2], 3), (false, vec![], 2)] {
        let mut branch = session.clone();
        branch.resolve_decision(&json!({
            "cube_cutter":true,"decision_id":id,"confirmed":confirmed,"e112_leave_crop_fields":fields
        })).unwrap();
        let feeding = branch.view()["harvest"].clone();
        assert_eq!(feeding["phase"], "feeding");
        let points = branch.game.public.players[0].bonus_points;
        branch
            .harvest(
                &json!({"cube_cutter":true,"decision_id":feeding["decision_id"],
            "feeding":FeedingPlan::default()}),
            )
            .unwrap();
        let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
            panic!("manual breeding must follow C098");
        };
        let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
        branch
            .harvest(
                &json!({"cube_cutter":true,"decision_id":branch.view()["harvest"]["decision_id"],
            "breeding": plan}),
            )
            .unwrap();
        let p = &branch.game.public.players[0];
        assert_eq!(p.bonus_points, points + if confirmed { 1 } else { 0 });
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining
            }
        );
        assert_eq!(
            p.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        let result = branch.game.public.clone();
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        assert_eq!(branch.game.public, result);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, result);
    }
}

#[test]
fn e112_human_final_worker_may_leave_grain_on_the_field() {
    use crate::model::{Crop, Tile};

    let mut session = e112_before_r4_web_harvest(None, true);
    assert_eq!(session.view()["harvest"]["e112_fields"], json!([2, 3]));
    assert_eq!(session.game.public.round, 4);
    session
        .harvest(&json!({"feeding": FeedingPlan {
            e112_leave_crop_fields: vec![3],
            ..FeedingPlan::default()
        }}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding must follow feeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding": BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    let owner = &session.game.public.players[0];
    assert_eq!(
        owner.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
    assert_eq!(
        owner.farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    let saved = session.export_save().unwrap();
    let mut loaded = session.clone();
    loaded.import_save(&saved).unwrap();
    assert_eq!(loaded.game.public, session.game.public);
}

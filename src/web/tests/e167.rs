use super::*;

fn e167_real_web_game(owner: usize, start: usize) -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};

    let actual = card_set_for_game(2, true)
        .definition("E167")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![Vec::new(); 2];
    hands[owner].push("E167".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let num = if kind == CardKind::Occupation && seat == owner {
                6
            } else {
                7
            };
            for index in 0..num {
                let id = format!("E167_WEB_{kind:?}_{seat}_{index}");
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 167,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        start,
    )
    .unwrap()
}

#[test]
fn e167_real_cpu_occupation_preserves_affected_human_choice_and_save() {
    use crate::model::Animal;
    let game = e167_real_web_game(1, 1);
    let before = game.public.players[0].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E167".into(),
        },
    }));
    session.advance_cpu().unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "e167_dairy_crier");
    assert_eq!(session.game.pending().unwrap().player, 0);
    assert_eq!(session.game.public.active_player, 1);
    assert_eq!(
        decision["options"],
        json!([{"good":"food","amount":2},{"animal":"sheep","amount":2}])
    );
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], decision);
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(restored
        .resolve_decision(&json!({"decision_id":id,"choice_index":null}))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({"decision_id":id+1,"choice_index":0}))
        .is_err());
    assert_eq!(restored.export_save().unwrap(), saved);
    restored
        .resolve_decision(&json!({"decision_id":id,"choice_index":0}))
        .unwrap();
    assert_eq!(restored.game.public.active_player, 0);
    assert_eq!(restored.game.public.players[0].supply.food, before + 2);
    assert_eq!(
        restored.game.public.players[0].animal_count(Animal::Sheep),
        0
    );
    assert_eq!(
        restored.game.public.players[1].animal_count(Animal::Sheep),
        1
    );
    let saved = restored.export_save().unwrap();
    let mut replay = Session::new(restored.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.game.public, restored.game.public);
}

#[test]
fn e167_real_final_worker_queue_resolves_before_manual_feeding_for_either_owner() {
    use crate::model::Animal;
    for owner in [0, 1] {
        let start = 1 - owner;
        let mut game = e167_real_web_game(owner, start);
        let work = |game: &mut Game, seat, space| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        };
        for _ in 1..=3 {
            work(&mut game, start, Space::Forest);
            work(&mut game, owner, Space::DayLaborer);
            work(&mut game, start, Space::ClayPit);
            work(&mut game, owner, Space::Fishing);
        }
        assert_eq!(game.public.round, 4);
        work(&mut game, start, Space::Forest);
        work(&mut game, owner, Space::DayLaborer);
        work(&mut game, start, Space::ClayPit);
        assert!(game.will_harvest_after_work());
        let before = game.public.players[0].supply.food;
        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E167".into(),
            },
        };
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        if owner == 0 {
            session
                .play(&serde_json::to_value(&action).unwrap())
                .unwrap();
        } else {
            assert!(session.try_cpu_candidate(&action));
        }
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "e167_dairy_crier");
        let id = decision["decision_id"].as_u64().unwrap();
        for index in [0, 1] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"choice_index":index}))
                .unwrap();
            assert_eq!(branch.view()["harvest"]["phase"], "feeding");
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("manual feeding after all E167 answers");
            };
            let projected = work.preview(&branch.game, None).unwrap();
            let human = &projected.players[0];
            assert_eq!(human.supply.food, before + if index == 0 { 2 } else { 0 });
            assert_eq!(human.animal_count(Animal::Sheep), u32::from(index == 1));
            if owner == 0 && index == 0 {
                assert_eq!(human.animal_count(Animal::Cattle), 1);
            }
            assert_eq!(projected.players[1].animal_count(Animal::Sheep), 1);
            branch
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("ordinary manual breeding");
            };
            let projected = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch.game.public.players[0].supply,
                projected.players[0].supply
            );
            let saved = branch.export_save().unwrap();
            let mut replay = Session::new(branch.game.config.clone()).unwrap();
            replay.import_save(&saved).unwrap();
            assert_eq!(replay.game.public, branch.game.public);
        }
    }
}

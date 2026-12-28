use super::*;

fn c138_real_web_game(start: usize) -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};

    let actual = card_set_for_game(4, true)
        .definition("C138")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![Vec::new(); 4];
    hands[0].push("C138".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..count {
                let id = format!("C138_WEB_{kind:?}_{seat}_{index}");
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
            players: 4,
            seed: 138,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        start,
    )
    .unwrap()
}

#[test]
fn c138_real_web_nonfinal_choice_and_native_pending_save() {
    let mut game = c138_real_web_game(0);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C138".into(),
        },
    })
    .unwrap();
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let before = game.public.players[0].supply.grain;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    assert!(session.pending.is_none());
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c138_day_laborer_choice");
    let saved = session.export_save().unwrap();
    let mut replay = Session::new(session.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.view()["decision"], offer);
    let id = offer["decision_id"].as_u64().unwrap();
    for invalid in [
        json!({"decision_id":id+1,"choice":"none"}),
        json!({"decision_id":id,"choice":"buy_sheep"}),
        json!({"decision_id":id}),
        json!({"decision_id":id,"c060_build":null}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.export_save().unwrap(), saved);
        assert_eq!(session.view()["decision"], offer);
    }
    let options = offer["options"].as_array().unwrap();
    assert_eq!(options.len(), 4);
    for choice in options
        .iter()
        .map(|option| option["choice"].as_str().unwrap())
        .chain(["none"])
    {
        let input = json!({"decision_id":id,"choice":choice});
        let mut branch = session.clone();
        branch.resolve_decision(&input).unwrap();
        assert_eq!(
            branch.game.public.players[0].supply.grain,
            before + u32::from(choice == "grain")
        );
        let mut restored = replay.clone();
        restored.resolve_decision(&input).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
        restored
            .import_save(&branch.export_save().unwrap())
            .unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
}

#[test]
fn c138_real_web_final_worker_all_choices_precede_manual_harvest() {
    use crate::model::Animal;

    let mut game = c138_real_web_game(1);
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [Space::Forest, Space::ClayPit, Space::ReedBank]
            .into_iter()
            .enumerate()
        {
            work(&mut game, seat + 1, space, Detail::None);
        }
        if round == 1 {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C138".into(),
                },
            );
        } else {
            work(&mut game, 0, Space::GrainSeeds, Detail::None);
        }
        for (seat, space) in [Space::Fishing, Space::Copse, Space::Grove]
            .into_iter()
            .enumerate()
        {
            work(&mut game, seat + 1, space, Detail::None);
        }
        if round < 4 {
            work(
                &mut game,
                0,
                if round == 1 {
                    Space::GrainSeeds
                } else {
                    Space::Hollow
                },
                Detail::None,
            );
        }
    }
    assert!(game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c138_day_laborer_choice");
    assert_eq!(offer["options"].as_array().unwrap().len(), 4);
    let id = offer["decision_id"].as_u64().unwrap();
    let before_answer = session.game.save_json().unwrap();
    for invalid in [
        json!({"decision_id":id+1,"choice":"none"}),
        json!({"decision_id":id,"choice":"buy_sheep"}),
        json!({"decision_id":id}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.game.save_json().unwrap(), before_answer);
        assert_eq!(session.view()["decision"], offer);
    }
    for (choice, animal, cost) in [
        ("none", None, 0),
        ("grain", None, 0),
        ("sheep", Some(Animal::Sheep), 0),
        ("buy_boar", Some(Animal::Boar), 1),
        ("buy_cattle", Some(Animal::Cattle), 2),
    ] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"choice":choice}))
            .unwrap();
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding")
        };
        let preview = work.preview(&branch.game, None).unwrap();
        let owner = &preview.players[0];
        assert_eq!(owner.supply.food, before.food + 2 - cost);
        assert_eq!(
            owner.supply.grain,
            before.grain + u32::from(choice == "grain")
        );
        for species in [Animal::Sheep, Animal::Boar, Animal::Cattle] {
            assert_eq!(
                owner.animal_count(species),
                u32::from(animal == Some(species))
            );
        }
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let preview = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&preview.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch.game.public.players[0].supply,
            preview.players[0].supply
        );
        let saved = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&saved).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}

use super::*;

fn c152_web_actual_game() -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};
    let actual = card_set_for_game(4, true)
        .definition("C152")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![Vec::new(); 4];
    hands[0].push("C152".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..count {
                let id = format!("C152_WEB_{kind:?}_{seat}_{index}");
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
            seed: 3270,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

fn c152_play_owner(game: &mut Game) {
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C152".into(),
        },
    );
    assert!(game.public.players[0].supply.food >= 1);
}

#[test]
fn c152_real_web_rival_occupation_choice_and_native_save() {
    let mut game = c152_web_actual_game();
    c152_play_owner(&mut game);
    let before = game.public.players[0].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::TravelingPlayers,
        detail: Detail::None
    }));
    session.advance_cpu().unwrap();
    assert_eq!(session.game.public.active_player, 1);
    assert_eq!(session.game.pending().unwrap().player, 0);
    let actor_food = session.game.public.players[1].supply.food;
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "c152_puppeteer_interrupt");
    assert_eq!(view["actor"], 1);
    let options = view["options"].as_array().unwrap();
    assert_eq!(options.len(), 6);
    let card = options[0]["card_id"].as_str().unwrap().to_owned();
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], view);
    let id = view["decision_id"].as_u64().unwrap();
    for invalid in [
        json!({"decision_id":id+1,"choice_index":0}),
        json!({"decision_id":id,"choice_index":6}),
        json!({"decision_id":id,"choice_index":0,"card_id":"C152"}),
        json!({"decision_id":id,"cancel":true}),
    ] {
        assert!(restored.resolve_decision(&invalid).is_err());
        assert_eq!(restored.export_save().unwrap(), saved);
    }
    for accept in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"choice_index":accept.then_some(0)}))
            .unwrap();
        assert_eq!(
            branch.game.public.players[0].supply.food,
            before - u32::from(accept)
        );
        assert_eq!(
            branch.game.public.players[1].supply.food,
            actor_food + u32::from(accept)
        );
        assert_eq!(
            branch.game.public.players[0].played_cards.contains(&card),
            accept
        );
        let saved = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&saved).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}

#[test]
fn c152_real_web_last_rival_occupation_before_manual_harvest() {
    let mut game = c152_web_actual_game();
    c152_play_owner(&mut game);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 3, Space::Hollow, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 2, Space::Forest, Detail::None);
    a129_use_space(&mut game, 3, Space::TravelingPlayers, Detail::None);
    for round in 2..=4 {
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
        a129_use_space(&mut game, 3, Space::Hollow, Detail::None);
        a129_use_space(&mut game, 0, Space::Forest, Detail::None);
        a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
        a129_use_space(&mut game, 2, Space::Farmland, Detail::Plow { cell: round });
        if round != 4 {
            a129_use_space(&mut game, 3, Space::TravelingPlayers, Detail::None);
        }
    }
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.active_player, 3);
    let before = game.public.players[0].supply.food;
    let actor_before = game.public.players[3].supply.food;
    let reward = game.public.accumulations[&Space::TravelingPlayers];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::TravelingPlayers,
        detail: Detail::None
    }));
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "c152_puppeteer_interrupt");
    let card = view["options"][0]["card_id"].as_str().unwrap().to_owned();
    let id = view["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .is_err());
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"choice_index":accept.then_some(0)}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding expected");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(projected.players[0].supply.food, before - u32::from(accept));
        assert_eq!(
            projected.players[3].supply.food,
            actor_before + reward + u32::from(accept)
        );
        assert_eq!(projected.players[0].played_cards.contains(&card), accept);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding expected");
        };
        let projected = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let saved = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&saved).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}

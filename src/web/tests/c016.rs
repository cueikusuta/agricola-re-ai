use super::*;

fn c016_web_game(final_worker: bool) -> Session {
    c016_web_setup(final_worker, false)
}

fn c016_web_setup(final_worker: bool, toolbox: bool) -> Session {
    use crate::cards::{verified_basic_card_set, CardKind};
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions
        .push(crate::cards::per_card_generated::c016::card_definition());
    let mut hands = vec![vec!["C016".to_owned()], Vec::new()];
    if toolbox {
        if !set.definitions.iter().any(|card| card.id == "B027") {
            set.definitions
                .push(crate::cards::per_card_generated::b027::card_definition());
        }
        hands[0].push("B027".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.id != "C016" && (!toolbox || card.id != "B027") && card.kind == kind
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6 - usize::from(toolbox)
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    let work = |game: &mut Game, seat: usize, space: Space, detail: Detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
    work(&mut game, 1, Space::DayLaborer, Detail::None);
    if final_worker {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        if toolbox {
            let detail = Detail::PlayMinor {
                card_id: "B027".into(),
            };
            work(&mut game, 0, Space::MeetingPlace, detail);
        } else {
            work(&mut game, 0, Space::DayLaborer, Detail::None);
        }
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::MeetingPlace, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 4);
        if toolbox {
            // Reach a harvest with stone through logged actions only.
            work(&mut game, 0, Space::Forest, Detail::None);
            for _ in 5..=8 {
                work(&mut game, 1, Space::Fishing, Detail::None);
                work(&mut game, 0, Space::Forest, Detail::None);
                work(&mut game, 1, Space::ClayPit, Detail::None);
                work(&mut game, 0, Space::DayLaborer, Detail::None);
            }
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::WesternQuarry, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
        }
    } else {
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.will_harvest_after_work(), final_worker);
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
}

#[test]
fn c016_web_live_offer_can_decline_or_build_and_replay() {
    // The browser test requests these ordinary saves from `cargo test c016`;
    // without that opt-in the same test still verifies the Web engine paths.
    if let Some(dir) = std::env::var_os("AGRICOLA_C016_FIXTURE_DIR") {
        let dir = std::path::PathBuf::from(dir);
        for (name, final_worker) in [("normal", false), ("final", true)] {
            std::fs::write(
                dir.join(format!("{name}.json")),
                serde_json::to_vec(&c016_web_game(final_worker).export_save().unwrap()).unwrap(),
            )
            .unwrap();
        }
    }
    for accepted in [false, true] {
        let mut session = c016_web_game(false);
        session.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor { card_id:"C016".into() }})).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "c016_fences");
        assert_eq!(offer["cancellable"], false);
        assert!(offer["hints"]["proposals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|proposal| {
                proposal["pastures"] == json!([[3]]) && proposal["cost_wood"] == 3
            }));
        let id = offer["decision_id"].as_u64().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"detail":null}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"detail":Detail::None}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        assert_eq!(session.view()["decision"], offer);
        let detail = if accepted {
            json!(Detail::Fence {
                pastures: vec![vec![3]]
            })
        } else {
            Value::Null
        };
        session
            .resolve_decision(&json!({"decision_id":id,"detail":detail}))
            .unwrap();
        let player = &session.game.public.players[0];
        assert_eq!(player.fences.len(), if accepted { 4 } else { 0 });
        assert_eq!(player.supply.wood, if accepted { 0 } else { 3 });
        assert!(!player.free_field_fences_once);
        let replay = Game::replay_with_setup_and_start_player(
            session.game.config.clone(),
            session.game.card_set.as_ref().clone(),
            session.game.log.initial_hands.clone(),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
    }
}

#[test]
fn c016_web_final_worker_stages_fencing_before_manual_harvest() {
    let session = c016_web_game(true);
    let before = session.game.public.clone();
    let mut cancelled = session.clone();
    cancelled.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor { card_id:"C016".into() }})).unwrap();
    let offer = cancelled.view()["decision"].clone();
    assert_eq!(offer["type"], "c016_fences");
    assert_eq!(offer["cancellable"], true);
    assert!(cancelled.view()["harvest"].is_null());
    assert!(cancelled.export_save().is_err());
    let id = offer["decision_id"].as_u64().unwrap();
    cancelled
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .unwrap();
    assert_eq!(cancelled.game.public, before);
    assert!(cancelled.view()["decision"].is_null());
    check_c016_harvest(session, false);
}

#[test]
fn c016_web_toolbox_purchase_or_decline_before_harvest() {
    check_c016_harvest(c016_web_setup(true, true), true);
}

fn check_c016_harvest(session: Session, toolbox: bool) {
    let before = session.game.public.clone();
    for (accepted, buy) in [(false, false), (true, false), (true, true)] {
        if buy && !toolbox {
            continue;
        }
        let mut branch = session.clone();
        branch.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor { card_id:"C016".into() }})).unwrap();
        let id = branch.view()["decision"]["decision_id"].as_u64().unwrap();
        let detail = if accepted {
            json!(Detail::Fence {
                pastures: vec![vec![3]]
            })
        } else {
            Value::Null
        };
        branch
            .resolve_decision(&json!({"decision_id":id,"detail":detail}))
            .unwrap();
        if toolbox && accepted {
            let offer = branch.view()["decision"].clone();
            assert_eq!(offer["type"], "b027_workshop");
            assert_eq!(offer["options"][0], "joinery");
            let option = buy.then_some(0);
            branch
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"option":option}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow C016");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            preview.players[0].fences.len(),
            if accepted { 4 } else { 0 }
        );
        assert_eq!(branch.game.public, before);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding follows feeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, before.round + 1);
        let player = &branch.game.public.players[0];
        let joinery = crate::model::Improvement::Joinery;
        assert_eq!(player.improvements.contains(&joinery), buy);
        let save = branch.export_save().unwrap();
        let mut restored = session.clone();
        restored.import_save(&save).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
        assert_eq!(
            branch.game.public.players[0].fences.len(),
            if accepted { 4 } else { 0 }
        );
        assert!(!branch.game.public.players[0].free_field_fences_once);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            branch.game.card_set.as_ref().clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

#[test]
fn c016_live_nonfinal_toolbox_owner_choice_is_not_unsupported() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(4, true);
    let featured = ["C016", "B027"];
    let mut hands = vec![
        featured.map(str::to_owned).to_vec(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 3709,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::DayLaborer, Detail::None),
        (Space::Hollow, Detail::None),
        (Space::Grove, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B027".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Hollow, Detail::None),
        (Space::Grove, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Hollow, Detail::None),
        (Space::Grove, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(!game.will_harvest_after_work());
    assert!(game.public.players[0].supply.wood >= 5 && game.public.players[0].supply.stone >= 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor {card_id:"C016".into()}})).unwrap();
    let fence = session.view()["decision"].clone();
    assert_eq!(fence["type"], "c016_fences");
    session.resolve_decision(&json!({"decision_id":fence["decision_id"],"detail":Detail::Fence {pastures:vec![vec![3]]}})).unwrap();
    assert!(session.pending.is_none());
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b027_workshop");
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| *option == json!(Improvement::Joinery))
        .unwrap();
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"option":index}))
        .is_err());
    assert_eq!(session.game.public, before);
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"option":accept.then_some(index)}))
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        assert_eq!(
            branch.game.public.players[0]
                .improvements
                .contains(&Improvement::Joinery),
            accept
        );
        assert_eq!(branch.game.public.players[0].fences.len(), 4);
        assert_eq!(branch.game.public.workers_placed[0], 1);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

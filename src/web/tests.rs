use super::*;
use crate::evaluation::EvaluationPolicy;

#[test]
fn e152_web_accepts_only_the_current_owners_offer() {
    let game = crate::cards::per_card_generated::e152::tests::opening(0, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let offer = &session.view()["decision"];
    assert_eq!(offer["type"], "e152_minor");
    assert_eq!(offer["options"], json!(["D067", "A014"]));
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id + 1, "e152_minor":1}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id":id, "e152_minor":1}))
        .unwrap();
    assert_eq!(session.game.cards.hands[0], ["D067"]);
    assert_eq!(session.game.public.players[0].supply.food, 0);
}

#[test]
fn e152_web_c016_quotes_the_owner_even_when_another_player_starts() {
    let mut game = crate::cards::per_card_generated::e152::tests::setup(0, 3);
    game.public.start_player = 1;
    game.cards.undealt.retain(|id| id != "C016");
    game.cards.hands[0].push("C016".into());
    game.public.players[0].supply.wood = 3;
    game.public.players[0].farm[12].tile = crate::model::Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.start_round().unwrap();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let offer = &session.view()["decision"];
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|card| card == "C016")
        .unwrap();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"], "e152_minor":index}))
        .unwrap();
    let fences = &session.view()["decision"];
    assert_eq!(fences["type"], "c016_fences");
    assert_eq!(fences["hints"]["available_wood"], 3);
    assert_eq!(session.game.public.active_player, 1);
}

#[test]
fn e144_web_retains_human_choice_after_cpu_e122_with_and_without_harvest() {
    use crate::cards::{card_set_for_game, CardKind};

    for harvesting in [false, true] {
        let set = card_set_for_game(3, true);
        let mut occupations = set.definitions.iter().filter(|card| {
            card.kind == CardKind::Occupation && !matches!(card.id.as_str(), "E122" | "E144")
        });
        let mut minors = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B053");
        let mut hands = vec![vec!["E144".to_owned()], vec!["E122".to_owned()], Vec::new()];
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                occupations
                    .by_ref()
                    .take(7 - hand.len())
                    .map(|card| card.id.clone()),
            );
            if seat == 1 {
                hand.push("B053".to_owned());
            }
            hand.extend(
                minors
                    .by_ref()
                    .take(14 - hand.len())
                    .map(|card| card.id.clone()),
            );
        }
        let config = Config {
            seed: 2465,
            players: 3,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
        let none = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let use_space = |space| Action {
            space,
            ..none.clone()
        };
        let occupation = |space, card_id: &str| Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        };
        for action in [
            occupation(Space::Lessons, "E144"),
            occupation(Space::ExtraLessons, "E122"),
            use_space(Space::ClayPit),
            use_space(Space::DayLaborer),
            use_space(Space::GrainSeeds),
            use_space(Space::Forest),
            use_space(Space::ReedBank),
        ] {
            game.apply(action).unwrap();
        }
        if harvesting {
            for space in [
                Space::GrainSeeds,
                Space::MeetingPlace, // Seat 2 becomes start player; seat 1 goes last.
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
            ] {
                game.apply(use_space(space)).unwrap();
            }
            for round in 3..=4 {
                assert_eq!(game.public.round, round);
                let actions = [
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::GrainSeeds,
                    Space::Fishing,
                    Space::Forest,
                    Space::DayLaborer,
                ];
                for space in actions.into_iter().take(if round == 4 { 5 } else { 6 }) {
                    game.apply(use_space(space)).unwrap();
                }
            }
        }
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.will_harvest_after_work(), harvesting);
        // CPU selectability and replay are separate: feed this legal
        // candidate through the exact route used by the ordinary Web CPU.
        let mut session = Session::new(config).unwrap();
        session.game = game;
        let initial_stone = session.game.public.players[0].supply.stone;
        let before_reed = session.game.public.players[0].supply.reed;
        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B053".to_owned(),
            },
        };
        assert!(
            session.try_cpu_candidate(&action),
            "ordinary CPU path: harvesting={harvesting}, queue result={:?}",
            session.clone().queue_or_apply(action),
        );
        let offered = session.view();
        assert_eq!(offered["decision"]["type"], "wares_salesman");
        assert!(offered["harvest"].is_null());
        let id = offered["decision"]["decision_id"].as_u64().unwrap();
        if !harvesting {
            let saved = session.export_save().unwrap();
            let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
            assert!(
                loaded.pending().is_some_and(
                    |offer| offer.player == 0 && offer.wares_salesman_options().is_some()
                )
            );
        }
        session
            .resolve_decision(&json!({ "decision_id": id, "wares_salesman_option": 1 }))
            .unwrap();
        if harvesting {
            assert_eq!(session.view()["harvest"]["phase"], "feeding");
            session
                .harvest(&json!({ "feeding": FeedingPlan::default() }))
                .unwrap();
            assert_eq!(session.view()["harvest"]["phase"], "breeding");
            let breeding = BreedingPlan::simple(&session.game.public.players[0]);
            session.harvest(&json!({ "breeding": breeding })).unwrap();
            assert_eq!(session.game.public.round, 5);
        }
        let saved = session.export_save().unwrap();
        let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(loaded.public.players[0].supply.stone, initial_stone + 1);
        assert_eq!(loaded.public.players[0].supply.reed, before_reed + 1);
    }
}

#[test]
fn d018_web_offers_farmland_before_the_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["D018".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D018")
            .map(|card| card.id.clone());
        let reserved = usize::from(kind == CardKind::MinorImprovement);
        hands[0].extend(pool.by_ref().take(7 - reserved));
        hands[1].extend(pool.take(7));
    }
    let cfg = Config {
        players: 2,
        seed: 1,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(cfg, set, hands, 0).unwrap();
    let last = Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    };
    for round in 1..=4 {
        let second = if round == 1 {
            let card_id = "D018".to_owned();
            (Space::MeetingPlace, Detail::PlayMinor { card_id })
        } else {
            (Space::ReedBank, Detail::None)
        };
        for (space, detail) in [
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            second,
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        if round < 4 {
            game.apply(last.clone()).unwrap();
        }
    }
    let mut session = Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        clock: crate::game_clock::GameClock::from_preset(
            2,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
    };
    session.queue_or_apply(last).unwrap();
    session.advance_cpu().unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "steam_plow");
    let id = offer["decision_id"].as_u64().unwrap();
    let wood = session.game.public.players[0].supply.wood;
    let saved = session.export_save().unwrap();
    for cells in [Value::Null, json!([4])] {
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        for stale in [
            json!({"decision_id": id + 1, "steam_plow": cells}),
            json!({"decision_id": id, "steam_plow": [0]}),
            json!({"decision_id": id}),
        ] {
            assert!(restored.resolve_decision(&stale).is_err());
        }
        assert_eq!(restored.export_save().unwrap(), saved);
        restored
            .resolve_decision(&json!({"decision_id": id, "steam_plow": cells}))
            .unwrap();
        let paid = !cells.is_null();
        let owner = &restored.game.public.players[0];
        assert_eq!(owner.supply.wood, wood - 2 * u32::from(paid));
        assert_eq!(owner.farm_fields(), usize::from(paid));
        assert_eq!(restored.view()["harvest"]["phase"], "feeding");
        restored
            .harvest(&json!({ "feeding": FeedingPlan::default() }))
            .unwrap();
        let breeding = BreedingPlan::simple(&restored.game.public.players[0]);
        restored.harvest(&json!({ "breeding": breeding })).unwrap();
        assert_eq!(restored.game.public.round, 5);
    }
}

#[test]
fn a029_web_owner_choice_survives_round_end_and_save() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    let named = ["A029", "A101", "A104"];
    let mut hands = vec![named.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        let reserved = if kind == CardKind::Occupation { 2 } else { 1 };
        hands[0].extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        hands[1].extend(pool.take(7).map(|card| card.id.clone()));
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, space, detail| {
        game.apply(Action { space, detail }).unwrap();
    };
    for id in ["A101", "A104"] {
        work(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation { card_id: id.into() },
        );
        work(&mut game, Space::ClayPit, Detail::None);
        if id == "A101" {
            work(&mut game, Space::Forest, Detail::None);
        } else {
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A029".into(),
                },
            );
        }
        work(&mut game, Space::ReedBank, Detail::None);
    }
    work(&mut game, Space::GrainSeeds, Detail::None);
    work(&mut game, Space::ClayPit, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    let mut session = Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        clock: crate::game_clock::GameClock::from_preset(
            2,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
    };
    session.advance_cpu().unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "ale_benches");
    let id = offer["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let grain = session.game.public.players[0].supply.grain;
    let points = session.game.public.players[0].bonus_points;
    let food = session.game.public.players[1].supply.food;
    for accept in [false, true] {
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        assert!(restored
            .resolve_decision(&json!({"decision_id": id+1, "ale_benches": accept}))
            .is_err());
        assert_eq!(restored.export_save().unwrap(), saved);
        restored
            .resolve_decision(&json!({"decision_id": id, "ale_benches": accept}))
            .unwrap();
        assert!(restored.game.pending().is_none());
        assert_eq!(restored.game.public.round, 4);
        assert_eq!(
            restored.game.public.players[0].supply.grain,
            grain - u32::from(accept)
        );
        assert_eq!(
            restored.game.public.players[0].bonus_points,
            points + i32::from(accept)
        );
        assert_eq!(
            restored.game.public.players[1].supply.food,
            food + u32::from(accept)
        );
        let updated_save = restored.export_save().unwrap();
        let mut again = restored.clone();
        again.import_save(&updated_save).unwrap();
        assert_eq!(again.game.public, restored.game.public);
    }
}

#[test]
fn e102_web_accepts_goods_or_decline_and_rejects_stale_answers() {
    let mut session = Session {
        game: Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            crate::cards::card_set_for_game(2, true),
        )
        .unwrap(),
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        clock: crate::game_clock::GameClock::from_preset(
            2,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
    };
    session.game.public.start_player = 0;
    let owner = &mut session.game.public.players[0];
    owner.played_cards.push("E102".into());
    owner.supply.food = 2;
    session.game.start_round().unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "acquirer_purchase");
    let id = decision["decision_id"].as_u64().unwrap();
    assert_eq!(decision["cost"], 2);
    assert!(decision["options"]
        .as_array()
        .unwrap()
        .contains(&json!("cattle")));
    let original = session.game.state_hash();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"purchase":"reed"}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"purchase":"food"}))
        .is_err());
    assert_eq!(session.game.state_hash(), original);
    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id":id,"purchase":null}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.food, 2);
    assert!(!decline.game.has_pending());
    session
        .resolve_decision(&json!({"decision_id":id,"purchase":"reed"}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.food, 0);
    assert_eq!(session.game.public.players[0].supply.reed, 1);
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"purchase":"reed"}))
        .is_err());
}

fn ready_cpu_session(players: usize, mcts: bool) -> Session {
    let mut session = Session::new(Config {
        players,
        seed: 42,
        ..Config::default()
    })
    .unwrap();
    let available = session.game.available_spaces();
    let space = [
        Space::DayLaborer,
        Space::Forest,
        Space::GrainSeeds,
        Space::ReedBank,
    ]
    .into_iter()
    .find(|space| available.contains(space))
    .expect("an opening work space is available");
    session
        .stage_human_work(&json!({"space": space, "detail": Detail::None}))
        .unwrap();
    assert_ne!(session.game.public.active_player, 0);
    session.mcts = mcts;
    session
}

struct ClockProbe {
    search: std::cell::Cell<Option<std::time::Instant>>,
    details: std::cell::Cell<Option<std::time::Instant>>,
    bad_detail: bool,
}

impl SpacePolicy for ClockProbe {
    fn select(&self, _: &Observation, _: &[Space], _: &mut ChaCha8Rng) -> Option<Space> {
        panic!("Web CPU must use the timed selection entry point");
    }

    fn select_with_deadline(
        &self,
        _: &Observation,
        legal: &[Space],
        _: &mut ChaCha8Rng,
        deadline: Option<std::time::Instant>,
    ) -> Option<Space> {
        assert!(self.search.replace(deadline).is_none());
        legal.first().copied()
    }
}

impl DetailPolicy for ClockProbe {
    fn produce(&self, _: &Observation, _: Space) -> Option<Action> {
        panic!("Web CPU must use the timed details entry point");
    }

    fn produce_with_deadline(
        &self,
        obs: &Observation,
        space: Space,
        deadline: Option<std::time::Instant>,
    ) -> Option<Action> {
        assert!(self.details.replace(deadline).is_none());
        if self.bad_detail {
            // Cell 0 is the initial house, never a valid plow target.
            return Some(Action {
                space,
                detail: Detail::Plow { cell: 0 },
            });
        }
        SimpleDetails.produce(obs, space)
    }
}

#[test]
fn cpu_passes_one_absolute_clock_to_search_and_details() {
    let mut session = ready_cpu_session(2, false);
    let probe = ClockProbe {
        search: Default::default(),
        details: Default::default(),
        bad_detail: false,
    };
    let clock = DecisionBudgetSpec::with_reserve(
        std::time::Duration::from_secs(2),
        std::time::Duration::from_millis(87),
    )
    .resolve();
    let before = session.game.log.events.len();
    assert!(!session.take_cpu_turn(&probe, &probe, clock).unwrap());
    assert_eq!(probe.search.get(), Some(clock.search_deadline()));
    assert_eq!(probe.details.get(), Some(clock.deadline()));
    assert_eq!(session.game.log.events.len(), before + 1);
    assert_eq!(session.game.public.active_player, 0);
}

#[test]
fn cpu_expiry_or_rejected_detail_does_not_run_a_second_detailed_search() {
    for (limit, bad_detail) in [
        (std::time::Duration::ZERO, false),
        (std::time::Duration::from_secs(2), true),
    ] {
        let mut session = ready_cpu_session(2, false);
        let probe = ClockProbe {
            search: Default::default(),
            details: Default::default(),
            bad_detail,
        };
        let before = session.game.log.events.len();
        assert!(session
            .take_cpu_turn(&probe, &probe, DecisionBudgetSpec::new(limit).resolve())
            .unwrap());
        assert_eq!(probe.search.get().is_some(), bad_detail);
        assert_eq!(probe.details.get().is_some(), bad_detail);
        assert_eq!(session.game.log.events.len(), before + 1);
        assert_eq!(session.game.public.active_player, 0);
        session.game.validate().unwrap();
        let restored = Game::load_json(&session.game.save_json().unwrap()).unwrap();
        assert_eq!(restored.log.events, session.game.log.events);
        assert_eq!(restored.state_hash(), session.game.state_hash());
    }
}

#[test]
fn expired_web_cpu_turns_still_complete_for_both_builtin_policies() {
    for players in [2, 4] {
        for mcts in [false, true] {
            let mut session = ready_cpu_session(players, mcts);
            let before = session.game.log.events.len();
            session.budget = 100_000;
            session
                .advance_cpu_with_budget(DecisionBudgetSpec::new(std::time::Duration::ZERO))
                .unwrap();
            assert!(session.game.log.events.len() > before);
            assert_eq!(session.game.public.active_player, 0);
            session.game.validate().unwrap();
            let restored = Game::load_json(&session.game.save_json().unwrap()).unwrap();
            assert_eq!(restored.state_hash(), session.game.state_hash());
        }
    }
}

#[test]
fn action_preview_matches_the_existing_web_actions_without_changing_the_save() {
    let session = Session::new(Config::default()).unwrap();
    let before = session.export_save().unwrap();
    for (kind, payload, legal) in [
        (
            "work",
            json!({"space": "farmland", "detail": {"Plow": {"cell": 2}}}),
            true,
        ),
        (
            "work",
            json!({"space": "farmland", "detail": {"Plow": {"cell": 0}}}),
            false,
        ),
        (
            "free",
            json!({"action": {"DiscardGood": {"good": "food", "quantity": 1}}}),
            true,
        ),
        (
            "free",
            json!({"action": {"DiscardGood": {"good": "food", "quantity": 999}}}),
            false,
        ),
    ] {
        let mut preview = payload.clone();
        preview["kind"] = json!(kind);
        assert_eq!(
            session.preview_action(&preview).unwrap(),
            json!({"legal": legal})
        );
        let mut committing = session.clone();
        let result = if kind == "work" {
            committing.play(&payload)
        } else {
            committing.free(&payload)
        };
        assert_eq!(result.is_ok(), legal, "{payload}");
        assert_eq!(session.export_save().unwrap(), before);
        assert_eq!(committing.export_save().unwrap() != before, legal);
    }
}

#[test]
fn timed_action_preview_uses_current_revision_and_timeout_policy() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

    let mut session = seeded_session(44);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 1_000,
            increment_ms: 0,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(1).unwrap();
    let action = json!({
        "kind": "work",
        "space": Space::Farmland,
        "detail": Detail::Plow { cell: 2 },
        "work_revision": session.timed_work_revision().unwrap(),
    });
    let mut stale = action.clone();
    stale["work_revision"] = json!("old");
    assert_eq!(
        session.preview_action_at(&action, 501).unwrap(),
        json!({"legal": true})
    );
    assert_eq!(
        session.preview_action_at(&stale, 501).unwrap(),
        json!({"legal": false})
    );
    assert_eq!(
        session.preview_action_at(&action, 1_002).unwrap(),
        json!({"legal": false})
    );
    let before = session.game.save_json().unwrap();
    session.clock.timeout_policy = TimeoutPolicy::RecordOnly;
    let clock = session.clock.clone();
    assert_eq!(
        session.preview_action_at(&action, 1_002).unwrap(),
        json!({"legal": true})
    );
    assert_eq!(session.game.save_json().unwrap(), before);
    assert_eq!(session.clock, clock);
}

#[test]
fn expired_http_action_preview_keeps_clock_and_game_unchanged() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

    let mut session = seeded_session(44);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 1_000,
            increment_ms: 0,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(1).unwrap();
    assert!(session.expired_work_charge_at(now_millis()).is_some());
    let before_game = session.game.save_json().unwrap();
    let before_clock = serde_json::to_value(&session.clock).unwrap();
    let body = json!({
        "kind": "work",
        "space": Space::Farmland,
        "detail": Detail::Plow { cell: 2 },
        "work_revision": session.timed_work_revision().unwrap(),
    })
    .to_string();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        handle(stream, &mut session, port, None).unwrap();
        session
    });
    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    write!(
        client,
        "POST /api/preview HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    let (_, body) = response.split_once("\r\n\r\n").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(body).unwrap(),
        json!({"legal": false})
    );
    let session = server.join().unwrap();
    assert_eq!(session.game.save_json().unwrap(), before_game);
    assert_eq!(serde_json::to_value(&session.clock).unwrap(), before_clock);
}

#[test]
fn action_preview_shares_turn_and_pending_rules_and_cannot_authorize_later_play() {
    let mut session = Session::new(Config::default()).unwrap();
    let payload = json!({"kind": "work", "space": "farmland", "detail": {"Plow": {"cell": 2}}});
    assert_eq!(
        session.preview_action(&payload).unwrap(),
        json!({"legal": true})
    );

    let mut cpu_turn = session.clone();
    cpu_turn.game.public.active_player = 1;
    assert_eq!(
        cpu_turn.preview_action(&payload).unwrap(),
        json!({"legal": false})
    );
    assert!(cpu_turn.play(&payload).is_err());

    let mut resolving = session.clone();
    resolving.pending = Some(PendingHarvest::Feeding(HarvestWork::Ordinary(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })));
    let free = json!({"kind": "free", "action": {"DiscardGood": {"good": "food", "quantity": 1}}});
    let unresolved_save = resolving.game.save_json().unwrap();
    assert_eq!(
        resolving.preview_action(&payload).unwrap(),
        json!({"legal": false})
    );
    assert_eq!(
        resolving.preview_action(&free).unwrap(),
        json!({"legal": false})
    );
    assert!(resolving.free(&free).is_err());
    assert_eq!(resolving.game.save_json().unwrap(), unresolved_save);

    session.play(&payload).unwrap();
    let after = session.export_save().unwrap();
    assert_eq!(
        session.preview_action(&payload).unwrap(),
        json!({"legal": false})
    );
    assert!(
        session.play(&payload).is_err(),
        "a preview never grants permission"
    );
    assert_eq!(session.export_save().unwrap(), after);
    Game::load_json(&session.game.save_json().unwrap()).unwrap();
}

#[test]
fn action_details_describe_preview_commit_share_the_web_engine_path() {
    let mut session = Session::new(Config::default()).unwrap();
    let describe = session
        .describe_action_details(&json!({"space": "farmland"}))
        .unwrap();
    assert_eq!(describe["space"], json!("farmland"));
    assert_eq!(describe["category"], json!("fields"));
    assert_eq!(describe["allow_non_simple_details"], json!(true));
    assert_eq!(describe["structurally_available"], json!(true));
    assert!(describe["hints"]["plow_cells"]
        .as_array()
        .is_some_and(|cells| cells.contains(&json!(2))));

    let before = session.export_save().unwrap();
    let payload = json!({"kind": "work", "space": "farmland", "detail": {"Plow": {"cell": 2}}});
    assert_eq!(
        session.preview_action(&payload).unwrap(),
        json!({"legal": true})
    );
    assert_eq!(session.export_save().unwrap(), before);

    session
        .commit_action_details(&payload, now_millis())
        .unwrap();
    let after = session.export_save().unwrap();
    assert_ne!(after, before);
    assert!(session
        .commit_action_details(&payload, now_millis())
        .is_err());
    assert_eq!(session.export_save().unwrap(), after);
}

#[test]
fn local_api_rejects_cross_site_and_simple_form_posts() {
    assert!(local_request_allowed(Some("127.0.0.1:8787"), None, 8787));
    assert!(local_request_allowed(
        Some("localhost:8787"),
        Some("http://localhost:8787"),
        8787
    ));
    assert!(!local_request_allowed(
        Some("evil.example:8787"),
        Some("http://evil.example:8787"),
        8787
    ));
    assert!(!local_request_allowed(
        Some("127.0.0.1:8787"),
        Some("https://evil.example"),
        8787
    ));
    assert!(!local_request_allowed(None, None, 8787));
    assert!(!local_request_allowed(Some("127.0.0.1:9999"), None, 8787));
    assert!(json_content_type(Some("application/json; charset=utf-8")));
    assert!(!json_content_type(Some("text/plain")));
    assert!(!json_content_type(None));
}

#[test]
fn rejects_invalid_configuration_and_move() {
    let mut session = Session::new(Config::default()).unwrap();
    assert!(session.reset(&json!({"players":5})).is_err());
    assert!(session.play(&json!({"space":"not_a_space"})).is_err());
    session
        .reset(&json!({"players":4,"seed":100,"extra":true}))
        .unwrap();
    assert_eq!(session.game.public.players.len(), 4);
    session.game.validate().unwrap();
}

#[test]
fn web_verified_preset_is_not_the_experimental_implemented_pool() {
    let mut session = Session::new(Config::default()).unwrap();
    let verified = crate::cards::verified_basic_card_set(2).unwrap();
    session
        .reset(&json!({"players":2,"seed":22,"preset":"verified"}))
        .unwrap();
    assert_eq!(
        session.game.card_set.content_hash(),
        verified.content_hash()
    );
    assert!(session.game.card_set.definition("E124").is_none());

    session
        .reset(&json!({"players":2,"seed":22,"preset":"implemented"}))
        .unwrap();
    assert!(session.game.card_set.definition("E124").is_some());
    assert!(session
        .reset(&json!({"players":3,"preset":"verified"}))
        .is_err());
}

#[test]
fn a089_web_lessons_and_round_start_stable_keep_choices_on_save_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    // A089 joined the default pool via per_card/a089.rs (Issue #3374);
    // cluster_two_cards() now re-exports that same single definition.
    assert!(set.definition("A089").is_some());
    let mut hands = vec![vec!["A089".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A089");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut session = Session::new(config.clone()).unwrap();
    session.game =
        Game::with_cards_and_hands_with_start_player(config, set.clone(), hands.clone(), 1)
            .unwrap();
    session
        .game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(session.game.public.active_player, 0);
    assert_eq!(session.view()["a089_free_stables"], 4);
    let opening = session.export_save().unwrap();
    let lesson = |rounds| {
        json!({"space":Space::Lessons,"detail":
        Detail::PlayOccupationWithRoundSpaces {card_id:"A089".into(),rounds}})
    };
    for illegal in [vec![4, 4], vec![4, 6], vec![4, 15]] {
        assert!(session.play(&lesson(illegal)).is_err());
        assert_eq!(session.export_save().unwrap(), opening);
    }
    let mut skip = session.clone();
    skip.play(&lesson(vec![])).unwrap();
    assert!(skip.game.public.players[0]
        .round_space_deliveries
        .is_empty());
    session.play(&lesson(vec![4, 10])).unwrap();
    assert_eq!(session.game.public.players[0].stables_committed(), 2);
    assert_eq!(session.view()["a089_free_stables"], 2);

    // Start player is seat 1; complete real ordinary rounds, then use
    // Session for the placement that must preserve R4's human offer.
    let legal_work = |game: &Game| {
        [
            Space::ReedBank,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::DayLaborer,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| game.legal_spaces().contains(space))
        .unwrap()
    };
    while session.game.public.round < 3 {
        let space = legal_work(&session.game);
        session
            .game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    assert_eq!(session.game.public.active_player, 1);
    for _ in 0..3 {
        let space = legal_work(&session.game);
        session
            .game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    assert_eq!(session.game.public.active_player, 0);
    let space = legal_work(&session.game);
    session
        .play(&json!({"space":space,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(session.game.public.round, 4);
    assert_eq!(offer["type"], "d091_stable");
    assert_eq!(offer["stables"][0]["card_id"], "A089");
    let id = offer["decision_id"].as_u64().unwrap();
    let entry = offer["stables"][0]["entry"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let cell = offer["stables"][0]["cells"][0].as_u64().unwrap() as usize;
    let answer = |id, cell: Option<usize>| {
        json!({
            "decision_id":id,"d091_stable_entry":entry,"d091_stable_cell":cell
        })
    };
    for invalid in [answer(id + 1, Some(cell)), answer(id, Some(99))] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.export_save().unwrap(), saved);
    }
    for accept in [false, true] {
        let mut branch = session.clone();
        branch.import_save(&saved).unwrap();
        assert_eq!(branch.view()["decision"], offer);
        let wood = branch.game.public.players[0].supply.wood;
        branch
            .resolve_decision(&answer(id, accept.then_some(cell)))
            .unwrap();
        let player = &branch.game.public.players[0];
        assert_eq!(player.farm[cell].stable, accept);
        assert_eq!(player.supply.wood, wood);
        assert!(!player.round_space_deliveries.contains_key(&4));
        assert_eq!(player.round_space_deliveries[&10][0].card_id, "A089");
        assert_eq!(player.stables_committed(), 1 + usize::from(accept));
        assert!(branch
            .game
            .public
            .used_by_player
            .first()
            .is_none_or(|spaces| spaces.is_empty()));
        let state = branch.game.public.clone();
        let result = branch.export_save().unwrap();
        branch.import_save(&result).unwrap();
        assert_eq!(branch.game.public, state);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(1),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, state);
    }
}

#[test]
fn b026_web_replaces_one_grain_action_and_replays_the_same_worker() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::BakeAllocation;
    use crate::model::{Crop, Improvement, RoundCard, Tile};

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B026".to_owned(), "D088".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| !["B026", "D088"].contains(&card.id.as_str()) && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = usize::from(seat == 0);
            hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
        }
    }
    let setup = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let mut early = game.public.revealed.clone();
            early.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            early.contains(&RoundCard::MajorImprovement).then_some(game)
        })
        .expect("legal deal with major improvement by R3");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };

    for mode in 0..5 {
        let mut game = setup.clone();
        for round in 1..=3 {
            let (first, first_detail, second) = match (round, mode) {
                (1, _) => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B026".into(),
                    },
                    Space::ClayPit,
                ),
                (2, 3 | 4) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D088".into(),
                    },
                    Space::Forest,
                ),
                (3, 3 | 4) => (Space::Farmland, Detail::Plow { cell: 2 }, Space::ReedBank),
                (2, _) => (Space::ClayPit, Detail::None, Space::Forest),
                (3, 0) => (Space::Forest, Detail::None, Space::ReedBank),
                (3, 1) => (Space::Farmland, Detail::Plow { cell: 2 }, Space::GrainSeeds),
                (3, _) => (
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                    Space::GrainSeeds,
                ),
                _ => unreachable!(),
            };
            work(&mut game, 0, first, first_detail);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, second, Detail::None);
            let other_last = if round == 1 && mode == 4 {
                Space::Forest
            } else {
                Space::DayLaborer
            };
            work(&mut game, 1, other_last, Detail::None);
        }
        assert_eq!(game.public.round, 4);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert_eq!(session.view()["b026_fence_only"], true);
        let before = session.game.public.players[0].clone();
        if mode >= 3 {
            use crate::model::{CostSubstitutionEntry, CostSubstitutionPlan, Good};
            let detail = Detail::AgrarianFences {
                pastures: vec![vec![6]],
                occupancy: None,
                plantings: vec![],
                baking: vec![],
                fence_first: true,
            };
            assert_eq!(before.supply.grain, 1);
            assert_eq!(before.supply.wood, if mode == 4 { 3 } else { 6 });
            let exact = |amount| Detail::WithCostSubstitution {
                detail: Box::new(detail.clone()),
                plan: CostSubstitutionPlan::new(if amount == 0 {
                    vec![]
                } else {
                    vec![CostSubstitutionEntry {
                        material_from: Good::Wood,
                        material_to: Good::Grain,
                        amount,
                    }]
                }),
            };
            let saved = session.export_save().unwrap();
            for (selection, payable, grain) in [
                (detail.clone(), true, u32::from(mode == 4)),
                (exact(0), mode == 3, 0),
                (exact(1), true, 1),
                (exact(2), false, 0),
            ] {
                let mut branch = session.clone();
                let response = branch.play(&json!({
                    "space": Space::GrainUtilization,
                    "detail": selection,
                }));
                assert_eq!(response.is_ok(), payable, "{response:?}");
                if !payable {
                    assert_eq!(branch.export_save().unwrap(), saved);
                    continue;
                }
                let player = &branch.game.public.players[0];
                assert_eq!(player.supply.grain, before.supply.grain - grain);
                assert_eq!(player.supply.wood, before.supply.wood - (4 - grain));
                assert_eq!(player.pastures.len(), 1);
                assert_eq!(branch.game.public.used_by_player[0].len(), 1);
                assert!(branch.game.public.used_by_player[0].contains(&Space::GrainUtilization));
                let replay = Game::replay_with_setup_and_start_player(
                    branch.game.config.clone(),
                    set.clone(),
                    Some(hands.clone()),
                    Some(0),
                    &branch.game.log.events,
                )
                .unwrap();
                let state = branch.game.public.clone();
                assert_eq!(replay.public, state);
                let save = branch.export_save().unwrap();
                branch.import_save(&save).unwrap();
                assert_eq!(branch.game.public, state);
            }
            continue;
        }
        assert!(before.supply.wood >= 4);
        assert_eq!(before.supply.grain, u32::from(mode != 0));
        let saved = session.export_save().unwrap();
        let plantings = if mode == 1 {
            vec![crate::engine::Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }]
        } else {
            vec![]
        };
        let baking = if mode == 2 {
            vec![BakeAllocation {
                improvement: Improvement::Fireplace2,
                grain: 1,
            }]
        } else {
            vec![]
        };
        let action = |cell, fence_first| Detail::AgrarianFences {
            pastures: vec![vec![cell]],
            occupancy: None,
            plantings: plantings.clone(),
            baking: baking.clone(),
            fence_first,
        };
        for fence_first in [false, true] {
            let mut branch = session.clone();
            assert!(branch
                .play(&json!({"space":Space::GrainUtilization,"detail":action(0,fence_first)}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), saved);
            branch
                .play(&json!({"space":Space::GrainUtilization,"detail":action(6,fence_first)}))
                .unwrap();
            let p = &branch.game.public.players[0];
            assert_eq!(p.supply.wood, before.supply.wood - 4);
            assert_eq!(p.supply.grain, 0);
            assert_eq!(
                p.supply.food,
                before.supply.food + if mode == 2 { 2 } else { 0 }
            );
            assert_eq!(p.pastures.len(), 1);
            assert_eq!(branch.game.public.used_by_player[0].len(), 1);
            assert!(branch.game.public.used_by_player[0].contains(&Space::GrainUtilization));
            assert!(!branch.game.public.used_by_player[0].contains(&Space::Fencing));
            assert_eq!(
                matches!(
                    p.farm[2].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        ..
                    }
                ),
                mode == 1
            );
            let result = branch.game.public.clone();
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(branch.game.public, result);
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, result);
        }
        if mode != 0 {
            session
                .play(&json!({"space":Space::GrainUtilization,"detail":
                Detail::SowDetailed { plantings, baking }}))
                .unwrap();
            assert_eq!(
                session.game.public.players[0].supply.wood,
                before.supply.wood
            );
            assert!(session.game.public.players[0].pastures.is_empty());
        }
    }
}

#[test]
fn b026_final_worker_fences_then_a073_sows_before_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard, Tile};

    let cards = card_set_for_game(2, true);
    let featured = ["B026", "A073"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 && kind == CardKind::MinorImprovement {
                2
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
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
            .expect("ordinary deal");
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && opening.contains(&RoundCard::MajorImprovement))
            .then_some(game)
        })
        .expect("Fencing by round two and Major Improvement by round three");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(
            game.legal_spaces().contains(&space),
            "unavailable {space:?}"
        );
        game.apply(Action { space, detail }).unwrap();
    };
    let minor = |card_id: &str| Detail::PlayMinor {
        card_id: card_id.into(),
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::MeetingPlace,
                minor("B026"),
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Forest,
                Detail::None,
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![6]],
                },
            ),
            _ => (
                Space::MajorImprovement,
                minor("A073"),
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        let last = if round == 3 {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        };
        work(&mut game, 1, last, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    let pastures = vec![vec![6], vec![7, 8]];
    let detail = Detail::AgrarianFences {
        pastures,
        occupancy: None,
        plantings: vec![],
        baking: vec![],
        fence_first: true,
    };
    session
        .play(&json!({"space":Space::GrainUtilization,"detail":detail}))
        .unwrap();
    let view = session.view();
    assert_eq!(
        view["decision"]["type"], "a073_sow",
        "actual fence result must trigger A073 once"
    );
    assert!(view["harvest"].is_null());
    let id = view["decision"]["decision_id"].as_u64().unwrap();
    for accepted in [false, true] {
        let mut branch = session.clone();
        let plantings = if accepted {
            json!([{"cell":2,"crop":"grain"}])
        } else {
            Value::Null
        };
        branch
            .resolve_decision(&json!({"decision_id":id,"plantings":plantings}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("A073 should continue to ordinary manual feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            branch.game.public, before,
            "quote must not pay or place a worker"
        );
        let owner = &projected.players[0];
        let placements = &projected.used_by_player[0];
        assert_eq!(placements.len(), 2);
        assert!(placements.contains(&Space::Forest));
        assert!(placements.contains(&Space::GrainUtilization));
        assert!(!placements.contains(&Space::Fencing));
        assert_eq!(owner.pastures.len(), 2);
        let new_fences = owner.fences.len() - before.players[0].fences.len();
        assert!(new_fences > 0);
        assert_eq!(
            owner.supply.wood,
            before.players[0].supply.wood - new_fences as u32
        );
        assert_eq!(
            owner.farm[2].tile,
            if accepted {
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 2,
                }
            } else {
                Tile::Field {
                    crop: None,
                    remaining: 0,
                }
            },
        );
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
        assert_eq!(branch.game.public.round, 5);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

#[test]
fn a003_web_owner_chooses_three_and_reloads_the_fixed_draw_before_play_or_decline() {
    use crate::cards::{card_set_for_game, CardEffect, CardKind};

    let cards = card_set_for_game(2, true);
    let trio: Vec<_> = cards
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::Occupation
                && card.cost.is_empty()
                && card.effects.iter().all(|effect| {
                    matches!(
                        effect,
                        CardEffect::OnPlayGain {
                            good: Good::Grain | Good::Clay | Good::Reed | Good::Stone,
                            ..
                        } | CardEffect::EndGameBonus { .. }
                    )
                })
        })
        .take(3)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(
        trio.len(),
        3,
        "three simple real occupations in the standard pool"
    );
    let mut hands = vec![trio.clone(), vec![]];
    hands[0].push("A003".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A003" && !trio.contains(&card.id));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::Occupation) => 4,
                (0, CardKind::MinorImprovement) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3,
            additional_action_space_enabled: false,
        },
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    for space in [Space::Forest, Space::ClayPit] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session
        .play(&json!({"space":Space::MeetingPlace,
        "detail":Detail::PlayMinor{card_id:"A003".into()}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a003_select");
    assert_eq!(offer["count"], 3);
    assert_eq!(offer["eligible"].as_array().unwrap().len(), 7);
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.view()["decision"], offer);
    assert!(session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],
        "paper_knife":{"answer":"select","cards":[trio[0],trio[0],trio[2]]}}))
        .is_err());
    assert_eq!(session.export_save().unwrap(), save);
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],
        "paper_knife":{"answer":"select","cards":trio}}))
        .unwrap();
    let draw = session.view()["decision"].clone();
    assert_eq!(draw["type"], "a003_drawn");
    assert_eq!(draw["may_play"], true);
    let chosen = draw["card"].as_str().unwrap();
    assert!(trio.iter().any(|id| id == chosen));
    let drawn_save = session.export_save().unwrap();
    for play in [false, true] {
        let mut branch = session.clone();
        branch.import_save(&drawn_save).unwrap();
        assert_eq!(branch.view()["decision"], draw);
        assert!(branch
            .resolve_decision(&json!({"decision_id":offer["decision_id"],
            "paper_knife":{"answer":"play","play":play}}))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), drawn_save);
        branch
            .resolve_decision(&json!({"decision_id":draw["decision_id"],
            "paper_knife":{"answer":"play","play":play}}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.wood, before.players[0].supply.wood - 1);
        assert_eq!(owner.supply.food, before.players[0].supply.food);
        assert_eq!(owner.played_cards.iter().any(|id| id == chosen), play);
        assert_eq!(
            branch.game.cards.hands[0].iter().any(|id| id == chosen),
            !play
        );
        assert!(branch.game.cards.hands[1].iter().any(|id| id == "A003"));
        assert!(!branch.game.cards.hands[1].iter().any(|id| id == chosen));
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
        assert_eq!(replay.cards.hands, branch.game.cards.hands);
    }
}

#[test]
fn a003_final_worker_draw_restores_real_special_occupations_and_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};

    let cards = card_set_for_game(2, true);
    let named = ["A111", "E145", "E139", "C120", "E157", "A117", "E104"];
    let mut hands = vec![named.map(str::to_owned).to_vec(), vec![]];
    hands[0].push("A003".into());
    hands[1].push("A121".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "A003"
                && card.id != "A121"
                && !named.contains(&card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::Occupation) => 7 - named.len(),
                (1, CardKind::Occupation) => 6,
                (0, CardKind::MinorImprovement) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let work = |game: &mut Game, seat, space| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    let mut staged_by_seed: std::collections::HashMap<u64, Session> = Default::default();
    for desired in named {
        let trio: Vec<_> = std::iter::once(desired)
            .chain(named.into_iter().filter(|id| *id != desired))
            .take(3)
            .map(str::to_owned)
            .collect();
        let matching_seed = (1..=64)
            .find(|&seed| {
                let base = staged_by_seed.entry(seed).or_insert_with(|| {
                    let mut game = Game::with_cards_and_hands_with_start_player(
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
                    for round in 1..=3 {
                        assert_eq!(game.public.round, round);
                        work(&mut game, 0, Space::Forest);
                        if round == 1 {
                            assert_eq!(game.public.active_player, 1);
                            game.apply(Action {
                                space: Space::Lessons,
                                detail: Detail::PlayOccupation {
                                    card_id: "A121".into(),
                                },
                            })
                            .unwrap();
                        } else {
                            work(&mut game, 1, Space::ClayPit);
                        }
                        work(
                            &mut game,
                            0,
                            if round == 2 {
                                Space::ReedBank
                            } else {
                                Space::DayLaborer
                            },
                        );
                        work(
                            &mut game,
                            1,
                            if round == 3 {
                                Space::MeetingPlace
                            } else {
                                Space::Fishing
                            },
                        );
                    }
                    assert_eq!(game.public.round, 4);
                    work(&mut game, 1, Space::ClayPit);
                    work(&mut game, 0, Space::Forest);
                    work(&mut game, 1, Space::Fishing);
                    assert!(game.will_harvest_after_work());
                    let mut session = Session::new(game.config.clone()).unwrap();
                    session.game = game;
                    session
                        .play(&json!({"space":Space::MeetingPlace,
                    "detail":Detail::PlayMinor{card_id:"A003".into()}}))
                        .unwrap();
                    session
                });
                let mut probe = base.clone();
                let first = probe.view()["decision"].clone();
                assert_eq!(first["type"], "a003_select");
                probe
                    .resolve_decision(&json!({"decision_id":first["decision_id"],
                "paper_knife":{"answer":"select","cards":trio}}))
                    .unwrap();
                probe.view()["decision"]["card"] == desired
            })
            .expect("a seed whose genuine draw picks the requested card");
        let mut session = staged_by_seed[&matching_seed].clone();
        let first = session.view()["decision"].clone();
        assert_eq!(first["type"], "a003_select");
        let saved_select = session.export_save().unwrap();
        session.import_save(&saved_select).unwrap();
        let current = session.view()["decision"].clone();
        assert_eq!(current["eligible"], first["eligible"]);
        session
            .resolve_decision(&json!({"decision_id":current["decision_id"],
        "paper_knife":{"answer":"select","cards":trio}}))
            .unwrap();
        let drawn = session.view()["decision"].clone();
        assert_eq!(drawn["card"], desired);
        let saved = session.export_save().unwrap();
        assert_eq!(drawn["may_play"], true);
        let mut corrupt = saved.clone();
        corrupt["paper_knife"]["decision"]["id"] = json!(0);
        assert!(session.import_save(&corrupt).is_err());
        session.import_save(&saved).unwrap();
        let resumed = session.view()["decision"].clone();
        assert_eq!(resumed["card"], desired);
        assert_eq!(resumed["options"], drawn["options"]);
        let pick = |option: &Value| match desired {
            "E145" => option["good"] == "reed",
            "E139" => option["round"] == 9,
            _ => option["kind"] == "plain",
        };
        let index = resumed["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(pick)
            .unwrap();
        let before = session.game.public.players[0].clone();
        let Some(PendingHarvest::PostWorkSequence { game: paid, .. }) = &session.pending else {
            panic!("the suspended Paper Knife purchase must remain staged");
        };
        let wood_after_paying_for_knife = paid.public.players[0].supply.wood;
        assert_eq!(wood_after_paying_for_knife + 1, before.supply.wood);
        session.resolve_decision(&json!({
            "decision_id":resumed["decision_id"],"paper_knife":{"answer":"play","play":true,"option":index},
        })).unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("Paper Knife must lead to the usual manual feeding");
        };
        let preview = work.preview(&session.game, None).unwrap();
        let owner = &preview.players[0];
        assert!(owner.played_cards.iter().any(|id| id == desired));
        match desired {
            "E145" => assert_eq!(owner.supply.reed, before.supply.reed * 2),
            "E139" => assert!(owner.round_space_deliveries[&9].iter().any(|delivery| {
                delivery.card_id == "E139"
                    && delivery.payload
                        == (crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 5,
                        })
            })),
            "E157" => assert_eq!(owner.supply.food, before.supply.food + 1),
            "A117" => {
                assert_eq!(owner.supply.wood, wood_after_paying_for_knife + 1);
                assert!(!owner.played_cards.iter().any(|id| id == "A003"));
            }
            "E104" => {
                let deliveries = &owner.round_space_deliveries[&11];
                assert_eq!(deliveries.len(), 1);
                assert_eq!(deliveries[0].card_id, "E104");
                assert_eq!(
                    deliveries[0].payload,
                    crate::model::RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 3,
                    }
                );
            }
            "C120" => {
                assert_eq!(owner.supply.food, before.supply.food - 1);
                assert_eq!(preview.card_accumulations[&0]["C120"][&Good::Clay], 8);
            }
            _ => {}
        }
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding must follow feeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        assert!(session.game.cards.hands[1].iter().any(|id| id == "A003"));
        assert!(!session.game.cards.hands[1].iter().any(|id| id == desired));
        if desired == "A111" {
            assert_eq!(session.game.public.active_player, 0);
            session
                .play(&json!({"space":Space::FarmExpansion,
                "detail":Detail::Build{rooms:vec![1],stables:vec![]}}))
                .unwrap();
            for round in 6..=9 {
                assert!(
                    session.game.public.players[0].round_space_deliveries[&round]
                        .iter()
                        .any(|delivery| delivery.card_id == "A111")
                );
            }
        }
        let text = session.export_save().unwrap();
        session.import_save(&text).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            session.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
        assert_eq!(replay.cards.hands, session.game.cards.hands);
    }
}

fn a095_r4_fishing_fixture(owner: usize) -> (Game, crate::cards::CardSet, Vec<Vec<String>>) {
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};

    let mut definitions: Vec<_> = crate::cards::verified_band_a_cards()
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A003" | "A095"))
        .collect();
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[owner] = vec!["A095".into(), "A003".into()];
    if owner != 0 {
        definitions.push(
            crate::cards::verified_band_e_cards()
                .into_iter()
                .find(|card| card.id == "E122")
                .unwrap(),
        );
        hands[owner].push("E122".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == owner)
                + usize::from(seat == owner && owner != 0 && kind == CardKind::Occupation);
            for index in 0..7 - reserved {
                let id = format!("A095_WEB_{}_{seat}_{index}", kind as u8);
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    use_limit: None,
                    points: 0,
                    cost: Vec::new(),
                    effects: Vec::new(),
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
    }
    let cards = CardSet { definitions };
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        owner,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".into(),
        },
    })
    .unwrap();
    for space in [
        Space::GrainSeeds,
        Space::Forest,
        Space::ClayPit, // R1
        Space::DayLaborer,
        Space::Fishing,
        Space::ReedBank,
        Space::ClayPit, // R2
        Space::Forest,
        Space::Fishing,
        Space::ClayPit,
        Space::MeetingPlace, // R3
        Space::Forest,
        Space::ReedBank,
        Space::ClayPit, // R4, seat 0 still has the last worker
    ] {
        let e122 = owner != 0
            && game.public.round == 3
            && game.public.active_player == owner
            && space == Space::Forest;
        game.apply(Action {
            space: if e122 { Space::Lessons } else { space },
            detail: if e122 {
                Detail::PlayOccupation {
                    card_id: "E122".into(),
                }
            } else {
                Detail::None
            },
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, owner);
    assert!(game.will_harvest_after_work());
    (game, cards, hands)
}

#[test]
fn a095_final_fishing_offers_paper_knife_before_ordinary_feeding_and_reloads() {
    let (game, cards, hands) = a095_r4_fishing_fixture(0);
    let config = game.config.clone();
    let stock = game.public.players[0].supply.clone();
    let fishing = game.public.accumulations[&Space::Fishing];
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Fishing, "detail": Detail::None}))
        .unwrap();
    let first = session.view()["decision"].clone();
    assert_eq!(first["type"], "a003_granted_purchase");
    assert_eq!(first["declinable"], false);
    let index = first["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["card_id"] == "A003")
        .unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":first["decision_id"],"option":null}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id":first["decision_id"],"option":index}))
        .unwrap();
    let select = session.view()["decision"].clone();
    assert_eq!(select["type"], "a003_select");
    assert_ne!(select["decision_id"], first["decision_id"]);
    let selected: Vec<_> = select["eligible"]
        .as_array()
        .unwrap()
        .iter()
        .take(3)
        .cloned()
        .collect();
    session
        .resolve_decision(&json!({"decision_id":select["decision_id"],
        "paper_knife":{"answer":"select","cards": selected}}))
        .unwrap();
    let drawn = session.view()["decision"].clone();
    assert_eq!(drawn["type"], "a003_drawn");
    assert!(selected.contains(&drawn["card"]));
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    let restored = session.view()["decision"].clone();
    assert_eq!(restored["card"], drawn["card"]);
    session
        .resolve_decision(&json!({"decision_id":restored["decision_id"],
        "paper_knife":{"answer":"play","play":false}}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("granted Paper Knife must lead to manual feeding");
    };
    let preview = work.preview(&session.game, None).unwrap();
    assert_eq!(preview.players[0].supply.wood, stock.wood - 1);
    assert_eq!(preview.players[0].supply.food, stock.food + fishing);
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual feeding must lead to ordinary breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    let replay = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(0),
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, session.game.public);
    assert_eq!(replay.cards.hands, session.game.cards.hands);
    assert!(session.game.cards.hands[1].iter().any(|id| id == "A003"));
}

#[test]
fn cpu_final_fishing_completes_paper_knife_and_cottar_without_stranding_harvest() {
    let (game, cards, hands) = a095_r4_fishing_fixture(1);
    let config = game.config.clone();
    let wood_before = game.public.players[1].supply.wood;
    let action = Action {
        space: Space::Fishing,
        detail: Detail::None,
    };
    let mut probe = game.clone();
    let Transition::Paused(pending) = probe.apply_with_decisions(action.clone()).unwrap() else {
        panic!("CPU must reach a real Angler offer");
    };
    assert!(probe.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == "E122"));
    assert!(
        matches!(&pending.kind, PendingKind::MajorOrMinorImprovementAction { options, .. }
        if matches!(options.first(), Some(crate::pending::MajorOrMinorOption::Minor {card_id, ..}) if card_id == "A003"))
    );
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    session.queue_or_apply(action).unwrap();
    assert!(matches!(
        session.pending,
        Some(PendingHarvest::Feeding(
            HarvestWork::PostWorkSequence { .. }
        ))
    ));
    assert!(session.export_save().is_err());
    assert!(session.game.pending().is_none());
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("CPU Paper Knife must finish the feeding projection");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_ne!(session.game.public.round, 4);
    assert!(session.game.pending().is_none());
    assert!(session.game.cards.hands[0]
        .iter()
        .any(|card| card == "A003"));
    assert_eq!(session.game.public.players[1].supply.wood, wood_before);
    assert!(session.game.log.events.iter().any(|event| {
        let answer = &event.payload["PendingResolution"]["resolution"];
        event.kind == "pending_resolution"
            && event.player == Some(1)
            && answer["kind"] == "choose_gain"
            && answer["chosen"]["good"] == "wood"
    }));
    let replay = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(1),
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, session.game.public);
    assert_eq!(replay.cards.hands, session.game.cards.hands);
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(replay.public, session.game.public);
}

#[test]
fn a095_paper_knife_and_harpooner_complete_in_both_fishing_trigger_orders() {
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};

    let mut definitions: Vec<_> = crate::cards::verified_band_a_cards()
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A003" | "A095" | "A138"))
        .collect();
    let mut hands = vec![
        vec!["A095".into(), "A138".into(), "A003".into()],
        Vec::new(),
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                1 + usize::from(kind == CardKind::Occupation)
            } else {
                0
            };
            for index in 0..7 - reserved {
                let id = format!("A095_ORDER_{}_{seat}_{index}", kind as u8);
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    use_limit: None,
                    points: 0,
                    cost: Vec::new(),
                    effects: Vec::new(),
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
    }
    let cards = CardSet { definitions };
    let config = Config {
        players: 3,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
    for (space, detail) in [
        (Space::Lessons, occupation("A095")),
        (Space::MeetingPlace, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None), // R1; seat 1 starts next
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Lessons, occupation("A138")),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None), // R2
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None), // R3
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None), // R4; owner is last
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let wood_before = game.public.players[0].supply.wood;
    let mut before = Session::new(config.clone()).unwrap();
    before.game = game;
    before
        .play(&json!({"space":Space::Fishing,"detail":Detail::None}))
        .unwrap();
    let order = before.view()["decision"].clone();
    assert_eq!(order["type"], "a003_grant_order");
    let triggers = order["cards"].as_array().unwrap();
    let a095 = triggers.iter().position(|id| id == "A095").unwrap();
    let a138 = triggers.iter().position(|id| id == "A138").unwrap();
    for proposed in [[a095, a138], [a138, a095]] {
        let mut session = before.clone();
        session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"order":proposed}))
            .unwrap();
        let choose = session.view()["decision"].clone();
        assert_eq!(choose["type"], "a003_granted_purchase");
        let index = choose["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| option["card_id"] == "A003")
            .unwrap();
        session
            .resolve_decision(&json!({"decision_id":choose["decision_id"],"option":index}))
            .unwrap();
        let select = session.view()["decision"].clone();
        assert_eq!(select["type"], "a003_select");
        let selected: Vec<_> = select["eligible"]
            .as_array()
            .unwrap()
            .iter()
            .take(3)
            .cloned()
            .collect();
        session
            .resolve_decision(&json!({"decision_id":select["decision_id"],
            "paper_knife":{"answer":"select","cards":selected}}))
            .unwrap();
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        let draw = session.view()["decision"].clone();
        assert_eq!(draw["type"], "a003_drawn");
        session
            .resolve_decision(&json!({"decision_id":draw["decision_id"],
            "paper_knife":{"answer":"play","play":false}}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("both trigger orders must reach manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(projected.players[0].supply.wood, wood_before - 1);
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("the accepted feeding must lead to ordinary breeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        assert!(session.game.pending().is_none());
        assert!(session.game.cards.hands[1]
            .iter()
            .any(|card| card == "A003"));
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
    }
}

fn e013_web_ordinary_renovation_fixture(extra_minor: &str) -> (Game, FreeAction) {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{House, RoundCard};

    let cards = card_set_for_game(4, true);

    let ids = ["D081", "B016", "E013", "D111", extra_minor];
    let mut hands = vec![
        ids.map(str::to_owned).to_vec(),
        vec!["D163".to_owned()],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind && !ids.contains(&card.id.as_str()) && card.id != "D163"
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => 3,
                (0 | 1, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment))
                .then_some(game)
        })
        .unwrap();
    let other_spaces = [
        Space::ClayPit,
        Space::Fishing,
        Space::ReedBank,
        Space::Copse,
        Space::Grove,
        Space::DayLaborer,
    ];
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        let (first, detail) = match round {
            1 => (Space::Forest, Detail::None),
            2 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D111".into(),
                },
            ),
            _ => (Space::ResourceMarket, Detail::None),
        };
        work(&mut game, 0, first, detail);
        for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
            if round == 1 && seat == 0 {
                work(
                    &mut game,
                    1,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D163".into(),
                    },
                );
            } else {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        if round == 4 {
            work(&mut game, 0, Space::Hollow, Detail::None);
        } else {
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: ids[usize::from(round) - 1].into(),
                },
            );
        }
        for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].supply.clay, 8);
    assert_eq!(game.public.players[0].supply.stone, 1);
    let free = FreeAction::CardAnytime {
        card_id: "E013".into(),
        effect_index: 0,
        payload: crate::engine::AnytimePayload::Simple,
    };
    assert!(!game.legal_anytime_actions(0).contains(&free));
    assert!(game.validate_free(0, &free).is_err());
    work(&mut game, 0, Space::ResourceMarket, Detail::None);
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(
        &mut game,
        0,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 6);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.stone, 3,
        "D081 rewarded the ordinary first renovation"
    );
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: extra_minor.into(),
        },
    );
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(&mut game, 0, Space::Forest, Detail::None);
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    (game, free)
}
#[test]
fn a037_web_e013_granted_renovation_preserves_pending_save_and_worker() {
    let (game, free) = e013_web_ordinary_renovation_fixture("A037");
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session.free(&json!({"action":free})).unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e013_trigger_order");
    let mut indices = (0..order["cards"].as_array().unwrap().len()).collect::<Vec<_>>();
    let first = indices
        .iter()
        .position(|&i| order["cards"][i] == "A037")
        .unwrap();
    indices.swap(0, first);
    session
        .resolve_decision(&json!({
            "decision_id":order["decision_id"], "order":indices,
        }))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "a037_renovation_exchange");
    let paused = session.export_save().unwrap();
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], exchange);
        branch
            .resolve_decision(&json!({
                "decision_id":exchange["decision_id"], "confirmed":confirmed,
            }))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"], "stable_cell":null,
            }))
            .unwrap();
        let after = &branch.game.public;
        assert_eq!(after.workers_placed, before.workers_placed);
        assert_eq!(after.used, before.used);
        assert_eq!(after.players[0].house, crate::model::House::Stone);
        assert_eq!(
            after.players[0].supply.wood,
            before.players[0].supply.wood - u32::from(confirmed)
        );
        assert_eq!(
            after.players[0].supply.grain,
            before.players[0].supply.grain + u32::from(confirmed)
        );
        assert_eq!(
            after.players[0].bonus_points,
            before.players[0].bonus_points + i32::from(confirmed)
        );
        assert_a037_session_replay(&mut branch);
    }
}

fn assert_a037_session_replay(session: &mut Session) {
    let before = session.game.public.clone();
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.game.public, before);
    let replay = Game::replay_with_setup_and_start_player(
        session.game.config.clone(),
        (*session.game.card_set).clone(),
        session.game.log.initial_hands.clone(),
        session.game.log.initial_start_player_override,
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(session.game.public, replay.public);
}

#[test]
fn a037_web_terminal_non_harvest_renovation_preserves_ale_benches() {
    let mut game = crate::engine::renovation_followup_tests::a037_before_normal_renovation(true);
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for round in [5, 6, 7] {
        assert_eq!(game.public.round, round);
        let (first, detail) = if round == 6 {
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A029".into(),
                },
            )
        } else {
            (Space::DayLaborer, Detail::None)
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        let (second, detail) = if round == 5 {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A104".into(),
                },
            )
        } else {
            (Space::ReedBank, Detail::None)
        };
        work(&mut game, 0, second, detail);
        work(
            &mut game,
            1,
            if round == 7 {
                Space::MeetingPlace
            } else {
                Space::Forest
            },
            Detail::None,
        );
    }
    assert_eq!(game.public.round, 8);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::GrainSeeds, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    assert!(!game.will_harvest_after_work());
    let before = game.public.players[0].clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space":Space::HouseRedevelopment,
            "detail":Detail::Renovate {bonus_improvement:None,instant_bake:0,pastures:vec![]},
        }))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e013_trigger_order");
    let cards = order["cards"].as_array().unwrap();
    let index = |id: &str| cards.iter().position(|card| card == id).unwrap();
    session
        .resolve_decision(&json!({
            "decision_id":order["decision_id"],"order":[index("A037"),index("B016"),index("D081")],
        }))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "a037_renovation_exchange");
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id":exchange["decision_id"],"confirmed":confirmed,
            }))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"],"stable_cell":null,
            }))
            .unwrap();
        let home = branch.view()["decision"].clone();
        assert_eq!(home["type"], "ale_benches");
        let paused = branch.export_save().unwrap();
        for pay in [false, true] {
            let mut finished = branch.clone();
            finished.import_save(&paused).unwrap();
            assert_eq!(finished.view()["decision"], home);
            finished
                .resolve_decision(&json!({
                    "decision_id":home["decision_id"],"ale_benches":pay,
                }))
                .unwrap();
            assert_eq!(finished.game.public.round, 9);
            let owner = &finished.game.public.players[0];
            assert_eq!(
                owner.supply.grain,
                before.supply.grain + u32::from(confirmed) - u32::from(pay)
            );
            assert_eq!(
                owner.bonus_points,
                before.bonus_points + i32::from(confirmed) + i32::from(pay)
            );
            assert_a037_session_replay(&mut finished);
        }
    }
}

#[test]
fn a037_web_terminal_renovation_returns_to_manual_r7_harvest() {
    let mut game = crate::engine::renovation_followup_tests::a037_before_normal_renovation(false);
    let work = |game: &mut Game, seat, space| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    for round in [5, 6] {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::ClayPit);
        work(&mut game, 1, Space::Fishing);
        work(&mut game, 0, Space::ReedBank);
        work(
            &mut game,
            1,
            if round == 5 {
                Space::Forest
            } else {
                Space::MeetingPlace
            },
        );
    }
    assert_eq!(game.public.round, 7);
    work(&mut game, 1, Space::Forest);
    work(&mut game, 0, Space::DayLaborer);
    work(&mut game, 1, Space::Fishing);
    let before = game.public.players[0].clone();
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space":Space::HouseRedevelopment,
            "detail":Detail::Renovate {bonus_improvement:None,instant_bake:0,pastures:vec![]},
        }))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e013_trigger_order");
    let cards = order["cards"].as_array().unwrap();
    let index = |id: &str| cards.iter().position(|card| card == id).unwrap();
    session
        .resolve_decision(&json!({
            "decision_id":order["decision_id"],"order":[index("A037"),index("B016"),index("D081")],
        }))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "a037_renovation_exchange");
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id":exchange["decision_id"],"confirmed":confirmed,
            }))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"],"stable_cell":null,
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow terminal A037");
        };
        let projected = work.final_work_projection(&branch.game).unwrap();
        assert_eq!(
            projected.public.players[0].supply.grain,
            before.supply.grain + u32::from(confirmed)
        );
        assert_eq!(
            projected.public.players[0].supply.wood,
            before.supply.wood - u32::from(confirmed)
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding must follow");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&fed.players[0]);
        branch.harvest(&json!({"breeding":breeding})).unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            before.bonus_points + i32::from(confirmed)
        );
        assert_a037_session_replay(&mut branch);
    }
}

#[test]
fn e013_web_renovation_order_and_optional_b016_survive_ordinary_save_replay() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{House, RoundCard};

    let cards = card_set_for_game(4, true);
    let ids = ["D081", "B016", "E013", "D111", "B055"];
    let mut hands = vec![
        ids.map(str::to_owned).to_vec(),
        vec!["D163".to_owned()],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind && !ids.contains(&card.id.as_str()) && card.id != "D163"
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => 3,
                (0 | 1, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment))
                .then_some(game)
        })
        .unwrap();
    let other_spaces = [
        Space::ClayPit,
        Space::Fishing,
        Space::ReedBank,
        Space::Copse,
        Space::Grove,
        Space::DayLaborer,
    ];
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        let (first, detail) = match round {
            1 => (Space::Forest, Detail::None),
            2 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D111".into(),
                },
            ),
            _ => (Space::ResourceMarket, Detail::None),
        };
        work(&mut game, 0, first, detail);
        for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
            if round == 1 && seat == 0 {
                work(
                    &mut game,
                    1,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D163".into(),
                    },
                );
            } else {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        if round == 4 {
            work(&mut game, 0, Space::Hollow, Detail::None);
        } else {
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: ids[usize::from(round) - 1].into(),
                },
            );
        }
        for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].supply.clay, 8);
    assert_eq!(game.public.players[0].supply.stone, 1);
    let free = FreeAction::CardAnytime {
        card_id: "E013".into(),
        effect_index: 0,
        payload: crate::engine::AnytimePayload::Simple,
    };
    assert!(!game.legal_anytime_actions(0).contains(&free));
    assert!(game.validate_free(0, &free).is_err());
    work(&mut game, 0, Space::ResourceMarket, Detail::None);
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(
        &mut game,
        0,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 6);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.stone, 3,
        "D081 rewarded the ordinary first renovation"
    );
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B055".into(),
        },
    );
    for (seat, space) in other_spaces[..3].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(&mut game, 0, Space::Forest, Detail::None);
    for (seat, space) in other_spaces[3..].iter().copied().enumerate() {
        work(&mut game, seat + 1, space, Detail::None);
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    let stock = |game: &Game| game.public.card_accumulations[&0]["B055"][&crate::model::Good::Food];
    assert_eq!(
        stock(&game),
        2,
        "Forest consumes one of the three B055 food"
    );
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    assert_eq!(before.players[0].supply.stone, 2);
    assert_eq!(
        before.players[1].supply.stone, 2,
        "D163 did not react to the first clay renovation"
    );
    assert_eq!(
        session.view()["free_action_hints"]["e013_renovation"],
        json!(free)
    );
    session.free(&json!({"action":free})).unwrap();
    let choice = session.view()["decision"].clone();
    assert_eq!(choice["type"], "e013_trigger_order");
    assert_eq!(
        session.game.public.players[1].supply.stone, 3,
        "D163 gets exactly one before the owner's prompt"
    );
    assert_eq!(session.game.public.players[0].house, House::Stone);
    assert_eq!(
        session.game.public.players[0].supply.stone,
        before.players[0].supply.stone - 2
    );
    assert_eq!(
        session.game.public.players[0].supply.reed,
        before.players[0].supply.reed
    );
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.used, before.used);
    let saved = session.export_save().unwrap();
    let order_id = choice["decision_id"].as_u64().unwrap();
    let options = choice["cards"].as_array().unwrap();
    assert_eq!(options.len(), 4);
    let b016 = options.iter().position(|id| id == "B016").unwrap();
    let d081 = options.iter().position(|id| id == "D081").unwrap();
    let d111 = options.iter().position(|id| id == "D111").unwrap();
    let b055 = options.iter().position(|id| id == "B055").unwrap();
    let deliveries = |game: &Game, round| {
        game.public.players[0]
            .round_space_deliveries
            .get(&round)
            .map_or(0, |items| {
                items.iter().filter(|item| item.card_id == "D111").count()
            })
    };
    for target in 8..=11 {
        assert_eq!(
            deliveries(&session.game, target),
            1,
            "first renovation's delivery"
        );
    }
    assert_eq!(deliveries(&session.game, 13), 0);
    for (order, place) in [
        (vec![b016, d081, d111, b055], true),
        (vec![b055, d111, d081, b016], false),
    ] {
        let mut branch = session.clone();
        branch.import_save(&saved).unwrap();
        assert_eq!(branch.view()["decision"], choice);
        assert!(branch
            .resolve_decision(&json!({"decision_id":order_id,"order":[b016,b016,d111,b055]}))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), saved);
        let stable_first = order[0] == b016;
        branch
            .resolve_decision(&json!({"decision_id":order_id,"order":order}))
            .unwrap();
        let stable = branch.view()["decision"].clone();
        assert_eq!(stable["type"], "e013_renovation_stable");
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            before.players[0].supply.stone - 2 + u32::from(!stable_first)
        );
        assert_eq!(
            deliveries(&branch.game, 8),
            if stable_first { 1 } else { 2 }
        );
        assert_eq!(
            deliveries(&branch.game, 13),
            if stable_first { 0 } else { 1 }
        );
        assert_eq!(stock(&branch.game), if stable_first { 2 } else { 3 });
        let cell = stable["cells"][0].as_u64().unwrap();
        let paused = branch.export_save().unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], stable);
        assert_eq!(stock(&branch.game), if stable_first { 2 } else { 3 });
        assert_eq!(branch.game.public.players[1].supply.stone, 3);
        assert_eq!(
            deliveries(&branch.game, 8),
            if stable_first { 1 } else { 2 }
        );
        branch
            .resolve_decision(&json!({
                "decision_id":stable["decision_id"],"stable_cell":place.then_some(cell),
            }))
            .unwrap();
        assert_eq!(
            branch.game.public.players[0].farm[cell as usize].stable,
            place
        );
        assert_eq!(
            branch.game.public.players[0].supply.wood,
            before.players[0].supply.wood
        );
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            before.players[0].supply.stone - 1
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            branch.game.public.players[1].supply.stone, 3,
            "resume cannot reward D163 again"
        );
        for target in 8..=11 {
            assert_eq!(
                deliveries(&branch.game, target),
                2,
                "one delivery per renovation"
            );
        }
        assert_eq!(deliveries(&branch.game, 12), 1);
        assert_eq!(deliveries(&branch.game, 13), 1);
        assert_eq!(stock(&branch.game), 3, "B055 restocks in either order");
        assert!(!branch.game.legal_anytime_actions(0).contains(&free));
        let settled = branch.export_save().unwrap();
        branch.import_save(&settled).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

fn a073_web_before_real_r4_fence(final_worker: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["A073".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.id != "A073" && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let keep = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(pool.by_ref().take(7 - keep).map(|card| card.id.clone()));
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
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("ordinary deal");
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && (!final_worker || opening.contains(&RoundCard::MajorImprovement)))
            .then_some(game)
        })
        .expect("Fencing available by R2");
    let work = |game: &mut Game, player: usize, space: Space, detail: Detail| {
        assert_eq!(game.public.active_player, player);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Forest,
                Detail::None,
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Forest,
                Detail::None,
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![6]],
                },
            ),
            _ => (
                if final_worker {
                    Space::MajorImprovement
                } else {
                    Space::MeetingPlace
                },
                Detail::PlayMinor {
                    card_id: "A073".into(),
                },
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        let last = if round == 3 && final_worker {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        };
        work(&mut game, 1, last, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    if final_worker {
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    } else {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.will_harvest_after_work(), final_worker);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Fencing,"detail":
        Detail::Fence { pastures: vec![vec![6], vec![7, 8]] }}))
        .unwrap();
    session
}

#[test]
fn a073_web_ratifies_a_real_fence_then_replays_sow_or_decline() {
    use crate::model::{Crop, Tile};
    let session = a073_web_before_real_r4_fence(false);
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a073_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    let live = session.export_save().unwrap();
    let mut restored = session.clone();
    restored.import_save(&live).unwrap();
    assert_eq!(restored.view()["decision"], offer);
    assert!(restored
        .resolve_decision(&json!({"decision_id":id + 1,"plantings":null}))
        .is_err());
    let planting = json!({"cell":2,"crop":"grain"});
    assert!(restored
        .resolve_decision(&json!({
            "decision_id":id,"plantings":[planting.clone(), planting.clone()]
        }))
        .is_err());
    assert_eq!(restored.view()["decision"], offer);
    assert_eq!(restored.game.public, session.game.public);
    for accepted in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"plantings":
                if accepted { json!([planting.clone()]) } else { Value::Null }
            }))
            .unwrap();
        assert!(branch
            .game
            .log
            .events
            .iter()
            .any(|e| e.kind == "pending_resolution" && e.player == Some(0)));
        if matches!(branch.pending, Some(PendingHarvest::Feeding(_))) {
            branch
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding follows feeding");
            };
            let preview = work.preview(&branch.game, Some(feeding)).unwrap();
            let breeding = BreedingPlan::simple(&preview.players[0]);
            branch.harvest(&json!({"breeding": breeding})).unwrap();
        }
        let p = &branch.game.public.players[0];
        // CPU may complete R4; compare sowing itself, not the crop stack
        // before/after its next harvest.
        assert_eq!(
            matches!(
                p.farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ),
            accepted
        );
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

fn e132_before_normal_harvest(target: u8, limited_grain: bool, with_d099: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let cards = card_set_for_game(2, true);
    assert!(cards.definition("E132").is_some());
    let mut hands = vec![vec!["E132".to_owned()], Vec::new()];
    if with_d099 {
        hands[0].push("D099".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count0 = if kind == CardKind::Occupation {
            if with_d099 {
                5
            } else {
                6
            }
        } else {
            7
        };
        let mut pool = cards
            .definitions
            .iter()
            .filter(|d| d.id != "E132" && (!with_d099 || d.id != "D099") && d.kind == kind);
        hands[0].extend(pool.by_ref().take(count0).map(|d| d.id.clone()));
        hands[1].extend(pool.by_ref().take(7).map(|d| d.id.clone()));
    }
    let mut game = (1..=64)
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
            (game.hidden_round_deck.iter().rev().nth(6) == Some(&RoundCard::VegetableSeeds))
                .then_some(game)
        })
        .expect("a genuine R8 vegetable seeds reveal");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=target {
        assert_eq!(game.public.round, round);
        let first = match round {
            1 => Space::Lessons,
            2 if with_d099 => Space::Lessons,
            3 if with_d099 => Space::ClayPit,
            5..=7 if limited_grain => Space::ReedBank,
            2..=7 => Space::GrainSeeds,
            _ => Space::VegetableSeeds,
        };
        let detail = if round == 1 {
            Detail::PlayOccupation {
                card_id: "E132".into(),
            }
        } else if round == 2 && with_d099 {
            Detail::PlayOccupation {
                card_id: "D099".into(),
            }
        } else {
            Detail::None
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        if round == target {
            break;
        }
        work(&mut game, 1, Space::Fishing, Detail::None);
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
    session
}

fn e132_finish_web_harvest(session: &mut Session, exchange: bool) {
    session
        .harvest(&json!({"feeding": FeedingPlan {
            e132_exchange: exchange, ..FeedingPlan::default()
        }}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding after the feeding decision");
    };
    let preview = work.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&preview.players[0]);
    session.harvest(&json!({"breeding": breeding})).unwrap();
}

#[test]
fn e132_grain_and_vegetable_are_spent_once_per_harvest() {
    let initial = e132_before_normal_harvest(9, false, false);
    let mut kept = initial.clone();
    let mut swapped = initial.clone();
    e132_finish_web_harvest(&mut kept, false);
    e132_finish_web_harvest(&mut swapped, true);
    let (a, b) = (
        &kept.game.public.players[0].supply,
        &swapped.game.public.players[0].supply,
    );
    assert_eq!(
        (b.grain, b.vegetable, b.food),
        (a.grain - 1, a.vegetable - 1, a.food + 6)
    );
}

#[test]
fn e132_final_harvest_spent_pair_cannot_score_and_other_pairs_are_optional() {
    let mut insufficient = e132_before_normal_harvest(14, true, false);
    e132_finish_web_harvest(&mut insufficient, true);
    assert_eq!(
        insufficient.view()["decision"]["maximum"],
        2,
        "the pair spent for food cannot be paid again during final scoring"
    );

    let mut initial = e132_before_normal_harvest(14, false, false);
    e132_finish_web_harvest(&mut initial, true);
    let view = initial.view()["decision"].clone();
    assert_eq!(view["source_card"], "E132");
    assert_eq!(view["maximum"], 3);
    let id = view["decision_id"].as_u64().unwrap();
    assert!(!initial.game.public.finished);
    let save = initial.export_save().unwrap();
    initial.import_save(&save).unwrap();
    assert_eq!(initial.view()["decision"], view);
    assert!(initial
        .resolve_decision(&json!({"decision_id":id,"count":4}))
        .is_err());
    assert!(initial
        .resolve_decision(&json!({"decision_id":id+1,"count":1}))
        .is_err());
    assert_eq!(initial.view()["decision"], view);
    let before = initial.game.public.players[0].clone();
    for count in 0..=3 {
        let mut branch = initial.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"count":count}))
            .unwrap();
        assert!(branch.game.public.finished);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.grain, before.supply.grain - count);
        assert_eq!(owner.supply.vegetable, before.supply.vegetable - count);
        assert_eq!(owner.bonus_points, before.bonus_points + count as i32 * 2);
        let score = crate::score::score_with_cards(
            crate::score::scoring_input_for_game_player(&branch.game, owner.id).unwrap(),
            &branch.game.card_set,
        );
        let mut paid = before.clone();
        paid.supply.grain -= count;
        paid.supply.vegetable -= count;
        let base = crate::score::score(&paid);
        assert_eq!(score.categories["grain"], base.categories["grain"]);
        assert_eq!(
            score.categories["vegetables"],
            base.categories["vegetables"]
        );
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

#[test]
fn a073_human_final_worker_can_sow_before_manual_feeding_and_breeding() {
    use crate::model::{Crop, Tile};
    let session = a073_web_before_real_r4_fence(true);
    let view = session.view();
    assert_eq!(view["decision"]["type"], "a073_sow");
    assert!(view["harvest"].is_null());
    assert!(session.export_save().is_err(), "the work is staged");
    let id = view["decision"]["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let mut declined = session.clone();
    assert!(
        declined
            .resolve_decision(&json!({
                "decision_id":id,"plantings":[{"cell":6,"crop":"grain"}],
            }))
            .is_err(),
        "a pasture is not a field"
    );
    assert_eq!(declined.game.public, before);
    assert_eq!(declined.view()["decision"], view["decision"]);

    for accepted in [false, true] {
        let mut branch = session.clone();
        let plantings = if accepted {
            json!([{"cell":2,"crop":"grain"}])
        } else {
            Value::Null
        };
        branch
            .resolve_decision(&json!({"decision_id":id,"plantings":plantings}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("A073 must continue to manual feeding");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        let expected = if accepted {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            }
        } else {
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        };
        assert_eq!(preview.players[0].farm[2].tile, expected);
        assert_eq!(
            branch.game.public, before,
            "feeding preview must not commit work"
        );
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
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(branch.game.public.players[0].farm[2].tile, expected);
        let score_state = branch.game.public.clone();
        let save = branch.export_save().unwrap();
        branch.import_save(&save).unwrap();
        assert_eq!(branch.game.public, score_state);
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, score_state);
    }
}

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

fn e134_real_r7_newborn_session(c098: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| card.id != "E134" && (!c098 || card.id != "C098"));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3735,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10, 11],
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: crate::model::Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    game.apply_with_plans(
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
        Some(vec![
            FeedingPlan {
                e134_store_crop: Some(Good::Grain),
                ..Default::default()
            },
            FeedingPlan::default(),
        ]),
        None,
        &SimpleHarvestDetails,
    )
    .unwrap();
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    placement.to_stables = vec![9, 10];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(placement),
    })
    .unwrap();
    for (index, space) in [
        Space::Forest,
        Space::DayLaborer,
        Space::ClayPit,
        Space::DayLaborer,
        Space::Forest,
        Space::Fishing,
        Space::ClayPit,
        Space::DayLaborer,
        Space::Forest,
        Space::Fishing,
    ]
    .into_iter()
    .enumerate()
    {
        let (space, detail) = if c098 && index == 3 {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            )
        } else {
            (space, Detail::None)
        };
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    session
}

#[test]
fn e134_ordinary_web_selects_newborn_at_breeding_and_preserves_parents() {
    use crate::breeding::{BirthChoice, BirthDestination};
    let mut session = e134_real_r7_newborn_session(false);
    assert!(session.view()["harvest"]["e134_newborn_options"].is_null());
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    assert_eq!(
        session.view()["harvest"]["e134_newborn_options"],
        json!([Animal::Sheep])
    );
    let birth = |destination| BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination,
        }],
        before_birth: None,
        e090_plows: 0,
    };
    let before = session.game.public.clone();
    assert!(session
        .harvest(
            &json!({"breeding":birth(BirthDestination::Discard),"e134_store_newborn":Animal::Sheep})
        )
        .is_err());
    assert_eq!(session.game.public, before);
    assert_eq!(session.view()["harvest"]["phase"], "breeding");
    assert!(session.harvest(&json!({"breeding":birth(BirthDestination::Stable(11)),"e134_store_newborn":Animal::Boar})).is_err());
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({"breeding":birth(BirthDestination::Stable(11)),
            "e134_store_newborn":accepted.then_some(Animal::Sheep)}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
        assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
        assert_eq!(
            owner.farm[11].stable_animal,
            (!accepted).then_some(Animal::Sheep)
        );
        let stored = branch
            .game
            .public
            .card_storage(0, "E134")
            .map(|s| s.stack.len())
            .unwrap_or(0);
        assert_eq!(stored, 1 + usize::from(accepted));
        let offered = branch.view()["free_action_hints"]["e134_exchange"].clone();
        if accepted {
            assert_eq!(offered["points"], 3);
            let points = branch.game.public.players[0].bonus_points;
            let request = json!({"action":offered["action"]});
            assert_eq!(
                branch
                    .preview_action(&json!({"kind":"free","action":offered["action"]}))
                    .unwrap()["legal"],
                true
            );
            branch.free(&request).unwrap();
            assert_eq!(branch.game.public.players[0].bonus_points, points + 3);
            assert!(branch.game.public.card_storage(0, "E134").is_none());
            assert!(branch.view()["free_action_hints"]["e134_exchange"].is_null());
            let before = branch.game.public.clone();
            assert!(branch.free(&request).is_err());
            assert_eq!(branch.game.public, before);
        } else {
            assert!(offered.is_null());
        }
        let save = branch.export_save().unwrap();
        let actual = branch.game.public.clone();
        branch.import_save(&save).unwrap();
        assert_eq!(branch.game.public, actual);
    }
}

#[test]
fn e134_c098_replan_selects_actual_newborn_after_feeding() {
    use crate::breeding::{BirthChoice, BirthDestination};
    let mut session = e134_real_r7_newborn_session(true);
    session.bind_stage_id();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "C098");
    let id = offer["decision_id"].as_u64().unwrap();
    let birth = |destination| BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination,
        }],
        before_birth: None,
        e090_plows: 0,
    };
    for confirmed in [false, true] {
        let mut accepted_offer = session.clone();
        accepted_offer
            .resolve_decision(&json!({
                "cube_cutter":true,"decision_id":id,"confirmed":confirmed
            }))
            .unwrap();
        let feeding_id = accepted_offer.view()["harvest"]["decision_id"]
            .as_u64()
            .unwrap();
        accepted_offer
            .harvest(&json!({
                "cube_cutter":true,"decision_id":feeding_id,"feeding":FeedingPlan::default()
            }))
            .unwrap();
        let view = accepted_offer.view()["harvest"].clone();
        assert_eq!(view["phase"], "breeding");
        assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
        let breeding_id = view["decision_id"].as_u64().unwrap();
        let before = accepted_offer.game.public.clone();
        let Some(PendingHarvest::CubeCutter(stage)) = &accepted_offer.pending else {
            panic!("C098 replan breeding");
        };
        let mut forged = stage.staged.clone();
        let mut plans: Vec<_> = forged
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        plans[0] = birth(BirthDestination::Stable(11));
        let forged_before = forged.save_json().unwrap();
        assert!(forged
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"plans":plans,"e134_store_newborn":Animal::Sheep,"extra":true})
            })
            .is_err());
        assert_eq!(forged.save_json().unwrap(), forged_before);
        assert!(accepted_offer
            .harvest(&json!({
                "cube_cutter":true,"decision_id":breeding_id,
                "breeding":birth(BirthDestination::Discard),"e134_store_newborn":Animal::Sheep
            }))
            .is_err());
        assert!(accepted_offer
            .harvest(&json!({
                "cube_cutter":true,"decision_id":breeding_id,
                "breeding":birth(BirthDestination::Stable(11)),"e134_store_newborn":Animal::Boar
            }))
            .is_err());
        assert_eq!(accepted_offer.game.public, before);
        for selected in [None, Some(Animal::Sheep)] {
            let mut branch = accepted_offer.clone();
            let answer = json!({
                "cube_cutter":true,"decision_id":breeding_id,
                "breeding":birth(BirthDestination::Stable(11)),"e134_store_newborn":selected
            });
            branch.harvest(&answer).unwrap();
            assert_eq!(branch.game.public.round, 8);
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
            assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
            assert_eq!(
                owner.farm[11].stable_animal,
                selected.is_none().then_some(Animal::Sheep)
            );
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .unwrap()
                    .stack
                    .len(),
                1 + usize::from(selected.is_some())
            );
            assert!(branch.harvest(&answer).is_err());
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
    // A real crop chosen before the same C098 replan excludes later newborn storage.
    let mut crop = session.clone();
    crop.resolve_decision(&json!({
        "cube_cutter":true,"decision_id":id,"confirmed":false,
        "e134_store_crop":Good::Grain
    }))
    .unwrap();
    let feeding_id = crop.view()["harvest"]["decision_id"].as_u64().unwrap();
    crop.harvest(&json!({
        "cube_cutter":true,"decision_id":feeding_id,"feeding":FeedingPlan::default()
    }))
    .unwrap();
    let view = crop.view()["harvest"].clone();
    assert!(view["e134_newborn_options"].is_null());
    let breeding_id = view["decision_id"].as_u64().unwrap();
    assert!(crop
        .harvest(&json!({
            "cube_cutter":true,"decision_id":breeding_id,
            "breeding":birth(BirthDestination::Stable(11)),"e134_store_newborn":Animal::Sheep
        }))
        .is_err());
    crop.harvest(&json!({
        "cube_cutter":true,"decision_id":breeding_id,
        "breeding":birth(BirthDestination::Stable(11))
    }))
    .unwrap();
    assert_eq!(
        crop.game
            .public
            .card_storage(0, "E134")
            .unwrap()
            .stack
            .len(),
        2
    );
    assert_eq!(
        crop.game.public.players[0].farm[11].stable_animal,
        Some(Animal::Sheep)
    );
    assert_eq!(
        Game::load_json(&crop.game.save_json().unwrap())
            .unwrap()
            .public,
        crop.game.public
    );
}

#[test]
fn e134_crop_storage_precedes_c098_and_remains_frozen_during_feeding() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| !matches!(card.id.as_str(), "E134" | "C098"));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3735,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::Forest, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    session.bind_stage_id();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "cube_cutter");
    assert_eq!(offer["source_card"], "C098");
    assert_eq!(offer["e134_crop_options"], json!([Good::Grain]));
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    assert!(session
        .resolve_decision(&json!({"cube_cutter":true,"decision_id":id,
        "confirmed":true,"e134_store_crop":Good::Vegetable}))
        .is_err());
    assert_eq!(session.game.public, before);
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"cube_cutter":true,"decision_id":id,
            "confirmed":confirmed,"e134_store_crop":Good::Grain}))
            .unwrap();
        let view = branch.view();
        assert_eq!(view["harvest"]["phase"], "feeding");
        let feeding_id = view["harvest"]["decision_id"].as_u64().unwrap();
        assert!(branch
            .harvest(&json!({"cube_cutter":true,"decision_id":feeding_id,
            "feeding":FeedingPlan {e134_store_crop:Some(Good::Vegetable),..Default::default()}}))
            .is_err());
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feeding_id,"feeding":FeedingPlan::default()})).unwrap();
        let breeding_id = branch.view()["harvest"]["decision_id"].as_u64().unwrap();
        let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
            panic!("C098 breeding stage")
        };
        let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
        branch
            .harvest(&json!({"cube_cutter":true,"decision_id":breeding_id,"breeding":plan}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch.game.public.card_storage(0, "E134").unwrap().stack,
            vec![crate::card_storage::CardStorageItem::Good(Good::Grain)]
        );
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            before.players[0].bonus_points + i32::from(confirmed)
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_ordinary_web_quotes_actual_crop_storage_and_replays() {
    let session = e112_before_r4_web_harvest(Some("E134"), false);
    assert_eq!(
        session.view()["harvest"]["e134_crop_options"],
        json!([Good::Grain])
    );
    let mut invalid = session.clone();
    assert!(invalid
        .harvest(&json!({"feeding": FeedingPlan {
            e112_leave_crop_fields: vec![2,3], e134_store_crop: Some(Good::Grain),
            ..FeedingPlan::default()
        }}))
        .is_err());
    assert_eq!(invalid.game.public, session.game.public);
    assert_eq!(invalid.view()["harvest"]["phase"], "feeding");
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({"feeding": FeedingPlan {
                e112_leave_crop_fields: vec![2], e134_store_crop: accepted.then_some(Good::Grain),
                ..FeedingPlan::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual E134 crop storage");
        };
        let preview = work.preview(&branch.game, Some(feeding)).unwrap();
        let stored = |public: &PublicState| {
            public
                .card_storage(0, "E134")
                .map(|s| s.stack.clone())
                .unwrap_or_default()
        };
        let expected = if accepted {
            vec![crate::card_storage::CardStorageItem::Good(Good::Grain)]
        } else {
            vec![]
        };
        assert_eq!(stored(&preview), expected);
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&preview.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(stored(&branch.game.public), expected);
        let save = branch.export_save().unwrap();
        let actual = branch.game.public.clone();
        branch.import_save(&save).unwrap();
        assert_eq!(branch.game.public, actual);
    }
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

#[test]
fn e132_and_d099_same_owner_get_distinct_ordered_final_harvest_offers() {
    let mut session = e132_before_normal_harvest(14, false, true);
    e132_finish_web_harvest(&mut session, true);
    let d099 = session.view()["decision"].clone();
    assert_eq!(
        d099["source_card"], "D099",
        "same-seat order is card ID order"
    );
    assert_eq!(d099["maximum"], 2);
    let d099_id = d099["decision_id"].as_u64().unwrap();
    let before = session.game.public.players[0].clone();
    assert!(before.supply.clay >= 2);
    for pay_clay in [false, true] {
        let mut branch = session.clone();
        let paused = branch.export_save().unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], d099);
        branch
            .resolve_decision(&json!({"decision_id":d099_id, "count":if pay_clay { 2 } else { 0 }}))
            .unwrap();
        assert!(!branch.game.public.finished, "E132 is still pending");
        let e132 = branch.view()["decision"].clone();
        let id = e132["decision_id"].as_u64().unwrap();
        assert_ne!(id, d099_id);
        assert_eq!(e132["source_card"], "E132");
        assert_eq!(
            e132["maximum"],
            u32::min(before.supply.grain, before.supply.vegetable).min(3)
        );
        let midway = branch.game.public.players[0].clone();
        let clay = if pay_clay { 2 } else { 0 };
        assert_eq!(midway.supply.clay, before.supply.clay - clay);
        assert_eq!(midway.supply.grain, before.supply.grain);
        assert_eq!(midway.supply.vegetable, before.supply.vegetable);
        assert_eq!(midway.bonus_points, before.bonus_points + clay as i32);
        let paused = branch.export_save().unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], e132);
        assert!(branch
            .resolve_decision(&json!({"decision_id":d099_id, "count":1}))
            .is_err());
        assert_eq!(branch.view()["decision"], e132);
        branch
            .resolve_decision(&json!({"decision_id":id,"count":2}))
            .unwrap();
        assert!(branch.game.public.finished);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.clay, midway.supply.clay);
        assert_eq!(owner.supply.grain, midway.supply.grain - 2);
        assert_eq!(owner.supply.vegetable, midway.supply.vegetable - 2);
        assert_eq!(owner.bonus_points, midway.bonus_points + 4);
        let final_score = standings_for_game(&branch.game).unwrap();
        let saved = branch.export_save().unwrap();
        branch.import_save(&saved).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
        assert_eq!(standings_for_game(&replay).unwrap(), final_score);
    }
}

fn play_simple(session: &mut Session, space: Space) {
    let detail = SimpleDetails
        .produce(&session.game.observation(0).unwrap(), space)
        .expect("test policy detail")
        .detail;
    session
        .play(&json!({"space": space, "detail": detail}))
        .unwrap();
    while let Some(pending) = session.pending.clone() {
        match pending {
            PendingHarvest::PaidPlow(_)
            | PendingHarvest::Furrows { .. }
            | PendingHarvest::Construction { .. }
            | PendingHarvest::WaresSalesmanHarvest { .. }
            | PendingHarvest::PostWorkSequence { .. }
            | PendingHarvest::MushroomSequence(_)
            | PendingHarvest::A073Sow { .. }
            | PendingHarvest::CubeCutter(_) => {
                panic!("no card-specific Web choice in this fixture")
            }
            PendingHarvest::PlowFields {
                amount,
                valid_sites,
                ..
            } => {
                // Headless default: take the first `amount` valid sites.
                let site_indices: Vec<usize> =
                    (0..amount.min(valid_sites.len() as u32) as usize).collect();
                session
                    .game
                    .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                    .unwrap();
                session.pending = None;
                session.advance_cpu().unwrap();
            }
            PendingHarvest::Feeding(_) => session
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .unwrap(),
            PendingHarvest::Breeding(action, feeding) => {
                let preview = action.preview(&session.game, Some(&feeding)).unwrap();
                let choice = BreedingPlan::simple(&preview.players[0]);
                session.harvest(&json!({"breeding": choice})).unwrap();
            }
        }
    }
    // Engine-level decision windows (PendingDecision) are surfaced to the
    // real Web client as dialogs, but this headless fixture must resolve
    // them itself. Use the engine's headless defaults — the same choices
    // the AI and CLI paths take — so a card offer (e.g. B094's followup)
    // never stalls the turn loop.
    for _ in 0..32 {
        let Some(pending) = session.game.pending() else {
            break;
        };
        let default = pending
            .headless_default_resolution()
            .unwrap_or_else(|| panic!("no headless default for {:?}", pending.kind));
        session.game.resolve_pending_and_resume(default).unwrap();
        session.advance_cpu().unwrap();
    }
}

#[test]
fn manual_details_required_and_preview_does_not_commit() {
    let mut session = Session::new(Config::default()).unwrap();
    if session.game.public.active_player != 0 {
        session.advance_cpu().unwrap();
    }
    let legal = session.game.legal_spaces();
    let first = legal[0];
    let hash = session.game.state_hash();
    assert!(session.play(&json!({"space": first})).is_err());
    assert_eq!(session.game.state_hash(), hash);
}

#[test]
fn human_path_accepts_a_legal_non_default_detail_and_rejects_illegal() {
    let seed = (0..2_000u64)
        .find(|&seed| {
            let probe = Game::new(Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            });
            probe.public.start_player == 0
                && probe.public.revealed.first() == Some(&crate::model::RoundCard::Fencing)
        })
        .expect("seed with human start and Fencing revealed");
    let mut session = Session::new(Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    })
    .unwrap();
    assert_eq!(session.game.public.active_player, 0);
    session.game.public.players[0].supply.wood = 10;

    let hash = session.game.state_hash();
    // An illegal detail is rejected by the shared validator without
    // changing state; the web endpoint no longer filters by candidate set.
    assert!(session
        .play(&json!({"space":"fencing","detail":{"Fence":{"pastures":[[0,1]]}}}))
        .is_err());
    assert_eq!(session.game.state_hash(), hash);
    session
        .play(&json!({"space":"fencing","detail":{"Fence":{"pastures":[[1,2]]}}}))
        .expect("legal non-default detail accepted through the human endpoint");
    assert!(session.game.public.players[0]
        .pastures
        .iter()
        .any(|pasture| pasture.cells == vec![1, 2]));
}

#[test]
fn manual_free_action_is_logged_and_replays() {
    let mut session = Session::new(Config {
        seed: 34,
        ..Config::default()
    })
    .unwrap();
    let before = session.game.public.players[0].supply.food;
    session
        .free(&json!({"action": {"DiscardGood": {"good": "food", "quantity": 1}}}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.food, before - 1);
    let replay = Game::replay(session.game.config.clone(), &session.game.log.events).unwrap();
    assert_eq!(replay.state_hash(), session.game.state_hash());
}

#[test]
fn a001_shelter_web_validates_the_offer_before_building() {
    use crate::on_play_real_actions::tests::{fenced_shelter_game, shelter_action};
    let mut session = Session {
        game: fenced_shelter_game(false),
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock: crate::game_clock::GameClock::from_preset(
            3,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
        clock_match_id: next_clock_match_id(),
    };
    session
        .play(&serde_json::to_value(shelter_action()).unwrap())
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "shelter_stable");
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "site_index": 0}))
        .is_err());
    assert_eq!(session.view()["decision"], decision);
    session
        .resolve_decision(&json!({"decision_id": id, "site_index": 1}))
        .unwrap();
    assert!(!session.game.public.players[0].farm[2].stable);
    assert!(session.game.public.players[0].farm[3].stable);
}

#[test]
fn b019_c020_choose_order_and_finish_the_real_web_r9_harvest() {
    b019_farmland_optional_plows_preserve_order(false, true);
}

#[test]
fn b019_b090_and_three_way_order_survive_normal_farmland_replay() {
    b019_farmland_optional_plows_preserve_order(true, false);
    b019_farmland_optional_plows_preserve_order(true, true);
}

#[test]
fn b019_farmland_c026_keeps_real_source_and_bake_choice_in_web() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Improvement, RoundCard};

    let set = card_set_for_game(2, true);
    let featured = ["B019", "C026", "A101"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => 5,
                (0, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let (config, mut game) = (1..=128)
        .find_map(|seed| {
            let config = Config {
                seed,
                ..Config::default()
            };
            let game = Game::with_cards_and_hands_with_start_player(
                config.clone(),
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::MajorImprovement)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|card| *card == RoundCard::MajorImprovement))
            .then_some((config, game))
        })
        .expect("market is revealed by R3");
    let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        let owner = match round {
            1 => [
                (Space::Forest, Detail::None),
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "A101".into(),
                    },
                ),
            ],
            2 => [
                (Space::MeetingPlace, minor("B019")),
                (Space::ClayPit, Detail::None),
            ],
            3 => [
                (Space::MeetingPlace, minor("C026")),
                (
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                ),
            ],
            _ => [
                (Space::GrainSeeds, Detail::None),
                (Space::DayLaborer, Detail::None),
            ],
        };
        for ((space, detail), other) in owner.into_iter().zip([Space::ReedBank, Space::Fishing]) {
            work(&mut game, 0, space, detail);
            work(&mut game, 1, other, Detail::None);
        }
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    let food = game.public.players[0].supply.food;
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let mut session = Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        clock: fresh_match_clock(&json!({}), 2).unwrap(),
    };
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: base_cell }}))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "farmland_trigger_order");
    let cards = order["cards"].as_array().unwrap();
    let c026 = cards.iter().position(|card| card == "C026").unwrap();
    let b019 = cards.iter().position(|card| card == "B019").unwrap();
    assert_eq!(cards.len(), 2);
    let id = order["decision_id"].as_u64().unwrap();
    for confirmed in [false, true] {
        let mut trial = session.clone();
        trial
            .resolve_decision(&json!({"decision_id":id,"order":[c026,b019]}))
            .unwrap();
        let offer = trial.view()["decision"].clone();
        assert_eq!(offer["type"], "farmland_bake");
        assert_eq!(offer["source_card"], "C026");
        let bake_id = offer["decision_id"].as_u64().unwrap();
        assert!(trial
            .resolve_decision(&json!({"decision_id":id,"confirmed":confirmed}))
            .is_err());
        assert_eq!(trial.view()["decision"], offer);
        trial
            .resolve_decision(&json!({"decision_id":bake_id,"confirmed":confirmed}))
            .unwrap();
        let plow = trial.view()["decision"].clone();
        assert_eq!(plow["type"], "farmland_plow");
        assert_eq!(plow["source_card"], "B019");
        let plow_id = plow["decision_id"].as_u64().unwrap();
        trial
            .resolve_decision(&json!({"decision_id":plow_id,"cell":null}))
            .unwrap();
        assert_eq!(
            trial.game.public.players[0].supply.grain,
            u32::from(!confirmed)
        );
        assert_eq!(
            trial.game.public.players[0].supply.food,
            food + 2 * u32::from(confirmed)
        );
        assert_eq!(
            trial.game.public.card_accumulations[&0]["B019"][&Good::Food],
            2
        );
        let saved = trial.export_save().unwrap();
        trial.import_save(&saved).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &trial.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, trial.game.public);
        assert_eq!(replay.integrity_hash(), trial.game.integrity_hash());
    }
}

fn assert_b019_last_site(mut trial: Game) {
    // Only B019 is active here. Normal plowing takes the last legal site.
    use crate::model::Tile;

    let player = &mut trial.public.players[0];
    let cell = crate::sow_hooks::valid_plow_sites_for_player(player)[0];
    for (index, space) in player.farm.iter_mut().enumerate() {
        if index != cell && matches!(space.tile, Tile::Empty) {
            space.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    assert_eq!(
        crate::sow_hooks::valid_plow_sites_for_player(player),
        [cell]
    );
    let result = trial
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell },
        })
        .unwrap();
    assert!(matches!(result, crate::pending::Transition::Completed));
    let player = &trial.public.players[0];
    assert!(matches!(player.farm[cell].tile, Tile::Field { .. }));
    assert!(crate::sow_hooks::valid_plow_sites_for_player(player).is_empty());
    assert_eq!(trial.public.card_accumulations[&0]["B019"][&Good::Food], 2);
}

fn b019_farmland_optional_plows_preserve_order(b090: bool, c020: bool) {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    let occupation = if b090 { "B090" } else { "A101" };
    let mut featured = vec!["B019", occupation];
    if c020 {
        featured.push("C020");
    }
    let mut hands = vec![
        featured.iter().map(|id| (*id).to_owned()).collect(),
        Vec::new(),
    ];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut remaining = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => {
                    if c020 {
                        5
                    } else {
                        6
                    }
                }
                (0, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(remaining.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        seed: 19,
        ..Config::default()
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=8 {
        let (first, detail, second) = match round {
            1 => (
                Space::Forest,
                Detail::None,
                Detail::PlayOccupation {
                    card_id: occupation.into(),
                },
            ),
            2 => (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B019".into(),
                },
                Detail::None,
            ),
            _ => (Space::Forest, Detail::None, Detail::None),
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let second_space = if round == 1 {
            Space::Lessons
        } else {
            Space::DayLaborer
        };
        work(&mut game, 0, second_space, second);
        let last = if round == 8 {
            Space::MeetingPlace
        } else {
            Space::ReedBank
        };
        work(&mut game, 1, last, Detail::None);
        if round == 2 && !b090 {
            assert_b019_last_site(game.clone());
        }
    }
    assert_eq!(game.public.round, 9);
    work(
        &mut game,
        1,
        if b090 {
            Space::GrainSeeds
        } else {
            Space::ClayPit
        },
        Detail::None,
    );
    let detail = if c020 {
        Detail::PlayMinor {
            card_id: "C020".into(),
        }
    } else {
        Detail::None
    };
    work(&mut game, 0, Space::MeetingPlace, detail);
    work(&mut game, 1, Space::Fishing, Detail::None);
    assert!(game.will_harvest_after_work());
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let mut session = Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        clock: fresh_match_clock(&json!({}), 2).unwrap(),
    };
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: base_cell }}))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "farmland_trigger_order");
    let order_id = order["decision_id"].as_u64().unwrap();
    assert!(
        session.export_save().is_err(),
        "the work is still only staged"
    );
    let cards = order["cards"].as_array().unwrap();
    assert_eq!(cards.len(), if b090 && c020 { 3 } else { 2 });
    assert!(cards.contains(&json!("B019")));
    assert_eq!(cards.contains(&json!("B090")), b090);
    assert_eq!(cards.contains(&json!("C020")), c020);
    let mut permutations = Vec::new();
    for first in 0..cards.len() {
        for second in (0..cards.len()).filter(|&i| i != first) {
            let mut sequence = vec![first, second];
            sequence.extend((0..cards.len()).filter(|&i| i != first && i != second));
            permutations.push(sequence);
        }
    }
    for sequence in permutations {
        let mut trial = session.clone();
        assert!(trial
            .resolve_decision(&json!({"decision_id":order_id,"order":[0,0]}))
            .is_err());
        assert_eq!(trial.view()["decision"], order);
        trial
            .resolve_decision(&json!({"decision_id":order_id,"order":sequence}))
            .unwrap();
        let mut previous_id = order_id;
        let mut chosen_cells = vec![json!(base_cell)];
        let mut b019_used = false;
        for (step, &index) in sequence.iter().enumerate() {
            let offer = trial.view()["decision"].clone();
            assert_eq!(offer["type"], "farmland_plow");
            assert_eq!(offer["source_card"], cards[index]);
            assert_eq!(offer["amount"], 1);
            let id = offer["decision_id"].as_u64().unwrap();
            assert_ne!(id, previous_id);
            assert!(trial
                .resolve_decision(&json!({"decision_id":previous_id,"cell":null}))
                .is_err());
            assert!(trial
                .resolve_decision(&json!({"decision_id":id,"cell":base_cell}))
                .is_err());
            assert_eq!(trial.view()["decision"], offer);
            let sites = offer["valid_sites"].as_array().unwrap();
            assert!(chosen_cells.iter().all(|cell| !sites.contains(cell)));
            // Accept the first (and third, when offered); decline the middle/second.
            let cell = if step == 1 {
                Value::Null
            } else {
                sites[0].clone()
            };
            if !cell.is_null() {
                chosen_cells.push(cell.clone());
                b019_used |= cards[index] == "B019";
            }
            trial
                .resolve_decision(&json!({"decision_id":id,"cell":cell}))
                .unwrap();
            previous_id = id;
        }
        assert_eq!(trial.view()["harvest"]["phase"], "feeding");
        trial
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
            panic!("manual breeding must follow feeding");
        };
        let projected = work.preview(&trial.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&projected.players[0]);
        trial.harvest(&json!({"breeding":breeding})).unwrap();
        assert_eq!(trial.game.public.round, 10);
        let farm = &trial.game.public.players[0].farm;
        assert_eq!(
            farm.iter()
                .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
                .count(),
            chosen_cells.len()
        );
        assert_eq!(
            trial.game.public.card_accumulations[&0]["B019"][&Good::Food],
            if b019_used { 1 } else { 2 }
        );
        let save = trial.export_save().unwrap();
        trial.import_save(&save).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &trial.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, trial.game.public);
        assert_eq!(replay.integrity_hash(), trial.game.integrity_hash());
    }
}

#[test]
fn harvest_decisions_require_human_and_replay() {
    let mut session = Session::new(Config {
        seed: 123,
        ..Config::default()
    })
    .unwrap();
    for _ in 0..80 {
        if let Some(PendingHarvest::Feeding(action)) = session.pending.clone() {
            let before = session.game.state_hash();
            let preview = action.preview(&session.game, None).unwrap();
            assert_eq!(preview.round, 4);
            let mut plan = FeedingPlan::default();
            plan.priorities.reverse();
            session.harvest(&json!({"feeding": plan})).unwrap();
            assert_eq!(session.game.state_hash(), before);
            let (action, plans) = match session.pending.clone().unwrap() {
                PendingHarvest::Breeding(action, plans) => (action, plans),
                _ => panic!("breeding choice must follow feeding choice"),
            };
            let after_feeding = action.preview(&session.game, Some(&plans)).unwrap();
            let choice = BreedingPlan::simple(&after_feeding.players[0]);
            session.harvest(&json!({"breeding": choice})).unwrap();
            let replay =
                Game::replay(session.game.config.clone(), &session.game.log.events).unwrap();
            assert_eq!(replay.state_hash(), session.game.state_hash());
            return;
        }
        let space = session.game.legal_spaces()[0];
        let detail = SimpleDetails
            .produce(&session.game.observation(0).unwrap(), space)
            .unwrap()
            .detail;
        session
            .play(&json!({"space": space, "detail": detail}))
            .unwrap();
    }
    panic!("harvest was never reached");
}

#[test]
fn human_and_cpu_can_take_turns() {
    let mut session = Session::new(Config {
        seed: 5,
        ..Config::default()
    })
    .unwrap();
    for _ in 0..3 {
        if session.game.public.finished {
            break;
        }
        assert_eq!(session.game.public.active_player, 0);
        let space = session.game.legal_spaces()[0];
        play_simple(&mut session, space);
        session.game.validate().unwrap();
    }
}
#[test]
fn complete_four_player_human_vs_cpu_match() {
    let mut session = Session::new(Config {
        seed: 103,
        players: 4,
        additional_action_space_enabled: true,
    })
    .unwrap();
    for turn in 0..120 {
        if session.game.public.finished {
            break;
        }
        assert_eq!(session.game.public.active_player, 0, "turn {turn}");
        let obs = session.game.observation(0).unwrap();
        let legal = session.game.legal_spaces();
        let mut rng = ChaCha8Rng::seed_from_u64(turn);
        let space = EvaluationPolicy.select(&obs, &legal, &mut rng).unwrap();
        play_simple(&mut session, space);
    }
    assert!(session.game.public.finished);
    let replay = Game::replay(session.game.config.clone(), &session.game.log.events).unwrap();
    assert_eq!(replay.state_hash(), session.game.state_hash());
}

#[test]
fn complete_two_player_verified_cards_through_manual_requests() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .reset(&json!({"players": 2, "seed": 22, "preset": "verified"}))
        .unwrap();
    assert_eq!(session.view()["card_enabled"], true);
    for turn in 0..80 {
        if session.game.public.finished {
            break;
        }
        assert_eq!(session.game.public.active_player, 0, "turn {turn}");
        let obs = session.game.observation(0).unwrap();
        let legal = session.game.legal_spaces();
        let mut rng = ChaCha8Rng::seed_from_u64(turn);
        let space = if legal.contains(&Space::Lessons) {
            Space::Lessons
        } else {
            EvaluationPolicy.select(&obs, &legal, &mut rng).unwrap()
        };
        play_simple(&mut session, space);
        session.game.validate().unwrap();
    }
    assert!(session.game.public.finished, "manual card game must finish");
    assert_eq!(session.game.public.round, 14);
    assert!(
        session
            .game
            .public
            .players
            .iter()
            .any(|player| !player.played_cards.is_empty()),
        "the card-enabled UI path must actually play a card"
    );
    let replay = Game::replay_with_cards(
        session.game.config.clone(),
        (*session.game.card_set).clone(),
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), session.game.state_hash());
}

#[test]
fn draft_endpoints_fix_clockwise_direction_and_require_explicit_phase_order() {
    let mut session = Session::new(Config::default()).unwrap();
    assert!(
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,
                "direction_occupation":"right","direction_minor":"right"
            }))
            .is_err(),
        "7-7 still needs an explicit phase order"
    );
    assert!(
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,
                "direction_occupation":"left","direction_minor":"right",
                "occupation_phase_first":true
            }))
            .is_err(),
        "old reverse direction must not silently pass"
    );
    // Omitted direction now deliberately adopts the user-selected
    // clockwise rule instead of an unconfirmed tournament convention.
    session
        .start_draft(&json!({
            "mode":"draft_7_7","players":2,"seed":3,
            "occupation_phase_first":true
        }))
        .unwrap();
    let view = session.draft_view().unwrap();
    assert_eq!(view["direction_occupation"], "right");
    assert_eq!(view["direction_minor"], "right");
    let first = view["start_player"].as_u64().unwrap() as usize;
    assert!(first < 2);
}

#[test]
fn draft_web_plays_full_simultaneous_and_redacts_private_data() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .start_draft(&json!({
            "mode":"draft_10_7_simultaneous","players":2,"seed":9,
            "direction_occupation":"right","direction_minor":"right"
        }))
        .unwrap();
    for _ in 0..40 {
        let view = session.draft_view().unwrap();
        if view["complete"].as_bool().unwrap() {
            break;
        }
        let token = view["request_token"].as_u64().unwrap();
        let occupation = view["offered_occupation"][0].as_str().unwrap().to_owned();
        let minor = view["offered_minor"][0].as_str().unwrap().to_owned();
        session
            .draft_pick(&json!({"token":token,"occupation":occupation,"minor":minor}))
            .unwrap();
    }
    let view = session.draft_view().unwrap();
    assert!(view["complete"].as_bool().unwrap());
    assert_eq!(view["phase"], "complete");
    assert_eq!(
        view["own_final_hands"]["occupations"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    // The browser view never carries the private seed or a deck field.
    assert!(view.get("seed").is_none());
    assert!(view.get("packets").is_none());
    // Other seats' final hands are not exposed in the viewer payload.
    assert!(view.get("final_hands").is_none());
    session
        .draft()
        .unwrap()
        .state
        .validate_invariants()
        .unwrap();
}

#[test]
fn draft_web_rejected_pick_does_not_advance_cpu_or_state() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .start_draft(&json!({
            "mode":"draft_7_7","players":2,"seed":3,
            "direction_occupation":"right","direction_minor":"right",
            "occupation_phase_first":true
        }))
        .unwrap();
    let before = session.draft().unwrap().state.state_hash();
    let token = session.draft().unwrap().state.current_token();
    // Off-packet card: the human commit and the CPU follow-ups must not
    // happen at all.
    assert!(session
        .draft_pick(&json!({"token":token,"occupation":"NOT-OFFERED"}))
        .is_err());
    assert_eq!(session.draft().unwrap().state.state_hash(), before);
    assert!(session
        .draft()
        .unwrap()
        .state
        .commitments
        .iter()
        .all(Option::is_none));
    // A stale token is likewise atomic.
    assert!(session
        .draft_pick(&json!({"token":token + 5,"occupation":"NOT-OFFERED"}))
        .is_err());
    assert_eq!(session.draft().unwrap().state.state_hash(), before);
}

#[test]
fn draft_web_auto_plays_cpu_choice_mode() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .start_draft(&json!({
            "mode":"choose_10_7","players":3,"seed":17,
            "direction_occupation":"right","direction_minor":"right"
        }))
        .unwrap();
    let view = session.draft_view().unwrap();
    let token = view["request_token"].as_u64().unwrap();
    let occ = view["offered_occupation"]
        .as_array()
        .unwrap()
        .iter()
        .take(7)
        .map(|v| v.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    let minor = view["offered_minor"]
        .as_array()
        .unwrap()
        .iter()
        .take(7)
        .map(|v| v.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    session
        .draft_choice(&json!({"token":token,"occupations":occ,"minors":minor}))
        .unwrap();
    assert!(session.draft_view().unwrap()["complete"].as_bool().unwrap());
}

fn drive_draft_to_completion(session: &mut Session) {
    for _ in 0..40 {
        let view = session.draft_view().unwrap();
        if view["complete"].as_bool().unwrap() {
            return;
        }
        let token = view["request_token"].as_u64().unwrap();
        if view["phase"] == "choosing" {
            let take7 = |key: &str| {
                view[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .take(7)
                    .map(|value| value.as_str().unwrap().to_owned())
                    .collect::<Vec<_>>()
            };
            session
                .draft_choice(&json!({
                    "token": token,
                    "occupations": take7("offered_occupation"),
                    "minors": take7("offered_minor"),
                }))
                .unwrap();
            continue;
        }
        let active = view["active_kind"].as_str();
        let occupation = (active != Some("minor_improvement")
            && !view["offered_occupation"].as_array().unwrap().is_empty())
        .then(|| view["offered_occupation"][0].as_str().unwrap().to_owned());
        let minor = (active != Some("occupation")
            && !view["offered_minor"].as_array().unwrap().is_empty())
        .then(|| view["offered_minor"][0].as_str().unwrap().to_owned());
        session
            .draft_pick(&json!({"token":token,"occupation":occupation,"minor":minor}))
            .unwrap();
    }
    panic!("draft did not complete");
}

#[test]
fn draft_web_starts_a_game_from_the_drafted_hand_and_keeps_history() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .start_draft(&json!({
            "mode":"draft_7_7","players":2,"seed":606,
            "direction_occupation":"right","direction_minor":"right",
            "occupation_phase_first":true
        }))
        .unwrap();
    drive_draft_to_completion(&mut session);
    let view = session.draft_view().unwrap();
    assert_eq!(view["complete"], true);
    let expected = view["own_final_hands"]["occupations"]
        .as_array()
        .unwrap()
        .iter()
        .chain(view["own_final_hands"]["minors"].as_array().unwrap().iter())
        .map(|value| value.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    let history_len = view["history"].as_array().unwrap().len();
    assert!(history_len > 0);

    session.start_draft_game(&json!({})).unwrap();
    let started = session.draft_view().unwrap();
    assert_eq!(started["game_started"], true);
    // The observation history survives into the playing phase.
    assert_eq!(started["history"].as_array().unwrap().len(), history_len);
    assert_eq!(session.view()["draft"]["game_started"], true);

    let mut hand = session.game.cards.hands[0].clone();
    let mut expected = expected;
    hand.sort();
    expected.sort();
    assert_eq!(
        hand, expected,
        "the in-game hand is exactly the drafted 7 + 7"
    );
    assert_eq!(session.view()["hand"].as_array().unwrap().len(), 14);
    // A second start request is rejected.
    assert!(session.start_draft_game(&json!({})).is_err());
}

#[test]
fn draft_web_rejects_incomplete_start_without_touching_the_game() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .start_draft(&json!({
            "mode":"draft_7_7","players":2,"seed":1,
            "direction_occupation":"right","direction_minor":"right",
            "occupation_phase_first":true
        }))
        .unwrap();
    let hash = session.game.state_hash();
    assert!(session.start_draft_game(&json!({})).is_err());
    assert_eq!(session.game.state_hash(), hash);
    assert_eq!(session.draft_view().unwrap()["game_started"], false);
}

#[test]
fn web_deals_and_drafts_use_the_same_pool() {
    let mut session = Session::new(Config::default()).unwrap();
    for players in 2..=4 {
        session.reset(&json!({"players":players})).unwrap();
        assert!(!session.game.card_set.enabled());
        session
            .reset(&json!({"players":players,"preset":"implemented"}))
            .unwrap();
        let expected = session.game.card_set.content_hash();
        assert!(session.game.card_set.definition("A040").is_some());
        for mode in ["draft_7_7", "draft_10_7_simultaneous"] {
            session
                .start_draft(&json!({"players":players,"mode":mode,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true}))
                .unwrap();
            assert_eq!(
                session.draft.as_ref().unwrap().card_set.content_hash(),
                expected
            );
        }
    }
}

#[test]
fn draft_web_exposes_selectable_baselines_and_rejects_unknown_ai() {
    let mut session = Session::new(Config::default()).unwrap();
    assert!(session
        .start_draft(&json!({
            "mode":"draft_7_7","players":2,"seed":1,
            "direction_occupation":"right","direction_minor":"right",
            "occupation_phase_first":true,"draft_ai":"not_a_baseline"
        }))
        .is_err());
    for ai in ["random", "card_value", "synergy"] {
        session
            .start_draft(&json!({
                "mode":"draft_7_7","players":2,"seed":11,
                "direction_occupation":"right","direction_minor":"right",
                "occupation_phase_first":true,"draft_ai":ai
            }))
            .unwrap();
        assert_eq!(session.draft_view().unwrap()["ai"], ai);
        drive_draft_to_completion(&mut session);
        assert!(session.draft_view().unwrap()["complete"].as_bool().unwrap());
    }
}

#[test]
fn draft_web_verified_pool_seeds_a_playable_card_game() {
    let mut session = Session::new(Config::default()).unwrap();
    session
        .start_draft(&json!({
            "mode":"draft_7_7","players":2,"seed":707,
            "direction_occupation":"right","direction_minor":"right",
            "occupation_phase_first":true,"pool":"verified_basic"
        }))
        .unwrap();
    drive_draft_to_completion(&mut session);
    session.start_draft_game(&json!({"seed":808})).unwrap();
    assert_eq!(session.view()["card_enabled"], true);
    assert_eq!(
        session.view()["public"]["players"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(session.view()["hand"].as_array().unwrap().len(), 14);
    // Opponent hands stay hidden in the serialized session view.
    assert!(session.view().get("hidden_round_deck").is_none());
}

// ---- M9 save / restore (Issue #92) ------------------------------------

/// Play a few human turns through the same endpoint the UI uses, so the
/// save is taken from a realistic mid-game state.
fn play_turns(session: &mut Session, turns: usize) {
    for _ in 0..turns {
        if session.game.public.finished {
            return;
        }
        if session.pending.is_some() {
            let pending = session.pending.clone().expect("pending");
            match pending {
                PendingHarvest::PaidPlow(_)
                | PendingHarvest::Furrows { .. }
                | PendingHarvest::Construction { .. }
                | PendingHarvest::WaresSalesmanHarvest { .. }
                | PendingHarvest::PostWorkSequence { .. }
                | PendingHarvest::MushroomSequence(_)
                | PendingHarvest::A073Sow { .. }
                | PendingHarvest::CubeCutter(_)
                | PendingHarvest::PlowFields { .. } => {
                    panic!("no card-specific Web choice in this fixture")
                }
                PendingHarvest::Feeding(_) => session
                    .harvest(&json!({"feeding": FeedingPlan::default()}))
                    .unwrap(),
                PendingHarvest::Breeding(action, feeding) => {
                    let preview = action.preview(&session.game, Some(&feeding)).unwrap();
                    let choice = BreedingPlan::simple(&preview.players[0]);
                    session.harvest(&json!({"breeding": choice})).unwrap();
                }
            }
            continue;
        }
        if session.game.public.active_player != 0 {
            session.advance_cpu().unwrap();
            continue;
        }
        let space = session.game.legal_spaces()[0];
        play_simple(session, space);
    }
}

fn a149_web_session() -> Session {
    let mut definitions = vec![crate::cards::verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A149")
        .expect("A149 definition")];
    for index in 0..27 {
        definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            id: format!("WEB_A149_OCC_{index}"),
            kind: crate::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    for index in 0..28 {
        definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            id: format!("WEB_A149_MINOR_{index}"),
            kind: crate::cards::CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    let card_set = crate::cards::CardSet { definitions };
    let occupations: Vec<_> = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == crate::cards::CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<_> = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == crate::cards::CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    let hands = (0..4)
        .map(|seat| {
            let mut hand = occupations[seat * 7..(seat + 1) * 7].to_vec();
            hand.extend_from_slice(&minors[seat * 7..(seat + 1) * 7]);
            hand
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 149_001,
            additional_action_space_enabled: false,
        },
        card_set,
        hands,
        0,
    )
    .expect("valid four-player A149 web fixture");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A149".to_owned(),
        },
    })
    .expect("A149 plays through Lessons");
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 1;

    while game.public.active_player != 0 {
        let actor = game.public.active_player;
        let space = game
            .legal_spaces()
            .into_iter()
            .find(|space| *space != Space::TravelingPlayers)
            .expect("a non-Traveling Players action remains available");
        let detail = SimpleDetails
            .produce(&game.observation(actor).unwrap(), space)
            .expect("CPU fixture detail")
            .detail;
        game.apply(Action { space, detail })
            .expect("advance the fixture to the human seat");
    }
    let players = game.config.players;
    Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        clock: crate::game_clock::GameClock::from_preset(
            players,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
    }
}

#[test]
fn a149_web_surfaces_and_resolves_the_optional_room_sequence() {
    let mut session = a149_web_session();
    let rooms_before = session.game.public.players[0].rooms();
    session
        .play(&json!({"space":"traveling_players","detail":"None"}))
        .expect("human uses Traveling Players");
    let pending = session.game.pending().expect("A149 room choice pauses");
    let default_sites = match &pending.kind {
        PendingKind::BuildRooms { default_sites, .. } => default_sites.clone(),
        other => panic!("expected BuildRooms pending, got {other:?}"),
    };
    assert_eq!(session.view()["decision"]["type"], "build_rooms");
    assert!(session.view()["available"].as_array().unwrap().is_empty());
    assert!(session
        .play(&json!({"space":"forest","detail":"None"}))
        .is_err());
    assert!(session
        .free(&json!({"action":{"DiscardGood":{"good":"food","quantity":1}}}))
        .is_err());

    let pending_hash = session.game.state_hash();
    assert!(session.resolve_decision(&json!({"sites":[99]})).is_err());
    assert_eq!(session.game.state_hash(), pending_hash);
    assert!(
        session.game.has_pending(),
        "an invalid click keeps the choice open"
    );

    assert_eq!(default_sites.len(), 1);
    session
        .resolve_decision(&json!({"sites":default_sites}))
        .expect("the offered sequence resolves and resumes the work action");
    let player = &session.game.public.players[0];
    assert_eq!(player.rooms(), rooms_before + 1);
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.supply.reed, 0);
    assert!(!session.game.has_pending());
    assert!(session.view()["decision"].is_null());
}

#[test]
fn a168_web_lesson_purchase_and_decline_replay() {
    let mut session = Session::new(Config {
        players: 4,
        seed: 168,
        additional_action_space_enabled: false,
    })
    .unwrap();
    session.game = crate::card_events::a168_animal_teacher_scenario_tests::new_game();
    let occupation = |card_id: &str| Detail::PlayOccupation {
        card_id: card_id.to_owned(),
    };
    session
        .stage_human_work(&json!({"space":Space::Lessons,"detail":occupation("A168")}))
        .unwrap();
    assert!(session.view()["decision"].is_null());
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        session
            .game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    let before = session.game.public.players[0].supply.food;
    session
        .play(&json!({"space":Space::ExtraLessons,"detail":occupation("A168_SCEN_OCC_0")}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a168_animal_purchase");
    let id = decision["decision_id"].as_u64().unwrap();
    let options = decision["options"].as_array().unwrap();
    let sheep = options
        .iter()
        .position(|option| option["animal"] == "sheep" && option["plan"]["pet"] == true)
        .unwrap();
    assert_eq!(options[sheep]["cost"], 0);
    let original_hash = session.game.state_hash();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"option":options.len()}))
        .is_err());
    assert_eq!(session.game.state_hash(), original_hash);
    assert_eq!(session.view()["decision"], decision);

    for buy in [true, false] {
        let mut trial = session.clone();
        let choice = if buy { json!(sheep) } else { Value::Null };
        trial
            .resolve_decision(&json!({"decision_id":id,"option":choice}))
            .unwrap();
        assert_eq!(
            trial.game.public.players[0].animal_count(Animal::Sheep),
            u32::from(buy)
        );
        assert_eq!(trial.game.public.players[0].supply.food, before - 1);
        let mut restored = session.clone();
        restored.import_save(&trial.export_save().unwrap()).unwrap();
        assert_eq!(restored.game.state_hash(), trial.game.state_hash());
        assert_eq!(
            restored.game.public.players[0].animal_count(Animal::Sheep),
            u32::from(buy)
        );
    }
}

#[test]
fn b063_preoccupation_exchange_web_accepts_declines_and_replays() {
    use crate::card_events::a168_animal_teacher_scenario_tests::game_ready_for_a168_b063_lessons;

    for final_worker in [false, true] {
        let mut initial = Session::new(Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        })
        .unwrap();
        initial.game = game_ready_for_a168_b063_lessons(final_worker);
        initial
            .play(&json!({
                "space":Space::Lessons,
                "detail":Detail::PlayOccupation { card_id:"A168_SCEN_OCC_0".into() }
            }))
            .unwrap();
        let pre_cost = initial.view()["decision"].clone();
        assert_eq!(pre_cost["type"], "a168_b063_exchange");
        assert_eq!(pre_cost["source_card"], "B063");

        for take_exchange in [false, true] {
            let mut trial = initial.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":pre_cost["decision_id"],
                    "confirmed":take_exchange,
                }))
                .unwrap();
            let animal = trial.view()["decision"].clone();
            assert_eq!(animal["type"], "a168_animal_purchase");
            assert_eq!(animal["source_card"], "A168");
            let sheep = animal["options"]
                .as_array()
                .unwrap()
                .iter()
                .position(|option| option["animal"] == "sheep")
                .unwrap();
            trial
                .resolve_decision(&json!({
                    "decision_id":animal["decision_id"],
                    "option":sheep,
                }))
                .unwrap();

            let settled = if final_worker {
                let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                    panic!("card choices must lead to feeding");
                };
                work.preview(&trial.game, None).unwrap()
            } else {
                trial.game.public.clone()
            };
            let owner = &settled.players[0];
            assert_eq!(owner.supply.grain, u32::from(!take_exchange));
            assert_eq!(owner.animal_count(Animal::Sheep), 1);
            if final_worker {
                // The queued cattle sequence replays the sheep purchase
                // from a staged snapshot that no save file represents, so
                // the export stays refused until the harvest completes.
                assert!(trial.export_save().is_err());
                trial
                    .harvest(&json!({"feeding": FeedingPlan::default()}))
                    .unwrap();
                let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
                    panic!("feeding must lead to breeding");
                };
                let after_feeding = work.preview(&trial.game, Some(feeding)).unwrap();
                let breeding = BreedingPlan::simple(&after_feeding.players[0]);
                trial.harvest(&json!({"breeding":breeding})).unwrap();
                assert_eq!(trial.game.public.round, 5);
            }
            let mut restored = initial.clone();
            restored.import_save(&trial.export_save().unwrap()).unwrap();
            assert_eq!(restored.game.state_hash(), trial.game.state_hash());
        }
    }
}

#[test]
fn a168_and_d092_web_resume_both_lessons_orders() {
    use crate::card_events::a168_animal_teacher_scenario_tests::game_ready_for_a168_d092_lessons;
    let mut session = Session::new(Config {
        players: 4,
        seed: 168,
        additional_action_space_enabled: false,
    })
    .unwrap();
    session.game = game_ready_for_a168_d092_lessons();
    session
        .play(&json!({
            "space":Space::Lessons,
            "detail":Detail::PlayOccupation { card_id:"A168_SCEN_OCC_0".into() }
        }))
        .unwrap();
    let order = session.view()["decision"].clone();
    let cards = order["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 2);
    for first in ["A168", "D092"] {
        let i = cards.iter().position(|id| id == first).unwrap();
        for accept in [true, false] {
            let mut trial = session.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":order["decision_id"],"order":[i,1-i],
                }))
                .unwrap();
            for card in [first, if first == "A168" { "D092" } else { "A168" }] {
                let decision = trial.view()["decision"].clone();
                assert_eq!(decision["source_card"], card);
                let id = decision["decision_id"].clone();
                let answer = if card == "D092" {
                    assert_eq!(decision["type"], "a168_d092_growth");
                    assert_eq!(decision["bonus_point_delta"], -2);
                    json!({"decision_id":id,"confirmed":accept})
                } else {
                    let sheep = decision["options"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .position(|opt| opt["animal"] == "sheep")
                        .unwrap();
                    json!({"decision_id":id,"option":accept.then_some(sheep)})
                };
                trial.resolve_decision(&answer).unwrap();
            }
            let owner = &trial.game.public.players[0];
            assert_eq!(trial.game.public.round, 5);
            assert_eq!(owner.family, 2 + u8::from(accept));
            assert_eq!(owner.newborns, u8::from(accept));
            assert_eq!(owner.bonus_points, if accept { -2 } else { 0 });
            assert_eq!(owner.animal_count(Animal::Sheep), u32::from(accept));
            let newborns = |game: &Game| {
                game.public
                    .returning_home
                    .placements
                    .iter()
                    .filter(|record| record.owner == 0 && record.is_newborn)
                    .map(|record| record.space)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                newborns(&trial.game),
                if accept { vec![Space::Lessons] } else { vec![] }
            );
            let mut restored = session.clone();
            restored.import_save(&trial.export_save().unwrap()).unwrap();
            assert_eq!(restored.game.state_hash(), trial.game.state_hash());
            assert_eq!(restored.game.public.players[0].newborns, u8::from(accept));
            assert_eq!(newborns(&restored.game), newborns(&trial.game));

            // Run the same feeding function as harvest on the saved birth
            // state with enough food to measure the required payment.
            let mut fed = restored.game.clone();
            let feeding = vec![FeedingPlan::default(); fed.public.players.len()];
            fed.public.players[0].supply.food = 6;
            fed.feed_after_fields(&feeding).unwrap();
            assert_eq!(
                fed.public.players[0].supply.food,
                if accept { 1 } else { 2 }
            );
        }
    }
}

fn seeded_session(seed: u64) -> Session {
    Session::new(Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    })
    .unwrap()
}

#[test]
fn human_clock_runs_on_the_human_turn_and_an_expired_turn_auto_plays() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let mut session = seeded_session(44);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    // The clock starts when the human's turn begins, not at a later request.
    session.settle_match_clock_at(1_000).unwrap();
    assert!(
        session.human_turn(),
        "a fresh match opens on the human's turn"
    );
    assert_eq!(session.clock.active_player, Some(0));
    assert!(session.clock.events.is_empty());

    // Before the bank runs out nothing is recorded.
    session.enforce_match_clock_at(60_000).unwrap();
    assert!(session.clock.events.is_empty());

    // After expiry the timeout is recorded and a legal move is played.
    let before = session.game.log.events.len();
    session.enforce_match_clock_at(62_000).unwrap();
    assert_eq!(session.clock.events.len(), 1);
    assert!(session.clock.events[0].timed_out);
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert!(
        session.game.log.events.len() > before,
        "a provisional legal move was played for the human"
    );
}

fn timed_work_fixture() -> Session {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let mut session = seeded_session(44);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(1_000).unwrap();
    session
}

#[test]
fn timed_play_rejects_a_stale_work_turn_even_when_the_human_is_active_again() {
    let mut session = timed_work_fixture();
    let old = session.timed_work_revision().unwrap();
    let mut poll_first = session.clone();
    poll_first.enforce_match_clock_at(62_000).unwrap();
    assert!(
        poll_first.human_turn(),
        "the CPU has already returned play to the human"
    );
    let space = poll_first
        .game
        .legal_spaces()
        .into_iter()
        .find(|space| {
            matches!(
                space,
                Space::Forest
                    | Space::ClayPit
                    | Space::ReedBank
                    | Space::GrainSeeds
                    | Space::DayLaborer
            )
        })
        .expect("a plain legal human action remains");
    let request = json!({"space":space, "detail":"None", "work_revision":old});
    assert_eq!(
        session
            .play_with_match_clock_at(&request, 62_000)
            .unwrap_err(),
        TIMED_OUT_WORK
    );
    assert_eq!(session.game.log.events, poll_first.game.log.events);
    assert_eq!(session.clock.events, poll_first.clock.events);
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert_eq!(
        poll_first
            .play_with_match_clock_at(&request, 62_000)
            .unwrap_err(),
        STALE_TIMED_WORK
    );
    assert_eq!(session.game.log.events, poll_first.game.log.events);
    let mut fresh = request;
    fresh["work_revision"] = json!(session.timed_work_revision().unwrap());
    session
        .play_with_match_clock_at(&fresh, 62_000)
        .expect("the same action belongs to the new turn");
    assert!(session.game.log.events.len() > poll_first.game.log.events.len());
}

#[test]
fn failing_auto_play_rolls_back_the_clock_and_the_worker_together() {
    let mut session = timed_work_fixture();
    let saved_game = session.game.save_json().unwrap();
    let saved_clock = serde_json::to_value(&session.clock).unwrap();
    let saved_revision = session.timed_work_revision();
    let result = session.commit_expired_turn(61_001, |trial| {
        assert_eq!(trial.clock.players[0].timeouts, 1);
        let space = match trial.game.legal_spaces().into_iter().find(|space| {
            matches!(
                space,
                Space::Forest | Space::ClayPit | Space::ReedBank | Space::GrainSeeds
            )
        }) {
            Some(space) => space,
            None => return Err("missing legal fixture move".into()),
        };
        trial.game.apply(Action {
            space,
            detail: crate::engine::Detail::None,
        })?;
        Err("stop after a staged automatic move".into())
    });
    assert_eq!(result.unwrap_err(), "stop after a staged automatic move");
    assert_eq!(session.game.save_json().unwrap(), saved_game);
    assert_eq!(serde_json::to_value(&session.clock).unwrap(), saved_clock);
    assert_eq!(session.timed_work_revision(), saved_revision);
}

#[test]
fn rejects_timed_work_from_an_old_match_after_reset_to_unlimited() {
    let mut session = timed_work_fixture();
    let stale = session.timed_work_revision().unwrap();
    session
        .reset(&json!({"players": 2, "seed": 44, "clock_preset": "unlimited"}))
        .unwrap();
    assert!(session.human_turn());
    let before = session.game.save_json().unwrap();
    let space = session
        .game
        .legal_spaces()
        .into_iter()
        .find(|space| matches!(space, Space::DayLaborer | Space::Forest | Space::ClayPit))
        .unwrap();
    let mut request = json!({"space": space, "detail": "None", "work_revision": stale});
    assert_eq!(
        session
            .play_with_match_clock_at(&request, 62_000)
            .unwrap_err(),
        STALE_TIMED_WORK
    );
    assert_eq!(session.game.save_json().unwrap(), before);
    request.as_object_mut().unwrap().remove("work_revision");
    session.play_with_match_clock_at(&request, 62_000).unwrap();
}

#[test]
fn legal_manual_work_recovers_from_a_repeated_provisional_timeout_failure() {
    let mut session = timed_work_fixture();
    let revision = session.timed_work_revision().unwrap();
    let before_game = session.game.save_json().unwrap();
    let before_clock = serde_json::to_value(&session.clock).unwrap();
    let failing_auto = |_trial: &mut Session| Err("provisional move unavailable".into());
    for _ in 0..2 {
        assert_eq!(
            session
                .commit_expired_turn(61_001, failing_auto)
                .unwrap_err(),
            "provisional move unavailable"
        );
    }
    let mut request = json!({
        "space": "not_a_space",
        "detail": "None",
        "work_revision": revision,
    });
    assert!(session
        .play_with_match_clock_using(&request, 62_000, failing_auto)
        .is_err());
    assert_eq!(session.game.save_json().unwrap(), before_game);
    assert_eq!(serde_json::to_value(&session.clock).unwrap(), before_clock);
    request["space"] = json!(Space::DayLaborer);
    session
        .play_with_match_clock_using(&request, 62_000, failing_auto)
        .unwrap();
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert_eq!(
        session
            .clock
            .events
            .iter()
            .filter(|event| event.timed_out)
            .count(),
        1
    );
    assert!(!session.game.log.events.is_empty());
    assert_eq!(
        session
            .play_with_match_clock_using(&request, 62_000, failing_auto)
            .unwrap_err(),
        STALE_TIMED_WORK
    );
    assert_eq!(session.clock.players[0].timeouts, 1);
}

#[test]
fn d132_normal_web_final_harvest_keeps_owner_choice_and_d099() {
    use crate::card_events::d132_unused_space_exemption_scenario_tests::d132_web_final_worker;

    for (owner, d099, accept) in [
        (0, false, true),
        (0, true, true),
        (0, true, false),
        (2, false, false),
    ] {
        let (game, last) = d132_web_final_worker(owner, d099);
        let mut session = Session::new(game.config.clone()).unwrap();
        if owner != 0 {
            let mut probe = game.clone();
            assert!(matches!(
                probe.apply_with_decisions(last.clone()).unwrap(),
                Transition::Paused(_)
            ));
            let pending = probe.pending().unwrap();
            assert_eq!(pending.player, owner);
            assert!(pending.is_d132_exemption_offer());
        }
        session.game = game;
        assert!(session.game.will_harvest_after_work());
        assert!(session.try_cpu_candidate(&last));
        session
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
            panic!("normal manual breeding must follow feeding");
        };
        let preview = action.preview(&session.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&preview.players[0]);
        session.harvest(&json!({"breeding": breeding})).unwrap();

        if d099 {
            assert!(session.game.public.players[owner].supply.clay > 0);
        }
        let mut saw_d132 = false;
        let mut saw_d099 = false;
        for _ in 0..2 {
            let decision = session.view()["decision"].clone();
            if session.game.public.finished {
                break;
            }
            let id = decision["decision_id"].as_u64().unwrap();
            match decision["type"].as_str().unwrap() {
                "d132_exemption" => {
                    saw_d132 = true;
                    let saved = session.export_save().unwrap();
                    session.import_save(&saved).unwrap();
                    assert_eq!(session.view()["decision"], decision);
                    let site = decision["sites"][0].as_u64().unwrap();
                    let food = session.game.public.players[0].supply.food;
                    assert!(session
                        .resolve_decision(&json!({"decision_id": id, "sites": [site, site]}))
                        .is_err());
                    assert_eq!(session.export_save().unwrap(), saved);
                    let sites = if accept { vec![site] } else { vec![] };
                    session
                        .resolve_decision(&json!({"decision_id": id, "sites": sites}))
                        .unwrap();
                    assert_eq!(
                        session.game.public.players[0].supply.food,
                        food - u32::from(accept)
                    );
                }
                "final_harvest_bonus" => {
                    saw_d099 = true;
                    let clay = session.game.public.players[owner].supply.clay;
                    let saved = session.export_save().unwrap();
                    session.import_save(&saved).unwrap();
                    assert_eq!(session.view()["decision"], decision);
                    session
                        .resolve_decision(&json!({"decision_id": id, "count": 1}))
                        .unwrap();
                    assert_eq!(session.game.public.players[owner].supply.clay, clay - 1);
                }
                _ => panic!("unexpected final harvest decision: {decision}"),
            }
            if session.game.public.finished {
                break;
            }
        }
        assert_eq!(saw_d132, owner == 0);
        assert_eq!(saw_d099, d099);
        assert!(session.game.public.finished);
        assert_eq!(
            session.game.public.players[owner].unused_space_food_exemptions,
            u32::from(accept)
        );
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        assert_eq!(
            session.game.public.players[owner].unused_space_food_exemptions,
            u32::from(accept)
        );
        if !accept {
            continue;
        }
        let mut tampered = saved.clone();
        tampered["game"]["public"]["players"][0]["unused_space_food_exemptions"] = json!(0);
        assert!(session.import_save(&tampered).is_err());
        assert_eq!(session.export_save().unwrap(), saved);
    }
}

#[test]
fn b082_owner_choices_survive_ordinary_r4_web_breeding_and_replay() {
    use crate::card_events::b082_asset_value_scenario_tests::b082_before_r4_web_final_worker;

    let (game, last) = b082_before_r4_web_final_worker(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert_ne!(session.game.public.active_player, 0);
    assert!(session.try_cpu_candidate(&last));
    assert!(matches!(
        session.pending,
        Some(PendingHarvest::Feeding(HarvestWork::Ordinary(_)))
    ));
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
        panic!("normal manual breeding must follow feeding");
    };
    assert!(matches!(action, HarvestWork::Ordinary(_)));
    let preview = action.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&preview.players[0]);
    session.harvest(&json!({"breeding": breeding})).unwrap();

    let decision = &session.view()["decision"];
    assert_eq!(decision["type"], "asset_value_purchase");
    assert_eq!(decision["options"].as_array().unwrap().len(), 4);
    let id = decision["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let before = session.game.public.players[0].supply.clone();
    for (purchase, food) in [
        (Some(Good::Wood), 1),
        (Some(Good::Clay), 1),
        (Some(Good::Reed), 2),
        (Some(Good::Stone), 2),
        (None, 0),
    ] {
        let mut branch = session.clone();
        branch.import_save(&saved).unwrap();
        assert_eq!(&branch.view()["decision"], decision);
        assert!(branch
            .resolve_decision(&json!({"decision_id": id, "purchase": "food"}))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), saved);
        branch
            .resolve_decision(&json!({"decision_id": id, "purchase": purchase}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let mut expected = before.clone();
        expected.food -= food;
        match purchase {
            Some(Good::Wood) => expected.wood += 1,
            Some(Good::Clay) => expected.clay += 1,
            Some(Good::Reed) => expected.reed += 1,
            Some(Good::Stone) => expected.stone += 1,
            None => {}
            _ => unreachable!(),
        }
        assert_eq!(branch.game.public.players[0].supply, expected);
        let saved = branch.export_save().unwrap();
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
}

#[test]
fn b082_cpu_owner_declines_after_the_human_r4_final_worker() {
    use crate::card_events::b082_asset_value_scenario_tests::b082_before_r4_web_final_worker;

    let (game, last) = b082_before_r4_web_final_worker(1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.human_turn());
    assert!(session.game.will_harvest_after_work());
    session
        .play(&json!({"space": last.space, "detail": last.detail}))
        .unwrap();
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
        panic!("normal manual breeding must follow feeding");
    };
    assert!(matches!(action, HarvestWork::Ordinary(_)));
    let preview = action.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&preview.players[0]);
    let start = session.game.log.events.len();
    session.harvest(&json!({"breeding": breeding})).unwrap();
    assert_eq!(session.game.public.round, 5);
    assert!(session.view()["decision"].is_null());
    assert!(session.game.log.events[start..].iter().any(|event| {
        event.player == Some(1)
            && event.kind == "pending_resolution"
            && event
                .payload
                .pointer("/PendingResolution/resolution/payload/purchase")
                == Some(&Value::Null)
    }));
    let saved = session.export_save().unwrap();
    let mut restored = session.clone();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.game.public, session.game.public);
}

#[test]
fn recovered_final_worker_is_charged_once_through_manual_harvest() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

    let (mut session, mut input) = (100..116)
        .find_map(|seed| {
            let mut session = seeded_session(seed);
            for _ in 0..20 {
                if session.game.public.round > 4 || session.decision_pending() {
                    break;
                }
                assert!(session.human_turn());
                let space = session.game.legal_spaces()[0];
                let detail = SimpleDetails
                    .produce(&session.game.observation(0).unwrap(), space)
                    .unwrap()
                    .detail;
                let input = json!({"space": space, "detail": detail});
                if session.game.public.round == 4 && session.game.will_harvest_after_work() {
                    return Some((session, input));
                }
                session.play(&input).unwrap();
            }
            None
        })
        .expect("the human's worker must be the last placement before the R4 harvest");
    assert_eq!(session.game.public.active_player, 0);
    assert!(session.game.will_harvest_after_work());
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(1_000).unwrap();
    input["work_revision"] = json!(session.timed_work_revision().unwrap());
    session
        .play_with_match_clock_using(&input, 62_000, |_| Err("provisional failure".into()))
        .unwrap();
    assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
    assert!(
        session.clock.active_player.is_none(),
        "the staged turn is already paid"
    );
    assert_eq!(session.clock.events.len(), 1);
    assert_eq!(session.clock.players[0].timeouts, 1);
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    session.settle_match_clock().unwrap();
    assert!(session.clock.active_player.is_none());
    assert_eq!(session.clock.events.len(), 1);
    let Some(PendingHarvest::Breeding(action, feeding)) = &session.pending else {
        panic!("manual breeding must follow feeding");
    };
    let preview = action.preview(&session.game, Some(feeding)).unwrap();
    let choice = BreedingPlan::simple(&preview.players[0]);
    session.harvest(&json!({"breeding": choice})).unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(session.clock.events.len(), 1);
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert!(session.human_turn());
    assert_eq!(session.clock.active_player, Some(0));
}

#[test]
fn timeout_recovery_starts_a_new_clock_after_e003_reuses_the_placement_count() {
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

    fn place(game: &mut Game, space: Space) {
        let detail = SimpleDetails
            .produce(&game.observation(game.public.active_player).unwrap(), space)
            .unwrap()
            .detail;
        game.apply(Action { space, detail }).unwrap();
    }

    let flail = crate::cards::verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E003")
        .expect("printed E003 definition");
    let mut definitions = vec![flail];
    let mut hands = vec![vec!["E003".to_owned()], vec![]];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for (kind, count) in [
            (CardKind::Occupation, 7),
            (CardKind::MinorImprovement, if seat == 0 { 6 } else { 7 }),
        ] {
            for index in 0..count {
                let id = format!("CLOCK_E003_{seat}_{kind:?}_{index}");
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    let config = Config {
        players: 2,
        seed: 44,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    for space in [
        Space::Farmland,
        Space::Forest,
        Space::GrainSeeds,
        Space::ClayPit,
    ] {
        place(&mut game, space);
    }
    while !game.available_spaces().contains(&Space::GrainUtilization) {
        assert!(
            game.public.round < 4,
            "first-stage Grain Utilization must open"
        );
        for space in [
            Space::DayLaborer,
            Space::Forest,
            Space::ReedBank,
            Space::ClayPit,
        ] {
            place(&mut game, space);
        }
    }
    place(&mut game, Space::GrainUtilization);
    place(&mut game, Space::Forest);
    assert_eq!(game.public.active_player, 0);
    let round = game.public.round;
    let placed = game.public.workers_placed[0];
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(1_000).unwrap();
    let expired_work = session.expired_work_charge_id();
    let request = json!({
        "space": Space::MeetingPlace,
        "detail": {"PlayMinor":{"card_id":"E003"}},
        "work_revision": session.timed_work_revision().unwrap(),
    });
    session
        .play_with_match_clock_using(&request, 62_000, |_| Err("provisional failure".into()))
        .unwrap();
    assert_eq!(session.game.public.round, round);
    assert_eq!(session.game.public.workers_placed[0], placed);
    assert!(!session.game.public.used_by_player[0].contains(&Space::GrainUtilization));
    assert!(session.human_turn());
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert_eq!(session.clock.events.len(), 1);
    assert_eq!(
        session.clock.events[0].client_turn_id.as_deref(),
        Some(expired_work.as_str())
    );
    assert_ne!(session.expired_work_charge_id(), expired_work);
    assert_eq!(session.clock.active_player, Some(0));
    assert_eq!(
        session
            .play_with_match_clock_using(&request, 62_000, |_| Ok(()))
            .unwrap_err(),
        STALE_TIMED_WORK
    );
}

#[test]
fn timed_save_restores_clock_without_charging_downtime() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let mut session = seeded_session(45);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock().unwrap();
    assert_eq!(session.clock.active_player, Some(0));
    let save = session.export_save().unwrap();
    // The saved clock is a paused snapshot; the live segment is banked.
    assert_eq!(save["clock"]["paused"], json!(true));
    let remaining = save["clock"]["players"][0]["remaining_ms"]
        .as_u64()
        .unwrap();
    let saved_mode = save["clock"]["mode"].clone();
    let mut restored = seeded_session(46);
    restored.import_save(&json!({ "save": save })).unwrap();
    assert_eq!(restored.clock.players[0].remaining_ms, remaining);
    assert_eq!(restored.clock.players[0].timeouts, 0);
    assert_eq!(
        serde_json::to_value(restored.clock.mode).unwrap(),
        saved_mode
    );
    // Restore resumes the clock instead of leaving it paused forever,
    // and the downtime between save and load is not charged.
    assert!(!restored.clock.paused);
    assert_eq!(
        restored.clock.turn_started_ms,
        Some(restored.clock.last_timestamp_ms)
    );
    // A re-exported timed save still carries the clock.
    let resaved = restored.export_save().unwrap();
    assert_eq!(resaved["clock"]["paused"], json!(true));
}

#[test]
fn unlimited_match_exposes_no_clock_key() {
    let session = seeded_session(47);
    assert!(session.view().get("clock").is_none());
    let save = session.export_save().unwrap();
    assert!(save.get("clock").is_none());
    let mut restored = seeded_session(48);
    restored.import_save(&json!({ "save": save })).unwrap();
    assert!(restored.view().get("clock").is_none());
}

#[test]
fn an_expired_turn_with_a_pending_decision_is_not_auto_played() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let mut session = a149_web_session();
    session
        .play(&json!({"space":"traveling_players","detail":"None"}))
        .expect("human uses Traveling Players");
    assert!(session.game.has_pending());
    // Swap in a timed clock whose bank runs out immediately.
    session.clock = GameClock::new(
        4,
        ClockMode::FischerIncrement {
            initial_ms: 1_000,
            increment_ms: 0,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(0).unwrap();
    let hash_before = session.game.state_hash();
    session.enforce_match_clock_at(10_000).unwrap();
    // The choice cannot be played on the player's behalf, so the turn
    // stays overdue and nothing is committed.
    assert!(session.game.has_pending());
    assert_eq!(session.game.state_hash(), hash_before);
    assert_eq!(session.clock.players[0].timeouts, 0);
    assert!(session.clock.events.is_empty());
}

#[test]
fn reset_parses_clock_presets() {
    use crate::game_clock::ClockMode;
    let mut session = seeded_session(49);
    session
        .reset(&json!({"players": 2, "clock_preset": "fast"}))
        .unwrap();
    assert!(matches!(
        session.clock.mode,
        ClockMode::FischerIncrement {
            initial_ms: 300_000,
            ..
        }
    ));
    // An empty string behaves like an absent key (unlimited).
    session
        .reset(&json!({"players": 2, "clock_preset": ""}))
        .unwrap();
    assert!(matches!(session.clock.mode, ClockMode::Unlimited));
    session.reset(&json!({"players": 2})).unwrap();
    assert!(matches!(session.clock.mode, ClockMode::Unlimited));
    assert!(session
        .reset(&json!({"players": 2, "clock_preset": "bogus"}))
        .is_err());
}

#[test]
fn forfeit_timeout_is_recorded_exactly_once() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let mut session = seeded_session(50);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 1_000,
            increment_ms: 0,
            max_ms: None,
        },
        TimeoutPolicy::Forfeit,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(0).unwrap();
    session.enforce_match_clock_at(5_000).unwrap();
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert!(session.clock.players[0].expired);
    // Repeated requests must not re-commit the expired turn.
    session.settle_match_clock_at(6_000).unwrap();
    session.enforce_match_clock_at(7_000).unwrap();
    session.settle_match_clock_at(8_000).unwrap();
    session.enforce_match_clock_at(9_000).unwrap();
    assert_eq!(session.clock.players[0].timeouts, 1);
}

#[test]
fn cpu_thinking_time_is_not_charged_to_the_human() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let mut session = seeded_session(42);
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    if session.game.public.active_player != 0 {
        session.advance_cpu().unwrap();
    }
    session.settle_match_clock().unwrap();
    let before = session.clock.players[0].remaining_ms;
    let space = session.game.legal_spaces()[0];
    play_simple(&mut session, space);
    let after = session.clock.players[0].remaining_ms;
    // The human's own think time in a test is milliseconds; the CPU move
    // that follows it must not drain the human clock on top of that.
    assert!(
        after + 5_000 >= before,
        "CPU thinking time was charged to the human: before={before} after={after}"
    );
}

#[test]
fn a_save_with_a_tampered_clock_is_rejected() {
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};
    let timed = |players| {
        GameClock::new(
            players,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 10_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .unwrap()
    };
    let mut session = seeded_session(51);
    session.clock = timed(2);
    session.settle_match_clock_at(0).unwrap();
    let save = session.export_save().unwrap();

    // Empty player list must not reach the clock arithmetic.
    let mut empty_players = save.clone();
    empty_players["clock"]["players"] = json!([]);
    let mut target = seeded_session(52);
    let hash_before = target.game.state_hash();
    assert!(target
        .import_save(&json!({ "save": empty_players }))
        .is_err());
    assert_eq!(target.game.state_hash(), hash_before);

    // A clock for a different player count must not be accepted either.
    let mut wrong_count = save.clone();
    wrong_count["clock"] = serde_json::to_value(timed(4)).unwrap();
    let mut target = seeded_session(53);
    let hash_before = target.game.state_hash();
    assert!(target.import_save(&json!({ "save": wrong_count })).is_err());
    assert_eq!(target.game.state_hash(), hash_before);
}

#[test]
fn a_saved_match_restores_into_a_fresh_session() {
    let mut session = seeded_session(42);
    play_turns(&mut session, 12);
    assert!(!session.game.public.finished, "the test saves mid-game");
    let save = session.export_save().unwrap();
    let hash = session.game.state_hash();
    let view = session.view();

    // A new process starts from `Session::new`; nothing of the old session
    // is reused, so the restore must carry every part of the state.
    let mut restarted = seeded_session(7);
    restarted.import_save(&json!({ "save": save })).unwrap();
    assert_eq!(restarted.game.state_hash(), hash);
    assert_eq!(restarted.view(), view);
    assert_eq!(restarted.game.public.round, session.game.public.round);
    assert_eq!(restarted.game.cards.hands[0], session.game.cards.hands[0]);
    assert_eq!(
        restarted.game.public.players[0].supply,
        session.game.public.players[0].supply
    );
    restarted.game.validate().unwrap();
}

#[test]
fn a_save_posted_verbatim_keeps_the_64_bit_seeds() {
    // The browser posts the file text unchanged. Parsing it into JavaScript
    // numbers first would round `round_seed`/`action_seed` (they exceed
    // 2^53), and the engine would then reject the file as an initial-state
    // mismatch. This test pins the server-side contract.
    let mut session = seeded_session(42);
    play_turns(&mut session, 6);
    let save = session.export_save().unwrap();
    let text = serde_json::to_string(&save).unwrap();
    let round_seed = save["game"]["log"]["round_seed"].as_u64().unwrap();
    assert!(
        round_seed > (1u64 << 53),
        "the seed must exceed 2^53: {round_seed}"
    );

    let posted: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        posted["game"]["log"]["round_seed"].as_u64(),
        Some(round_seed)
    );

    let hash = session.game.state_hash();
    let mut restarted = seeded_session(3);
    // Top-level save object, not `{"save": ...}`.
    restarted.import_save(&posted).unwrap();
    assert_eq!(restarted.game.state_hash(), hash);
    assert_eq!(restarted.game.log.round_seed, session.game.log.round_seed);
    assert_eq!(restarted.game.log.action_seed, session.game.log.action_seed);
}

#[test]
fn a_restored_match_finishes_and_replays() {
    let mut session = seeded_session(43);
    play_turns(&mut session, 20);
    let save = session.export_save().unwrap();
    let mut restarted = seeded_session(1);
    restarted.import_save(&json!({ "save": save })).unwrap();
    for _ in 0..400 {
        if restarted.game.public.finished {
            break;
        }
        play_turns(&mut restarted, 1);
    }
    assert!(
        restarted.game.public.finished,
        "the restored match must finish"
    );
    let replay = Game::replay_with_cards(
        restarted.game.config.clone(),
        (*restarted.game.card_set).clone(),
        &restarted.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), restarted.game.state_hash());
}

/// Play one decision without resolving a queued harvest, so a test can
/// observe the pending state itself.
fn play_one_step(session: &mut Session) -> bool {
    if session.pending.is_some() {
        return true;
    }
    if session.game.public.finished {
        return false;
    }
    if session.game.public.active_player != 0 {
        session.advance_cpu().unwrap();
        return session.pending.is_some();
    }
    let space = session.game.legal_spaces()[0];
    let detail = SimpleDetails
        .produce(&session.game.observation(0).unwrap(), space)
        .expect("test policy detail")
        .detail;
    session
        .play(&json!({"space": space, "detail": detail}))
        .unwrap();
    session.pending.is_some()
}

#[test]
fn a_save_is_refused_while_a_harvest_decision_is_pending() {
    let mut session = seeded_session(44);
    for _ in 0..400 {
        if play_one_step(&mut session) {
            break;
        }
    }
    assert!(session.pending.is_some(), "a harvest must be pending");
    let error = session.export_save().unwrap_err();
    assert!(error.contains("収穫"), "unexpected error: {error}");
}

#[test]
fn a_save_is_refused_while_a_draft_is_in_progress() {
    let mut session = seeded_session(45);
    session
        .start_draft(&json!({
            "mode": "draft_7_7",
            "players": 2,
            "seed": 5,
            "direction_occupation": "right",
            "direction_minor": "right",
            "occupation_phase_first": true,
            "pool": "test_fixture",
            "draft_ai": "random"
        }))
        .unwrap();
    let error = session.export_save().unwrap_err();
    assert!(error.contains("ドラフト"), "unexpected error: {error}");
}

#[test]
fn a_draft_in_progress_still_cannot_be_saved() {
    let mut session = seeded_session(55);
    session
        .start_draft(&json!({
            "mode":"draft_7_7", "players":2, "seed":606,
            "direction_occupation":"right", "direction_minor":"right",
            "occupation_phase_first":true
        }))
        .unwrap();
    let error = session.export_save().unwrap_err();
    assert!(error.contains("ドラフト"), "unexpected error: {error}");
    // A completed draft whose game has not started is not a game save either.
    drive_draft_to_completion(&mut session);
    let error = session.export_save().unwrap_err();
    assert!(error.contains("ドラフト"), "unexpected error: {error}");
}

fn hidden_info_markers() -> Vec<String> {
    vec![
        "\"seed\"".to_string(),
        "\"packets\"".to_string(),
        "\"discarded\"".to_string(),
        "\"commitments\"".to_string(),
        "\"kind_of\"".to_string(),
        "\"draft_ai\"".to_string(),
    ]
}

#[test]
fn a_new_draft_game_uses_a_fresh_clock_even_with_the_same_deal() {
    use crate::game_clock::ClockMode;

    let mut session = timed_work_fixture();
    let draft = json!({
        "mode": "deal_7",
        "players": 2,
        "seed": 606,
        "direction_occupation": "right",
        "direction_minor": "right",
        "pool": "test_fixture",
    });
    let start = json!({"seed": 72, "clock_preset": "fast"});
    session.start_draft(&draft).unwrap();
    drive_draft_to_completion(&mut session);
    session.start_draft_game(&start).unwrap();
    assert!(session.human_turn());
    let same_deal = session.game.log.initial_hands.clone();
    let same_game = session.game.log.initial_state_hash.clone();
    let old_revision = session.timed_work_revision().unwrap();
    let started = session.clock.turn_started_ms.unwrap();
    session
        .commit_expired_work_clock(started + 300_001)
        .unwrap();
    assert_eq!(session.clock.players[0].timeouts, 1);

    session.start_draft(&draft).unwrap();
    drive_draft_to_completion(&mut session);
    session.start_draft_game(&start).unwrap();
    assert_eq!(session.game.log.initial_hands, same_deal);
    assert_eq!(session.game.log.initial_state_hash, same_game);
    assert_ne!(
        session.timed_work_revision().as_deref(),
        Some(old_revision.as_str())
    );
    assert_eq!(session.clock.players[0].timeouts, 0);
    assert!(session.clock.events.is_empty());
    assert_eq!(session.clock.players[0].remaining_ms, 300_000);
    assert_eq!(session.clock.active_player, Some(0));

    let mut four_players = draft;
    four_players["players"] = json!(4);
    session.start_draft(&four_players).unwrap();
    drive_draft_to_completion(&mut session);
    assert!(session
        .start_draft_game(&json!({"clock_preset":"invalid"}))
        .is_err());
    session.start_draft_game(&start).unwrap();
    assert_eq!(session.game.public.players.len(), 4);
    assert_eq!(session.clock.players.len(), 4);
    assert!(session.clock.events.is_empty());
    let before = session.game.state_hash();
    let draft_view = session.draft_view().unwrap();
    let save = session.export_save().unwrap();
    let mut restored = seeded_session(80);
    restored.import_save(&save).unwrap();
    assert_eq!(restored.game.state_hash(), before);
    assert_eq!(restored.clock.players.len(), 4);
    assert_eq!(restored.clock.mode, session.clock.mode);
    assert_eq!(restored.draft_view().unwrap(), draft_view);

    restored.start_draft(&four_players).unwrap();
    drive_draft_to_completion(&mut restored);
    restored.start_draft_game(&json!({"seed": 72})).unwrap();
    assert_eq!(restored.clock.mode, ClockMode::Unlimited);
    assert!(restored.timed_work_revision().is_none());
    assert!(restored.clock.events.is_empty());
}

#[test]
fn a_draft_game_save_restores_observation_history_and_replays() {
    let mut session = seeded_session(55);
    session
        .start_draft(&json!({
            "mode":"draft_7_7", "players":2, "seed":606,
            "direction_occupation":"right", "direction_minor":"right",
            "occupation_phase_first":true
        }))
        .unwrap();
    drive_draft_to_completion(&mut session);
    session.start_draft_game(&json!({})).unwrap();
    play_turns(&mut session, 6);

    let before = session.draft_view().unwrap();
    assert!(before["history"]
        .as_array()
        .is_some_and(|history| !history.is_empty()));
    let before_view = serde_json::to_string(&before).unwrap();
    for marker in hidden_info_markers() {
        assert!(
            !before_view.contains(&marker),
            "observation leaks hidden key {marker}: {before_view}"
        );
    }
    let hash = session.game.state_hash();

    let save = session.export_save().unwrap();
    assert!(save.get("draft").is_some(), "draft sidecar must be saved");

    // A fresh process must restore the game and the observation history.
    let mut restored = seeded_session(9);
    restored
        .import_save(&json!({ "save": save.clone() }))
        .unwrap();
    assert_eq!(restored.game.state_hash(), hash);
    assert_eq!(restored.draft_view().unwrap(), before);
    let restored_view = serde_json::to_string(&restored.draft_view().unwrap()).unwrap();
    for marker in hidden_info_markers() {
        assert!(
            !restored_view.contains(&marker),
            "restored observation leaks hidden key {marker}: {restored_view}"
        );
    }
    // The opponent's full final hand must not appear in the viewer's observation.
    let opponent_hand = &restored.game.cards.hands[1];
    let opponent_hand_json = serde_json::to_string(opponent_hand).unwrap();
    assert!(!restored_view.contains(&opponent_hand_json));

    // Replay from the recorded setup reproduces the restored state exactly.
    let replay = crate::model::Game::replay_with_setup_and_start_player(
        restored.game.config.clone(),
        (*restored.game.card_set).clone(),
        restored.game.log.initial_hands.clone(),
        restored.game.log.initial_start_player_override,
        &restored.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), hash);

    // A tampered draft sidecar is rejected and leaves the running session alone.
    let mut tampered = save.clone();
    tampered["draft"]["state"]["seed"] = json!(123456u64);
    let err = seeded_session(9)
        .import_save(&json!({ "save": tampered }))
        .unwrap_err();
    assert!(err.contains("ドラフト"), "unexpected error: {err}");
}

#[test]
fn save_upload_limit_is_specific_to_the_load_endpoint() {
    assert_eq!(request_body_limit("/api/load"), MAX_LOAD_BODY);
    assert_eq!(request_body_limit("/api/save"), MAX_BODY);
    assert_eq!(request_body_limit("/api/play"), MAX_BODY);
}

#[test]
fn four_player_endgame_save_fits_the_bounded_load_limit() {
    let mut session = Session::new(Config {
        players: 4,
        seed: 66,
        additional_action_space_enabled: false,
    })
    .unwrap();
    for _ in 0..1500 {
        if session.game.public.finished {
            break;
        }
        play_turns(&mut session, 1);
    }
    assert!(
        session.game.public.finished,
        "four player match did not finish"
    );
    let save = session.export_save().unwrap();
    let text = serde_json::to_string_pretty(&save).unwrap();
    assert!(
        text.len() <= request_body_limit("/api/load"),
        "four-player endgame save is {} bytes",
        text.len()
    );
    let mut reloaded = seeded_session(9);
    reloaded.import_save(&save).unwrap();
    assert_eq!(reloaded.game.state_hash(), session.game.state_hash());
}

#[test]
fn a_corrupted_save_is_rejected_without_touching_the_session() {
    let mut session = seeded_session(46);
    play_turns(&mut session, 8);
    let hash = session.game.state_hash();
    for broken in [
        json!({"save": "not an object"}),
        json!({"save": {}}),
        json!({"save": {"format": "other", "schema_version": 1}}),
        json!({"save": {"format": "agricola-web-save", "schema_version": 99}}),
        json!({"save": {"format": "agricola-web-save", "schema_version": 1}}),
        json!({}),
    ] {
        assert!(session.import_save(&broken).is_err(), "{broken}");
        assert_eq!(session.game.state_hash(), hash, "{broken}");
    }
}

#[test]
fn a_tampered_save_is_rejected_by_the_engine_validation() {
    let mut session = seeded_session(47);
    play_turns(&mut session, 10);
    let save = session.export_save().unwrap();
    let mut tampered = save.clone();
    // Give the human free food without any logged action: the event chain
    // no longer reproduces the stored state.
    let food = tampered["game"]["public"]["players"][0]["supply"]["food"]
        .as_i64()
        .unwrap_or(0);
    tampered["game"]["public"]["players"][0]["supply"]["food"] = json!(food + 5);
    let hash = session.game.state_hash();
    let error = session.import_save(&json!({"save": tampered})).unwrap_err();
    assert!(
        error.contains("保存データが不正") || error.contains("replay"),
        "unexpected error: {error}"
    );
    assert_eq!(
        session.game.state_hash(),
        hash,
        "a rejected save changes nothing"
    );
}

#[test]
fn a023_web_offer_includes_major_and_minor_choices_and_maps_the_minor_index() {
    use std::collections::BTreeMap;

    let cost = BTreeMap::from([(crate::model::Good::Stone, 1)]);
    let offer = ConstructionOffer::StoneCompany {
        majors: vec![crate::pending::ImprovementOption {
            index: 0,
            improvement_id: "Well".to_owned(),
            cost: cost.clone(),
            costs_stone: true,
        }],
        minors: vec![crate::pending::MinorImprovementOption {
            card_id: "A023_TEST_STONE_MINOR".to_owned(),
            cost,
        }],
    };
    let decision = offer.decision(23);
    assert_eq!(decision["type"], "a023_improvement_action");
    assert_eq!(decision["options"].as_array().unwrap().len(), 2);
    assert_eq!(decision["options"][0]["kind"], "major");
    assert_eq!(decision["options"][1]["kind"], "minor");
    assert_eq!(
        offer.resolve(
            &json!({"decision_id":23,"kind":"minor","id":"A023_TEST_STONE_MINOR"}),
            23,
        ),
        Ok(PendingResolution::ImprovementAction {
            improvement_index: 1
        })
    );
    assert!(offer
        .resolve(
            &json!({"decision_id":23,"kind":"minor","id":"NOT_OFFERED"}),
            23,
        )
        .is_err());
}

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
fn a_save_name_is_a_safe_file_name() {
    let session = seeded_session(48);
    let name = session.save_name();
    assert!(name.starts_with("agricola-2p-seed48-round1"), "{name}");
    assert!(!name.contains('/') && !name.contains('\\'), "{name}");
}

#[test]
fn d130_web_last_worker_and_manual_harvest() {
    for (round, owner, build) in [(1, 0, false), (1, 1, true), (4, 0, true), (4, 1, true)] {
        let config = Config {
            players: 3,
            seed: 3727,
            ..Config::default()
        };
        let mut session = Session::new(config.clone()).unwrap();
        let game = &mut session.game;
        *game = Game::with_cards(config, crate::cards::card_set_for_game(3, true)).unwrap();
        let action = |space| Action {
            space,
            detail: Detail::None,
        };
        for r in 1..=round {
            for space in [
                Space::Forest,
                Space::ReedBank,
                Space::Fishing,
                Space::ClayPit,
                Space::GrainSeeds,
            ] {
                game.apply(action(space)).unwrap();
            }
            if r < round {
                game.apply(action(Space::DayLaborer)).unwrap();
            }
        }
        assert!(crate::returning_home::may_open_pre_harvest_offer(game));
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D130");
        }
        game.cards.undealt.retain(|id| id != "D130");
        let player = &mut game.public.players[owner];
        player.played_cards.push("D130".into());
        player.supply.wood = 5;
        player.supply.reed = 2;
        let last = action(Space::DayLaborer);
        if round == 4 {
            session.queue_harvest(HarvestWork::Ordinary(last)).unwrap();
        } else {
            game.apply_web_round_boundary(last, &SimpleHarvestDetails)
                .unwrap();
        }
        if owner == 0 {
            let offer = &session.view()["decision"];
            assert_eq!(offer["source_card"], "D130");
            let sites = if build {
                offer["default_sites"].clone()
            } else {
                json!([])
            };
            session
                .resolve_decision(&json!({"decision_id":offer["decision_id"], "sites":sites}))
                .unwrap();
        } else {
            session.advance_cpu().unwrap();
        }
        assert_eq!(
            session.game.public.players[owner].rooms(),
            if build { 3 } else { 2 }
        );
        if round == 4 {
            assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
        } else {
            assert_eq!(session.game.public.round, 2);
        }
    }
}

#[test]
fn c098_disappearing_after_actual_e112_retention_keeps_manual_feeding_and_replay() {
    c098_disappearing_after_retention_at_round(4);
}

#[test]
fn c098_disappearing_after_actual_e112_retention_in_final_harvest() {
    c098_disappearing_after_retention_at_round(14);
}

fn c098_disappearing_after_retention_at_round(target_round: u8) {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard, Tile};
    let set = card_set_for_game(2, true);
    let mut hands = vec![
        vec![
            "E112".to_owned(),
            "D126".to_owned(),
            "C098".to_owned(),
            "D056".to_owned(),
        ],
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !matches!(card.id.as_str(), "E112" | "D126" | "C098" | "D056")
        });
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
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
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::GrainUtilization)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|c| *c == RoundCard::GrainUtilization))
            .then_some(game)
        })
        .unwrap();
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E112".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "D126".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D056".into(),
            },
        ),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    while game.public.round < target_round {
        let round = game.public.round;
        let last = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        if [4, 7, 9, 11, 13].contains(&round) {
            let mut plans = vec![FeedingPlan::default(); 2];
            plans[0].e112_leave_crop_fields = vec![cell];
            game.apply_with_plans(last, Some(plans), None, &SimpleHarvestDetails)
                .unwrap();
            assert!(!game.has_pending());
        } else {
            game.apply(last).unwrap();
        }
        assert_eq!(game.public.round, round + 1);
        for space in [Space::DayLaborer, Space::ClayPit, Space::Fishing] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 1);
    }
    assert_eq!(game.public.round, target_round);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0].supply.food >= 1);
    let before = game.public.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Forest,
        detail: Detail::None
    }));
    session.bind_stage_id();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "C098");
    assert_eq!(offer["e112_fields"], json!([cell]));
    let id = offer["decision_id"].as_u64().unwrap();
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"cube_cutter":true,"decision_id":id,"confirmed":confirmed,
            "e112_leave_crop_fields":[cell]}),
            )
            .unwrap();
        assert_eq!(branch.game.public, before);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        assert!(branch.view()["decision"].is_null());
        assert!(branch.view()["harvest"]["e112_fields"].is_null());
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual frozen feeding")
        };
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(preview.players[0].supply.wood, 0);
        assert_eq!(
            preview.players[0].farm[cell].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert!(branch
            .resolve_decision(&json!({"cube_cutter":true,"decision_id":id,"confirmed":true}))
            .is_err());
        assert!(branch.harvest(&json!({"feeding":FeedingPlan {e112_leave_crop_fields:vec![cell+1],..Default::default()}})).is_err());
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual frozen breeding")
        };
        assert_eq!(feeding[0].e112_leave_crop_fields, vec![cell]);
        let preview = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&preview.players[0])}))
            .unwrap();
        assert_eq!(
            branch.game.public.round,
            if target_round == 14 { 14 } else { 5 }
        );
        assert_eq!(branch.game.public.finished, target_round == 14);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.bonus_points, before.players[0].bonus_points);
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(
            owner.farm[cell].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            crate::card_stack::get_stack(&branch.game.public.card_stacks, 0, "D126")
                .unwrap()
                .len(),
            7
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn c098_quotes_e112_learned_on_final_human_work() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard, Tile};
    let set = card_set_for_game(2, true);
    let mut hands = vec![
        vec![
            "E112".to_owned(),
            "D126".to_owned(),
            "C098".to_owned(),
            "D056".to_owned(),
        ],
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !matches!(card.id.as_str(), "E112" | "D126" | "C098" | "D056")
        });
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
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
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::GrainUtilization)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|c| *c == RoundCard::GrainUtilization))
            .then_some(game)
        })
        .unwrap();
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "D126".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D056".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E112"));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .stage_human_work(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "E112".into() },
        }))
        .unwrap();
    session.bind_stage_id();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "C098");
    assert_eq!(offer["e112_fields"], json!([cell]));
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({
            "cube_cutter":true, "decision_id":id, "confirmed":true,
            "e112_leave_crop_fields":[cell],
        }))
        .unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual frozen breeding")
    };
    let preview = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&preview.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E112"));
    assert_eq!(
        session.game.public.players[0].farm[cell].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

fn e134_real_r7_returning_home_session(c098: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let mut set = card_set_for_game(4, true);
    set.definitions.sort_by_key(|card| {
        !matches!(card.id.as_str(), "E134" | "A152") && (!c098 || card.id != "C098")
    });
    let mut hands = vec![Vec::new(); 4];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 3735,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])
        .into_iter()
        .find(|cell| ![9, 10, 11].contains(cell))
        .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail })
            .unwrap_or_else(|e| panic!("round {} seat {seat} {space:?}: {e}", g.public.round));
    };
    for card in ["E134", "A152"] {
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: card.into(),
            },
        );
        for (seat, space) in [Space::Fishing, Space::ClayPit, Space::ReedBank]
            .into_iter()
            .enumerate()
        {
            work(&mut game, seat + 1, space, Detail::None);
        }
        work(&mut game, 0, Space::Forest, Detail::None);
        for (seat, space) in [Space::DayLaborer, Space::Copse, Space::Grove]
            .into_iter()
            .enumerate()
        {
            work(&mut game, seat + 1, space, Detail::None);
        }
    }
    assert_eq!(game.public.round, 3);
    work(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![9, 10, 11],
        },
    );
    for (seat, space) in [
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::TravelingPlayers,
        Space::ReedBank,
        Space::Copse,
        Space::Grove,
    ]
    .into_iter()
    .enumerate()
    {
        work(&mut game, (seat + 1) % 4, space, Detail::None);
    }
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell: field });
    for (seat, space) in [
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::DayLaborer,
        Space::ReedBank,
        Space::Copse,
        Space::Grove,
    ]
    .into_iter()
    .enumerate()
    {
        work(&mut game, (seat + 1) % 4, space, Detail::None);
    }
    assert_eq!(game.public.round, 5);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    placement.to_stables = vec![9, 10];
    work(&mut game, 0, Space::SheepMarket, Detail::Animals(placement));
    for (seat, space) in [Space::Fishing, Space::Forest, Space::ClayPit]
        .into_iter()
        .enumerate()
    {
        work(&mut game, seat + 1, space, Detail::None);
    }
    work(&mut game, 0, Space::GrainSeeds, Detail::None);
    for (seat, space) in [Space::ReedBank, Space::Copse, Space::Grove]
        .into_iter()
        .enumerate()
    {
        work(&mut game, seat + 1, space, Detail::None);
    }
    for round in [6, 7] {
        assert_eq!(game.public.round, round);
        for (seat, space) in [
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::ResourceMarket,
            Space::Fishing,
            Space::ReedBank,
            Space::Copse,
        ]
        .into_iter()
        .enumerate()
        {
            if round == 6 && seat == 0 {
                assert!(game.public.players[0].supply.grain >= 1);
                work(
                    &mut game,
                    0,
                    Space::GrainUtilization,
                    Detail::Sow {
                        plantings: vec![Plant {
                            cell: field,
                            crop: crate::model::Crop::Grain,
                            extra: false,
                        }],
                        bake: 0,
                    },
                );
            } else if c098 && round == 6 && seat == 4 {
                assert!(game.public.players[0].supply.food >= 1);
                work(
                    &mut game,
                    0,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "C098".into(),
                    },
                );
            } else {
                work(&mut game, seat % 4, space, Detail::None);
            }
        }
        if round == 6 {
            work(&mut game, 3, Space::Grove, Detail::None);
        }
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Grove,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "night_school");
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"occupation":null}))
        .unwrap();
    session
}

#[test]
fn e134_direct_returning_home_harvest_preserves_owner_crop_or_newborn_selection() {
    use crate::breeding::{BirthChoice, BirthDestination};
    let session = e134_real_r7_returning_home_session(false);
    assert_eq!(
        session.view()["harvest"]["e134_crop_options"],
        json!([Good::Grain])
    );
    let birth = |destination| BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination,
        }],
        before_birth: None,
        e090_plows: 0,
    };
    for crop in [None, Some(Good::Grain)] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({"feeding":FeedingPlan {e134_store_crop:crop,..Default::default()}}))
            .unwrap();
        let view = branch.view()["harvest"].clone();
        if crop.is_none() {
            assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
        } else {
            assert!(view["e134_newborn_options"].is_null());
            assert!(branch.harvest(&json!({"breeding":birth(BirthDestination::Stable(11)),"e134_store_newborn":Animal::Sheep})).is_err());
        }
        let selected = crop.is_none().then_some(Animal::Sheep);
        branch.harvest(&json!({"breeding":birth(BirthDestination::Stable(11)),"e134_store_newborn":selected})).unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(
            branch.game.public.players[0].farm[11].stable_animal,
            crop.map(|_| Animal::Sheep)
        );
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .unwrap()
                .stack
                .len(),
            1
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_returning_home_c098_replan_retains_late_birth_choice() {
    use crate::breeding::{BirthChoice, BirthDestination};
    let mut session = e134_real_r7_returning_home_session(true);
    session.bind_stage_id();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "C098");
    let id = offer["decision_id"].as_u64().unwrap();
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"cube_cutter":true,"decision_id":id,"confirmed":confirmed}))
            .unwrap();
        let feeding_id = branch.view()["harvest"]["decision_id"].as_u64().unwrap();
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feeding_id,"feeding":FeedingPlan::default()})).unwrap();
        let view = branch.view()["harvest"].clone();
        assert_eq!(view["phase"], "breeding");
        assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
        let id = view["decision_id"].as_u64().unwrap();
        let birth = |destination| BreedingPlan {
            births: vec![BirthChoice {
                species: Animal::Sheep,
                destination,
            }],
            before_birth: None,
            e090_plows: 0,
        };
        assert!(branch
            .harvest(&json!({
                "cube_cutter":true,"decision_id":id,"breeding":birth(BirthDestination::Discard),
                "e134_store_newborn":Animal::Sheep
            }))
            .is_err());
        branch
            .harvest(&json!({
                "cube_cutter":true,"decision_id":id,"breeding":birth(BirthDestination::Stable(11)),
                "e134_store_newborn":Animal::Sheep
            }))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(branch.game.public.players[0].farm[11].stable_animal, None);
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .unwrap()
                .stack
                .len(),
            1
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r9_farmland_sequence_preserves_crop_storage_choice() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(2, true);
    let featured = ["E134", "B019", "C020"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
            players: 2,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for round in 1..=8 {
        let (first, detail) = match round {
            1 => (Space::Forest, Detail::None),
            2 => (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B019".into(),
                },
            ),
            3 => (Space::GrainSeeds, Detail::None),
            4 => (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: field,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            _ => (Space::Forest, Detail::None),
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let (second, detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E134".into(),
                },
            ),
            2 => (Space::Farmland, Detail::Plow { cell: field }),
            _ => (Space::DayLaborer, Detail::None),
        };
        work(&mut game, 0, second, detail);
        work(
            &mut game,
            1,
            if round == 8 {
                Space::MeetingPlace
            } else {
                Space::ReedBank
            },
            Detail::None,
        );
    }
    assert_eq!(game.public.round, 9);
    assert!(matches!(
        game.public.players[0].farm[field].tile,
        crate::model::Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        }
    ));
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C020".into(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Farmland,"detail":Detail::Plow {cell:base_cell}}))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "farmland_trigger_order");
    assert_eq!(order["cards"].as_array().unwrap().len(), 2);
    session
        .resolve_decision(&json!({"decision_id":order["decision_id"],"order":[0,1]}))
        .unwrap();
    for _ in 0..2 {
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "farmland_plow");
        session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"cell":null}))
            .unwrap();
    }
    assert!(matches!(
        &session.pending,
        Some(PendingHarvest::Feeding(
            HarvestWork::PostWorkSequence { .. }
        ))
    ));
    assert_eq!(
        session.view()["harvest"]["e134_crop_options"],
        json!([Good::Grain])
    );
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let projected = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 10);
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .map_or(0, |s| s.stack.len()),
            usize::from(accepted)
        );
        assert!(matches!(
            branch.game.public.players[0].farm[base_cell].tile,
            crate::model::Tile::Field { .. }
        ));
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r4_single_b019_plow_preserves_harvest_crop_choice() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard};
    let set = card_set_for_game(2, true);
    let featured = ["E134", "B019"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::GrainUtilization)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|card| *card == RoundCard::GrainUtilization))
            .then_some(game)
        })
        .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B019".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::MeetingPlace, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Farmland,"detail":Detail::Plow {cell:base_cell}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "additional_plow");
    assert_eq!(offer["source_card"], "B019");
    let extra = offer["valid_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for plow in [false, true] {
        let mut prepared = session.clone();
        prepared.resolve_decision(&json!({"paid_plow":true,"decision_id":offer["decision_id"],"cell":plow.then_some(extra)})).unwrap();
        assert!(matches!(
            &prepared.pending,
            Some(PendingHarvest::Feeding(HarvestWork::PaidPlow {
                source: OwnerPlowSource::MoldboardPlow,
                ..
            }))
        ));
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert_eq!(
                matches!(
                    branch.game.public.players[0].farm[extra].tile,
                    crate::model::Tile::Field { .. }
                ),
                plow
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r9_single_c020_plow_preserves_harvest_crop_choice() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(2, true);
    let featured = ["E134", "C020"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
            players: 2,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for round in 1..=8 {
        let (first, detail) = match round {
            1 => (Space::Forest, Detail::None),
            2 => (Space::MeetingPlace, Detail::None),
            3 => (Space::GrainSeeds, Detail::None),
            4 => (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: field,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            _ => (Space::Forest, Detail::None),
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let (second, detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E134".into(),
                },
            ),
            2 => (Space::Farmland, Detail::Plow { cell: field }),
            _ => (Space::DayLaborer, Detail::None),
        };
        work(&mut game, 0, second, detail);
        work(
            &mut game,
            1,
            if round == 8 {
                Space::MeetingPlace
            } else {
                Space::ReedBank
            },
            Detail::None,
        );
    }
    assert_eq!(game.public.round, 9);
    assert!(matches!(
        game.public.players[0].farm[field].tile,
        crate::model::Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        }
    ));
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C020".into(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Farmland,"detail":Detail::Plow {cell:base_cell}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "additional_plow");
    assert_eq!(offer["source_card"], "C020");
    let extra = offer["valid_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for plow in [false, true] {
        let mut prepared = session.clone();
        prepared.resolve_decision(&json!({"paid_plow":true,"decision_id":offer["decision_id"],"cell":plow.then_some(extra)})).unwrap();
        assert!(matches!(
            &prepared.pending,
            Some(PendingHarvest::Feeding(HarvestWork::PaidPlow {
                source: OwnerPlowSource::MolePlow,
                ..
            }))
        ));
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 10);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert_eq!(
                matches!(
                    branch.game.public.players[0].farm[extra].tile,
                    crate::model::Tile::Field { .. }
                ),
                plow
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r4_reclamation_plow_preserves_harvest_crop_choice() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Crop, RoundCard};
    let set = card_set_for_game(2, true);
    let featured = ["E134", "A017"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
    let mut game = (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let upcoming: Vec<_> = game.hidden_round_deck.iter().rev().take(2).collect();
            (upcoming.get(1).copied() == Some(&RoundCard::SheepMarket)
                && (game.public.revealed.contains(&RoundCard::GrainUtilization)
                    || upcoming.contains(&&RoundCard::GrainUtilization)))
            .then_some(game)
        })
        .expect("R3 one-sheep market, grain utilization available");
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A017".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (
            Space::SheepMarket,
            Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
        ),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    assert_eq!(
        game.public.animal_accumulations.get(&Space::SheepMarket),
        Some(&1)
    );
    let mut plan = AnimalPlan::discard_all(Animal::Sheep, 0);
    plan.pet = true;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::SheepMarket,"detail":Detail::Animals(plan)}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "additional_plow");
    assert_eq!(offer["source_card"], "A017");
    let extra = offer["valid_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for plow in [false, true] {
        let mut prepared = session.clone();
        prepared.resolve_decision(&json!({"paid_plow":true,"decision_id":offer["decision_id"],"cell":plow.then_some(extra)})).unwrap();
        assert!(matches!(
            &prepared.pending,
            Some(PendingHarvest::Feeding(HarvestWork::PaidPlow {
                source: OwnerPlowSource::ReclamationPlow,
                ..
            }))
        ));
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(branch.game.public.players[0].pet, Some(Animal::Sheep));
            assert_eq!(branch.game.public.card_uses_game.get("A017"), Some(&1));
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert_eq!(
                matches!(
                    branch.game.public.players[0].farm[extra].tile,
                    crate::model::Tile::Field { .. }
                ),
                plow
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_seed_almanac_paid_plow_preserves_crop_choice() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(2, true);
    let featured = ["E134", "A101", "B101", "E107", "E018", "D066"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
            players: 2,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A101".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B101".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E107".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "E018".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "E018"));
    assert!(owner.supply.food >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor {card_id:"D066".into()}})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "paid_plow");
    assert_eq!(offer["source_card"], "E018");
    let extra = offer["valid_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for plow in [false, true] {
        let mut prepared = session.clone();
        prepared.resolve_decision(&json!({"paid_plow":true,"decision_id":offer["decision_id"],"cell":plow.then_some(extra)})).unwrap();
        let Some(PendingHarvest::Feeding(
            work @ HarvestWork::PaidPlow {
                source: OwnerPlowSource::SeedAlmanac,
                ..
            },
        )) = &prepared.pending
        else {
            panic!("expected actual E018 paid plow");
        };
        let projection = work.final_work_projection(&prepared.game).unwrap();
        assert_eq!(
            projection.public.players[0].supply.food,
            prepared.game.public.players[0].supply.food - u32::from(plow)
        );
        assert_eq!(
            projection.public.players[1].supply.food,
            prepared.game.public.players[1].supply.food
        );
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 8);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert_eq!(
                matches!(
                    branch.game.public.players[0].farm[extra].tile,
                    crate::model::Tile::Field { .. }
                ),
                plow
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_e144_cpu_e122_prefix_and_crop_storage() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(3, true);
    let mut occupations = set.definitions.iter().filter(|card| {
        card.kind == CardKind::Occupation && !matches!(card.id.as_str(), "E122" | "E144" | "E134")
    });
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B053");
    let mut hands = vec![
        vec!["E144".to_owned(), "E134".to_owned()],
        vec!["E122".to_owned()],
        Vec::new(),
    ];
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(
            occupations
                .by_ref()
                .take(7 - hand.len())
                .map(|card| card.id.clone()),
        );
        if seat == 1 {
            hand.push("B053".to_owned());
        }
        hand.extend(
            minors
                .by_ref()
                .take(14 - hand.len())
                .map(|card| card.id.clone()),
        );
    }
    let config = Config {
        seed: 2465,
        players: 3,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E144".into(),
            },
        ),
        (
            Space::ExtraLessons,
            Detail::PlayOccupation {
                card_id: "E122".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: crate::model::Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(config).unwrap();
    session.game = game;
    let before = session.game.public.players[0].supply.clone();
    assert!(session.try_cpu_candidate(&Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B053".into()
        }
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "wares_salesman");
    let id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":id,"wares_salesman_option":1}))
        .unwrap();
    assert_eq!(
        session.view()["harvest"]["e134_crop_options"],
        json!([Good::Grain])
    );
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(branch.game.public.players[0].supply.stone, before.stone + 1);
        assert_eq!(branch.game.public.players[0].supply.reed, before.reed + 1);
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .map_or(0, |s| s.stack.len()),
            usize::from(accepted)
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r4_furrows_new_crop_only_after_sowing() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Tile};
    let set = card_set_for_game(2, true);
    let featured = ["E134", "D003"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
            players: 2,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.grain >= 1);
    assert!(matches!(
        game.public.players[0].farm[field].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.play(&json!({"space":Space::MeetingPlace,"detail":Detail::PlayMinor {card_id:"D003".into()}})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "furrows_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    let plant = Plant {
        cell: field,
        crop: Crop::Grain,
        extra: false,
    };
    for sowed in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(&json!({"decision_id":id,"planting":sowed.then_some(plant.clone())}))
            .unwrap();
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            if sowed {
                json!([Good::Grain])
            } else {
                Value::Null
            }
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            let input = json!({"feeding":FeedingPlan {e134_store_crop:accepted.then_some(Good::Grain),..FeedingPlan::default()}});
            if accepted && !sowed {
                let before = branch.game.public.clone();
                assert!(branch.harvest(&input).is_err());
                assert_eq!(branch.game.public, before);
                continue;
            }
            branch.harvest(&input).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |s| s.stack.len()),
                usize::from(accepted)
            );
            assert!(
                matches!(branch.game.public.players[0].farm[field].tile,Tile::Field {crop,remaining} if crop==sowed.then_some(Crop::Grain)&&remaining==if sowed {2}else{0})
            );
            assert!(!branch.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D003"));
            assert!(branch.game.cards.hands[1].iter().any(|id| id == "D003"));
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

fn e134_a073_web_before_real_r4_fence() -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["A073".to_owned(), "E134".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.id != "A073" && card.id != "E134" && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let keep = usize::from(seat == 0);
            hand.extend(pool.by_ref().take(7 - keep).map(|card| card.id.clone()));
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
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("ordinary deal");
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && opening.contains(&RoundCard::MajorImprovement))
            .then_some(game)
        })
        .expect("Fencing available by R2");
    let work = |game: &mut Game, player: usize, space: Space, detail: Detail| {
        assert_eq!(game.public.active_player, player);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E134".into(),
                },
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Forest,
                Detail::None,
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![6]],
                },
            ),
            _ => (
                Space::MajorImprovement,
                Detail::PlayMinor {
                    card_id: "A073".into(),
                },
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        let last = if round == 3 {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        };
        work(&mut game, 1, last, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Fencing,"detail":
        Detail::Fence { pastures: vec![vec![6], vec![7, 8]] }}))
        .unwrap();
    session
}

#[test]
fn e134_actual_r4_a073_fencing_new_crop_storage() {
    use crate::model::{Crop, Tile};
    let session = e134_a073_web_before_real_r4_fence();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a073_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    for sowed in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(&json!({"decision_id":id,"plantings":
                if sowed { json!([{"cell":2,"crop":"grain"}]) } else { Value::Null }
            }))
            .unwrap();
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            if sowed {
                json!([Good::Grain])
            } else {
                Value::Null
            }
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            let input = json!({"feeding":FeedingPlan {
                e134_store_crop: accepted.then_some(Good::Grain),
                ..FeedingPlan::default()
            }});
            if accepted && !sowed {
                let before = branch.game.public.clone();
                assert!(branch.harvest(&input).is_err());
                assert_eq!(branch.game.public, before);
                continue;
            }
            branch.harvest(&input).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert!(matches!(branch.game.public.players[0].farm[2].tile,
                Tile::Field { crop, remaining } if crop == sowed.then_some(Crop::Grain)
                    && remaining == if sowed { 2 } else { 0 }));
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r4_hollow_warden_fireplace_preserves_field_storage() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Improvement};
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A139"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
            players: 3,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::ClayPit, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Grove, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.clay >= 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Lessons,
        "detail":Detail::PlayOccupation {card_id:"A139".into()}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "hollow_warden_fireplace");
    let id = offer["decision_id"].as_u64().unwrap();
    let clay = session.game.public.players[0].supply.clay;
    session
        .resolve_decision(&json!({"decision_id":id,
        "improvement_id":Improvement::Fireplace2.id()}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work @ HarvestWork::Construction { .. })) = &session.pending
    else {
        panic!("manual feeding after the real fireplace purchase");
    };
    let projection = work.final_work_projection(&session.game).unwrap();
    assert_eq!(projection.public.players[0].supply.clay, clay - 2);
    assert!(projection.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(
        session.view()["harvest"]["e134_crop_options"],
        json!([Good::Grain])
    );
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({"feeding":FeedingPlan {
                e134_store_crop:accepted.then_some(Good::Grain),
                ..FeedingPlan::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .map_or(0, |stack| stack.stack.len()),
            usize::from(accepted)
        );
        assert!(branch.game.public.players[0]
            .improvements
            .contains(&Improvement::Fireplace2));
        assert_eq!(branch.game.public.players[0].supply.clay, clay - 2);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r4_cattle_feeder_purchase_preserves_field_storage() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Animal, Crop};
    let set = card_set_for_game(4, true);
    let featured = ["E134", "B166"];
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
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B166".into(),
            },
        ),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Hollow, Detail::None),
        (2, Space::ReedBank, Detail::None),
        (3, Space::ClayPit, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.food >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::GrainSeeds,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b166_cattle_purchase");
    let id = offer["decision_id"].as_u64().unwrap();
    let food = session.game.public.players[0].supply.food;
    for bought in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(&json!({"decision_id":id,"option":bought.then_some(0)}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work @ HarvestWork::Construction { .. })) =
            &prepared.pending
        else {
            panic!("manual feeding after actual cattle choice");
        };
        let projection = work.final_work_projection(&prepared.game).unwrap();
        assert_eq!(
            projection.public.players[0].supply.food,
            food - u32::from(bought)
        );
        assert_eq!(
            projection.public.players[0].pet,
            bought.then_some(Animal::Cattle)
        );
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch
                .harvest(&json!({"feeding":FeedingPlan {
                    e134_store_crop:accepted.then_some(Good::Grain),
                    ..FeedingPlan::default()
                }}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert_eq!(
                branch.game.public.players[0].pet,
                bought.then_some(Animal::Cattle)
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r4_mushroom_exchange_preserves_field_storage() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(2, true);
    let featured = ["E134", "A108"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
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
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game
                .public
                .revealed
                .contains(&crate::model::RoundCard::GrainUtilization)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|card| *card == crate::model::RoundCard::GrainUtilization))
            .then_some(game)
        })
        .expect("actual R1-R3 Grain Utilization reveal");
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::ClayPit, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A108".into(),
            },
        ),
        (1, Space::ClayPit, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::Fishing, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (1, Space::Fishing, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::ClayPit, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let food = session.game.public.players[0].supply.food;
    let wood = session.game.public.players[0].supply.wood;
    let pile = session.game.public.accumulations[&Space::Forest];
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a108_exchange");
    let id = offer["decision_id"].as_u64().unwrap();
    for exchanged in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(&json!({"decision_id":id,"a108_exchange":exchanged}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work @ HarvestWork::Mushroom(_))) = &prepared.pending
        else {
            panic!("manual feeding after actual wood exchange");
        };
        let projection = work.final_work_projection(&prepared.game).unwrap();
        assert_eq!(
            projection.public.players[0].supply.food,
            food + 2 * u32::from(exchanged)
        );
        assert_eq!(
            projection.public.players[0].supply.wood,
            wood + pile - u32::from(exchanged)
        );
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch
                .harvest(&json!({"feeding":FeedingPlan {
                    e134_store_crop:accepted.then_some(Good::Grain),
                    ..FeedingPlan::default()
                }}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert_eq!(
                branch.game.public.players[0].supply.wood,
                wood + pile - u32::from(exchanged)
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

fn e134_real_r7_a108_c098_newborn_session() -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| !matches!(card.id.as_str(), "E134" | "C098" | "A108"));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3735,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10, 11],
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::Farmland, Detail::Plow { cell: field }),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: crate::model::Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    game.apply_with_plans(
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
        Some(vec![
            FeedingPlan {
                e134_store_crop: Some(Good::Grain),
                ..Default::default()
            },
            FeedingPlan::default(),
        ]),
        None,
        &SimpleHarvestDetails,
    )
    .unwrap();
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    placement.to_stables = vec![9, 10];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(placement),
    })
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::DayLaborer, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A108".into(),
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    session
}

#[test]
fn e134_actual_r7_a108_c098_late_newborn_selection() {
    use crate::breeding::{BirthChoice, BirthDestination};
    let original = e134_real_r7_a108_c098_newborn_session();
    let mushroom = original.view()["decision"].clone();
    assert_eq!(mushroom["type"], "a108_exchange");
    for exchanged in [false, true] {
        let mut session = original.clone();
        session
            .resolve_decision(&json!({
                "decision_id":mushroom["decision_id"],"a108_exchange":exchanged
            }))
            .unwrap();
        let c098 = session.view()["decision"].clone();
        assert_eq!(c098["source_card"], "C098");
        for confirmed in [false, true] {
            let mut prepared = session.clone();
            prepared
                .resolve_decision(&json!({
                    "cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":confirmed
                }))
                .unwrap();
            let feeding_id = prepared.view()["harvest"]["decision_id"].clone();
            prepared
                .harvest(&json!({
                    "cube_cutter":true,"decision_id":feeding_id,"feeding":FeedingPlan::default()
                }))
                .unwrap();
            let view = prepared.view()["harvest"].clone();
            assert_eq!(view["phase"], "breeding");
            assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
            for stored in [false, true] {
                let mut branch = prepared.clone();
                let birth = BreedingPlan {
                    births: vec![BirthChoice {
                        species: Animal::Sheep,
                        destination: BirthDestination::Stable(11),
                    }],
                    before_birth: None,
                    e090_plows: 0,
                };
                branch
                    .harvest(&json!({
                        "cube_cutter":true,"decision_id":view["decision_id"],"breeding":birth,
                        "e134_store_newborn":stored.then_some(Animal::Sheep)
                    }))
                    .unwrap();
                assert_eq!(branch.game.public.round, 8);
                let owner = &branch.game.public.players[0];
                assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
                assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
                assert_eq!(
                    owner.farm[11].stable_animal,
                    (!stored).then_some(Animal::Sheep)
                );
                assert_eq!(
                    branch
                        .game
                        .public
                        .card_storage(0, "E134")
                        .map_or(0, |s| s.stack.len()),
                    1 + usize::from(stored)
                );
                assert_eq!(
                    Game::load_json(&branch.game.save_json().unwrap())
                        .unwrap()
                        .public,
                    branch.game.public
                );
            }
        }
    }
}

#[test]
fn e134_actual_r7_a108_c098_early_crop_storage_is_frozen() {
    use crate::breeding::{BirthChoice, BirthDestination};
    let original = e134_real_r7_a108_c098_newborn_session();
    let mushroom = original.view()["decision"].clone();
    for exchanged in [false, true] {
        let mut session = original.clone();
        session
            .resolve_decision(&json!({
                "decision_id":mushroom["decision_id"],"a108_exchange":exchanged
            }))
            .unwrap();
        let c098 = session.view()["decision"].clone();
        assert_eq!(c098["source_card"], "C098");
        assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
        for confirmed in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({
                    "cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":confirmed,
                    "e134_store_crop":Good::Grain
                }))
                .unwrap();
            let feed = branch.view()["harvest"].clone();
            assert_eq!(feed["phase"], "feeding");
            assert!(feed["e134_crop_options"].is_null());
            branch.harvest(&json!({
                "cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()
            })).unwrap();
            let view = branch.view()["harvest"].clone();
            assert_eq!(view["phase"], "breeding");
            assert!(view["e134_newborn_options"].is_null());
            let birth = BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Stable(11),
                }],
                before_birth: None,
                e090_plows: 0,
            };
            let mut forged = branch.clone();
            assert!(forged
                .harvest(&json!({
                    "cube_cutter":true,"decision_id":view["decision_id"],"breeding":birth,
                    "e134_store_newborn":Animal::Sheep
                }))
                .is_err());
            branch
                .harvest(&json!({
                    "cube_cutter":true,"decision_id":view["decision_id"],"breeding":birth
                }))
                .unwrap();
            assert_eq!(branch.game.public.round, 8);
            assert_eq!(
                branch.game.public.players[0].farm[11].stable_animal,
                Some(Animal::Sheep)
            );
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .unwrap()
                    .stack
                    .len(),
                2
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_b166_c098_early_crop_preserves_native_purchase() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Animal, Crop};
    let set = card_set_for_game(4, true);
    let featured = ["E134", "B166", "C098"];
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
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B166".into(),
            },
        ),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 4..=7 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [
            (1, Space::Fishing),
            (2, Space::Copse),
            (3, Space::Grove),
            (0, Space::DayLaborer),
            (1, Space::Hollow),
            (2, Space::ReedBank),
            (3, Space::ClayPit),
        ] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        if round == 7 {
            break;
        }
        let (space, detail) = if round == 5 {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            )
        } else {
            (Space::Forest, Detail::None)
        };
        game.apply(Action { space, detail }).unwrap();
    }
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.food >= 2 && game.public.players[0].supply.wood >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::GrainSeeds,"detail":Detail::None}))
        .unwrap();
    let purchase = session.view()["decision"].clone();
    assert_eq!(purchase["type"], "b166_cattle_purchase");
    for bought in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(
                &json!({"decision_id":purchase["decision_id"],"option":bought.then_some(0)}),
            )
            .unwrap();
        let c098 = prepared.view()["decision"].clone();
        assert_eq!(c098["source_card"], "C098");
        assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch
                .resolve_decision(&json!({
                    "cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":accepted,
                    "e134_store_crop":Good::Grain
                }))
                .unwrap();
            let feed = branch.view()["harvest"].clone();
            assert_eq!(feed["phase"], "feeding");
            branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
            let view = branch.view()["harvest"].clone();
            assert_eq!(view["phase"], "breeding");
            let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
                panic!("canonical replan")
            };
            let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
            branch
                .harvest(
                    &json!({"cube_cutter":true,"decision_id":view["decision_id"],"breeding":plan}),
                )
                .unwrap();
            assert_eq!(branch.game.public.round, 8);
            assert_eq!(
                branch.game.public.players[0].pet,
                bought.then_some(Animal::Cattle)
            );
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .unwrap()
                    .stack
                    .len(),
                1
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_a139_c098_early_crop_preserves_fireplace_purchase() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Improvement};
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A139", "C098"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
            players: 3,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::ClayPit, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Grove, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C098".into(),
        },
    })
    .unwrap();
    for round in 5..=7 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [
            (1, Space::Fishing),
            (2, Space::Grove),
            (0, Space::Forest),
            (1, Space::ClayPit),
            (2, Space::Hollow),
        ] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        if round == 7 {
            break;
        }
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.clay >= 2 && game.public.players[0].supply.wood >= 1);
    let clay = game.public.players[0].supply.clay;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Lessons,
        "detail":Detail::PlayOccupation {card_id:"A139".into()}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "hollow_warden_fireplace");
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],
        "improvement_id":Improvement::Fireplace2.id()}))
        .unwrap();
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["source_card"], "C098");
    assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"cube_cutter":true,"decision_id":c098["decision_id"],
            "confirmed":accepted,"e134_store_crop":Good::Grain}),
            )
            .unwrap();
        let feed = branch.view()["harvest"].clone();
        assert_eq!(feed["phase"], "feeding");
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
        let view = branch.view()["harvest"].clone();
        assert_eq!(view["phase"], "breeding");
        let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
            panic!("canonical replan")
        };
        let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
        branch
            .harvest(&json!({"cube_cutter":true,"decision_id":view["decision_id"],"breeding":plan}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(branch.game.public.players[0].supply.clay, clay - 2);
        assert!(branch.game.public.players[0]
            .improvements
            .contains(&Improvement::Fireplace2));
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .unwrap()
                .stack
                .len(),
            1
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r7_a139_c098_late_newborn_preserves_fireplace_purchase() {
    use crate::breeding::{BirthChoice, BirthDestination};
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Crop, Improvement};
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A139", "C098"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
            players: 3,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::ClayPit, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ReedBank, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ReedBank, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Grove, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C098".into(),
        },
    })
    .unwrap();
    for round in 5..=7 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(1, Space::ReedBank), (2, Space::Grove)] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        if round == 6 {
            let sheep = game.public.animal_accumulations[&Space::SheepMarket];
            assert!(sheep >= 2);
            let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
            placement.to_stables = vec![9, 10];
            game.apply(Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(placement),
            })
            .unwrap();
        } else {
            game.apply(Action {
                space: if round == 5 {
                    Space::Forest
                } else {
                    Space::Fishing
                },
                detail: Detail::None,
            })
            .unwrap();
        }
        for (seat, space) in [(1, Space::ClayPit), (2, Space::Hollow)] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        if round == 7 {
            break;
        }
        let (space, detail) = if round == 5 {
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![9, 10, 11],
                },
            )
        } else {
            (Space::DayLaborer, Detail::None)
        };
        game.apply(Action { space, detail }).unwrap();
    }
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.clay >= 2 && game.public.players[0].supply.wood >= 1);
    let clay = game.public.players[0].supply.clay;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Lessons,
        "detail":Detail::PlayOccupation {card_id:"A139".into()}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "hollow_warden_fireplace");
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],
        "improvement_id":Improvement::Fireplace2.id()}))
        .unwrap();
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["source_card"], "C098");
    assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
    for confirmed in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(&json!({
                "cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":confirmed
            }))
            .unwrap();
        let feeding_id = prepared.view()["harvest"]["decision_id"].clone();
        prepared
            .harvest(&json!({
                "cube_cutter":true,"decision_id":feeding_id,"feeding":FeedingPlan::default()
            }))
            .unwrap();
        let view = prepared.view()["harvest"].clone();
        assert_eq!(view["phase"], "breeding");
        assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
        for stored in [false, true] {
            let mut branch = prepared.clone();
            let birth = BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Stable(11),
                }],
                before_birth: None,
                e090_plows: 0,
            };
            branch
                .harvest(&json!({
                    "cube_cutter":true,"decision_id":view["decision_id"],"breeding":birth,
                    "e134_store_newborn":stored.then_some(Animal::Sheep)
                }))
                .unwrap();
            assert_eq!(branch.game.public.round, 8);
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.supply.clay, clay - 2);
            assert!(owner.improvements.contains(&Improvement::Fireplace2));
            assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
            assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
            assert_eq!(
                owner.farm[11].stable_animal,
                (!stored).then_some(Animal::Sheep)
            );
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |s| s.stack.len()),
                usize::from(stored)
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_b166_c098_late_newborn_preserves_native_purchase() {
    use crate::breeding::{BirthChoice, BirthDestination};
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Animal, Crop};
    let set = card_set_for_game(4, true);
    let featured = ["E134", "B166", "C098"];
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
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B166".into(),
            },
        ),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ReedBank, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 4..=7 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(1, Space::Fishing), (2, Space::Copse), (3, Space::Grove)] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        let (space, detail) = match round {
            4 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            ),
            6 => (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![9, 10, 11],
                },
            ),
            _ => (Space::DayLaborer, Detail::None),
        };
        game.apply(Action { space, detail }).unwrap();
        for (seat, space) in [
            (1, Space::Hollow),
            (2, Space::ReedBank),
            (3, Space::ClayPit),
        ] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        if round == 7 {
            break;
        }
        if round == 6 {
            let sheep = game.public.animal_accumulations[&Space::SheepMarket];
            assert!(sheep >= 2);
            let mut plan = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
            plan.to_stables = vec![9, 10];
            game.apply(Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(plan),
            })
            .unwrap();
        } else {
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.food >= 2 && game.public.players[0].supply.wood >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::GrainSeeds,"detail":Detail::None}))
        .unwrap();
    let purchase = session.view()["decision"].clone();
    assert_eq!(purchase["type"], "b166_cattle_purchase");
    for bought in [false, true] {
        let mut prepared = session.clone();
        // Stable 9 and 10 house the breeding pair. Select the genuine cattle
        // option that leaves the empty stable 11 available for the newborn.
        let options = purchase["options"].as_array().unwrap();
        let index = options
            .iter()
            .position(|raw| {
                serde_json::from_value::<AnimalPlan>(raw.clone()).is_ok_and(|plan| {
                    plan.pet && plan.to_stables.is_empty() && plan.to_pastures.is_empty()
                })
            })
            .expect("actual alternative cattle placement");
        prepared
            .resolve_decision(
                &json!({"decision_id":purchase["decision_id"],"option":bought.then_some(index)}),
            )
            .unwrap();
        let c098 = prepared.view()["decision"].clone();
        assert_eq!(c098["source_card"], "C098");
        for confirmed in [false, true] {
            let mut branch = prepared.clone();
            branch.resolve_decision(&json!({"cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":confirmed})).unwrap();
            let feed = branch.view()["harvest"].clone();
            branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
            let view = branch.view()["harvest"].clone();
            assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
            for stored in [false, true] {
                let mut final_branch = branch.clone();
                let birth = BreedingPlan {
                    births: vec![BirthChoice {
                        species: Animal::Sheep,
                        destination: BirthDestination::Stable(11),
                    }],
                    before_birth: None,
                    e090_plows: 0,
                };
                final_branch
                    .harvest(
                        &json!({"cube_cutter":true,"decision_id":view["decision_id"],
                    "breeding":birth,"e134_store_newborn":stored.then_some(Animal::Sheep)}),
                    )
                    .unwrap();
                assert_eq!(final_branch.game.public.round, 8);
                let owner = &final_branch.game.public.players[0];
                assert_eq!(owner.pet, bought.then_some(Animal::Cattle));
                assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
                assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
                assert_eq!(
                    owner.farm[11].stable_animal,
                    (!stored).then_some(Animal::Sheep)
                );
                assert_eq!(
                    final_branch
                        .game
                        .public
                        .card_storage(0, "E134")
                        .map_or(0, |s| s.stack.len()),
                    usize::from(stored)
                );
                assert_eq!(
                    Game::load_json(&final_branch.game.save_json().unwrap())
                        .unwrap()
                        .public,
                    final_branch.game.public
                );
            }
        }
    }
}

#[test]
fn e134_actual_r4_house_artist_room_preserves_field_storage() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(4, true);
    let featured = ["E134", "A149"];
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
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A149".into(),
            },
        ),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::ReedBank, Detail::None),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    let wood = game.public.players[0].supply.wood;
    let reed = game.public.players[0].supply.reed;
    let rooms = game.public.players[0].rooms();
    assert!(wood >= 5 && reed >= 1);
    let (probe, _) = game
        .probe_action(&Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .unwrap();
    assert!(
        matches!(&probe, Transition::Paused(p) if p.is_a149_room_offer()),
        "{probe:?}"
    );
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::TravelingPlayers,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "A149");
    assert_eq!(offer["type"], "build_rooms");
    let site = offer["default_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for built in [false, true] {
        let mut prepared = session.clone();
        let sites: Vec<usize> = if built { vec![site] } else { vec![] };
        prepared
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"sites":sites}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work @ HarvestWork::Construction { .. })) =
            &prepared.pending
        else {
            panic!("manual feeding after real A149 room choice")
        };
        let projection = work.final_work_projection(&prepared.game).unwrap();
        assert_eq!(
            projection.public.players[0].rooms(),
            rooms + usize::from(built)
        );
        assert_eq!(
            projection.public.players[0].supply.wood,
            wood - 5 * u32::from(built)
        );
        assert_eq!(
            projection.public.players[0].supply.reed,
            reed - u32::from(built)
        );
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            json!([Good::Grain])
        );
        for stored in [false, true] {
            let mut branch = prepared.clone();
            branch
                .harvest(&json!({"feeding":FeedingPlan {
                    e134_store_crop:stored.then_some(Good::Grain), ..FeedingPlan::default()
                }}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding")
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.rooms(), rooms + usize::from(built));
            assert_eq!(owner.supply.wood, wood - 5 * u32::from(built));
            assert_eq!(owner.supply.reed, reed - u32::from(built));
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(stored)
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_house_artist_room_c098_early_crop() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(4, true);
    let featured = ["E134", "A149", "C098"];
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
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A149".into(),
            },
        ),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 4..=7 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(1, Space::Fishing), (2, Space::Copse), (3, Space::Grove)] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        let (space, detail) = match round {
            4 => (Space::DayLaborer, Detail::None),
            5 => (Space::Forest, Detail::None),
            _ => (Space::DayLaborer, Detail::None),
        };
        game.apply(Action { space, detail }).unwrap();
        for (seat, space) in [
            (1, Space::Hollow),
            (2, Space::ClayPit),
            (3, Space::Farmland),
        ] {
            assert_eq!(game.public.active_player, seat);
            let detail = if space == Space::Farmland {
                Detail::Plow {
                    cell: crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[seat])
                        [0],
                }
            } else {
                Detail::None
            };
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        if round == 7 {
            break;
        }
        let (space, detail) = match round {
            4 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            ),
            5 => (Space::ReedBank, Detail::None),
            _ => (Space::GrainSeeds, Detail::None),
        };
        game.apply(Action { space, detail }).unwrap();
    }
    assert!(game.will_harvest_after_work());
    let wood = game.public.players[0].supply.wood;
    let reed = game.public.players[0].supply.reed;
    let rooms = game.public.players[0].rooms();
    let bonus = game.public.players[0].bonus_points;
    assert!(wood >= 6 && reed >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::TravelingPlayers,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "A149");
    let site = offer["default_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for built in [false, true] {
        let mut prepared = session.clone();
        let sites: Vec<usize> = if built { vec![site] } else { vec![] };
        prepared
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"sites":sites}))
            .unwrap();
        let c098 = prepared.view()["decision"].clone();
        assert_eq!(c098["source_card"], "C098");
        assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch
                .resolve_decision(
                    &json!({"cube_cutter":true,"decision_id":c098["decision_id"],
                "confirmed":accepted,"e134_store_crop":Good::Grain}),
                )
                .unwrap();
            let feed = branch.view()["harvest"].clone();
            branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
            let view = branch.view()["harvest"].clone();
            let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
                panic!("canonical breeding")
            };
            let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
            branch
                .harvest(
                    &json!({"cube_cutter":true,"decision_id":view["decision_id"],"breeding":plan}),
                )
                .unwrap();
            let owner = &branch.game.public.players[0];
            assert_eq!(branch.game.public.round, 8);
            assert_eq!(owner.rooms(), rooms + usize::from(built));
            assert_eq!(
                owner.supply.wood,
                wood - 5 * u32::from(built) - u32::from(accepted)
            );
            assert_eq!(owner.supply.reed, reed - u32::from(built));
            assert_eq!(owner.bonus_points, bonus + i32::from(accepted));
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .unwrap()
                    .stack
                    .len(),
                1
            );
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_house_artist_room_c098_late_newborn() {
    use crate::breeding::{BirthChoice, BirthDestination};
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Animal, Crop};
    let set = card_set_for_game(4, true);
    let featured = ["E134", "A149", "C098"];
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
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A149".into(),
            },
        ),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (3, Space::ClayPit, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 4..=7 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(1, Space::Fishing), (2, Space::Copse), (3, Space::Grove)] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        let (space, detail) = match round {
            4 => (Space::DayLaborer, Detail::None),
            5 => (Space::Forest, Detail::None),
            6 => (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![9, 10, 11],
                },
            ),
            _ => (Space::DayLaborer, Detail::None),
        };
        game.apply(Action { space, detail }).unwrap();
        for (seat, space) in [
            (1, Space::Hollow),
            (2, Space::ClayPit),
            (3, Space::Farmland),
        ] {
            assert_eq!(game.public.active_player, seat);
            let detail = if space == Space::Farmland {
                Detail::Plow {
                    cell: crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[seat])
                        [0],
                }
            } else {
                Detail::None
            };
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        if round == 7 {
            break;
        }
        if round == 6 {
            let sheep = game.public.animal_accumulations[&Space::SheepMarket];
            assert!(sheep >= 2);
            let mut plan = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
            plan.to_stables = vec![9, 10];
            game.apply(Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(plan),
            })
            .unwrap();
        } else {
            let (space, detail) = if round == 5 {
                (Space::ReedBank, Detail::None)
            } else {
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "C098".into(),
                    },
                )
            };
            game.apply(Action { space, detail }).unwrap();
        }
    }
    assert!(game.will_harvest_after_work());
    let wood = game.public.players[0].supply.wood;
    let reed = game.public.players[0].supply.reed;
    let rooms = game.public.players[0].rooms();
    let bonus = game.public.players[0].bonus_points;
    assert!(wood >= 6 && reed >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::TravelingPlayers,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "A149");
    let site = offer["default_sites"].as_array().unwrap()[0]
        .as_u64()
        .unwrap() as usize;
    for built in [false, true] {
        let mut prepared = session.clone();
        let sites: Vec<usize> = if built { vec![site] } else { vec![] };
        prepared
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"sites":sites}))
            .unwrap();
        let c098 = prepared.view()["decision"].clone();
        assert_eq!(c098["source_card"], "C098");
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            branch.resolve_decision(&json!({"cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":accepted})).unwrap();
            let feed = branch.view()["harvest"].clone();
            branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
            let view = branch.view()["harvest"].clone();
            assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
            for stored in [false, true] {
                let mut final_branch = branch.clone();
                let birth = BreedingPlan {
                    births: vec![BirthChoice {
                        species: Animal::Sheep,
                        destination: BirthDestination::Stable(11),
                    }],
                    before_birth: None,
                    e090_plows: 0,
                };
                final_branch
                    .harvest(
                        &json!({"cube_cutter":true,"decision_id":view["decision_id"],
                    "breeding":birth,"e134_store_newborn":stored.then_some(Animal::Sheep)}),
                    )
                    .unwrap();
                let owner = &final_branch.game.public.players[0];
                assert_eq!(final_branch.game.public.round, 8);
                assert_eq!(owner.rooms(), rooms + usize::from(built));
                assert_eq!(
                    owner.supply.wood,
                    wood - 5 * u32::from(built) - u32::from(accepted)
                );
                assert_eq!(owner.supply.reed, reed - u32::from(built));
                assert_eq!(owner.bonus_points, bonus + i32::from(accepted));
                assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
                assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
                assert_eq!(
                    owner.farm[11].stable_animal,
                    (!stored).then_some(Animal::Sheep)
                );
                assert_eq!(
                    final_branch
                        .game
                        .public
                        .card_storage(0, "E134")
                        .map_or(0, |s| s.stack.len()),
                    usize::from(stored)
                );
                assert_eq!(
                    Game::load_json(&final_branch.game.save_json().unwrap())
                        .unwrap()
                        .public,
                    final_branch.game.public
                );
            }
        }
    }
}

#[test]
fn e134_actual_r7_stone_company_minor_preserves_field_storage() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A023", "E049"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
            players: 3,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::ReedBank, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Grove, Detail::None),
        (
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A023".into(),
            },
        ),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Hollow, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        if matches!(&detail, Detail::PlayMinor { card_id } if card_id == "A023") {
            assert!(game.public.players[0].supply.clay >= 2);
            assert!(game.public.players[0].supply.reed >= 1);
        }
        let round = game.public.round;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
    }
    assert_eq!(game.public.round, 7);
    assert!(game.will_harvest_after_work());
    let stone = game.public.players[0].supply.stone;
    let quarry = game.public.accumulations[&Space::WesternQuarry];
    assert!(quarry >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::WesternQuarry,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a023_improvement_action");
    assert!(offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["kind"] == "minor" && o["id"] == "E049"));
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"kind":"minor","id":"E049"}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work @ HarvestWork::Construction { .. })) = &session.pending
    else {
        panic!("native quarry purchase enters manual feeding")
    };
    let projection = work.final_work_projection(&session.game).unwrap();
    assert_eq!(
        projection.public.players[0].supply.stone,
        stone + quarry - 1
    );
    assert!(projection.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E049"));
    assert_eq!(
        session.view()["harvest"]["e134_crop_options"],
        json!([Good::Grain])
    );
    for stored in [false, true] {
        let mut branch = session.clone();
        branch.harvest(&json!({"feeding":FeedingPlan {e134_store_crop:stored.then_some(Good::Grain),..FeedingPlan::default()}})).unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.stone, stone + quarry - 1);
        assert!(owner.played_cards.iter().any(|id| id == "E049"));
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .map_or(0, |stack| stack.stack.len()),
            usize::from(stored)
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r7_stone_company_minor_c098_early_crop() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Crop;
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A023", "E049", "C098"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
            players: 3,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::ReedBank, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Grove, Detail::None),
        (
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A023".into(),
            },
        ),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Hollow, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        if matches!(&detail, Detail::PlayMinor { card_id } if card_id == "A023") {
            assert!(game.public.players[0].supply.clay >= 2);
            assert!(game.public.players[0].supply.reed >= 1);
        }
        let round = game.public.round;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
    }
    assert_eq!(game.public.round, 7);
    assert!(game.will_harvest_after_work());
    let stone = game.public.players[0].supply.stone;
    let wood = game.public.players[0].supply.wood;
    let bonus = game.public.players[0].bonus_points;
    assert!(game.public.players[0].supply.food >= 1 && wood >= 1);
    let quarry = game.public.accumulations[&Space::WesternQuarry];
    assert!(quarry >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::WesternQuarry,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a023_improvement_action");
    assert!(offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["kind"] == "minor" && o["id"] == "E049"));
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"kind":"minor","id":"E049"}))
        .unwrap();
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["source_card"], "C098");
    assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"cube_cutter":true,"decision_id":c098["decision_id"],
            "confirmed":accepted,"e134_store_crop":Good::Grain}),
            )
            .unwrap();
        let feed = branch.view()["harvest"].clone();
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
        let view = branch.view()["harvest"].clone();
        let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
            panic!("canonical replan")
        };
        let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
        branch
            .harvest(&json!({"cube_cutter":true,"decision_id":view["decision_id"],"breeding":plan}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        let owner = &branch.game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == "E049"));
        assert_eq!(owner.supply.stone, stone + quarry - 1);
        assert_eq!(owner.supply.wood, wood - u32::from(accepted));
        assert_eq!(owner.bonus_points, bonus + i32::from(accepted));
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .unwrap()
                .stack
                .len(),
            1
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r7_stone_company_minor_c098_late_newborn() {
    use crate::breeding::{BirthChoice, BirthDestination};
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Animal, Crop};
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A023", "E049", "C098"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
            players: 3,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: field }),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::ReedBank, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (
            0,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: field,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Grove, Detail::None),
        (
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A023".into(),
            },
        ),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (1, Space::ClayPit, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
        (
            0,
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10, 11],
            },
        ),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Hollow, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::Grove, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        if matches!(&detail, Detail::PlayMinor { card_id } if card_id == "A023") {
            assert!(game.public.players[0].supply.clay >= 2);
            assert!(game.public.players[0].supply.reed >= 1);
        }
        let round = game.public.round;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
    }
    assert_eq!(game.public.active_player, 0);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let mut plan = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    plan.to_stables = vec![9, 10];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(plan),
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Hollow,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 7);
    assert!(game.will_harvest_after_work());
    let stone = game.public.players[0].supply.stone;
    let wood = game.public.players[0].supply.wood;
    let bonus = game.public.players[0].bonus_points;
    assert!(game.public.players[0].supply.food >= 1 && wood >= 1);
    let quarry = game.public.accumulations[&Space::WesternQuarry];
    assert!(quarry >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::WesternQuarry,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a023_improvement_action");
    assert!(offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["kind"] == "minor" && o["id"] == "E049"));
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"kind":"minor","id":"E049"}))
        .unwrap();
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["source_card"], "C098");
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":accepted}),
            )
            .unwrap();
        let feed = branch.view()["harvest"].clone();
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
        let view = branch.view()["harvest"].clone();
        assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
        for stored in [false, true] {
            let mut final_branch = branch.clone();
            let birth = BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Stable(11),
                }],
                before_birth: None,
                e090_plows: 0,
            };
            final_branch
                .harvest(
                    &json!({"cube_cutter":true,"decision_id":view["decision_id"],
                "breeding":birth,"e134_store_newborn":stored.then_some(Animal::Sheep)}),
                )
                .unwrap();
            assert_eq!(final_branch.game.public.round, 8);
            let owner = &final_branch.game.public.players[0];
            assert!(owner.played_cards.iter().any(|id| id == "E049"));
            assert_eq!(owner.supply.stone, stone + quarry - 1);
            assert_eq!(owner.supply.wood, wood - u32::from(accepted));
            assert_eq!(owner.bonus_points, bonus + i32::from(accepted));
            assert_eq!(owner.farm[9].stable_animal, Some(Animal::Sheep));
            assert_eq!(owner.farm[10].stable_animal, Some(Animal::Sheep));
            assert_eq!(
                owner.farm[11].stable_animal,
                (!stored).then_some(Animal::Sheep)
            );
            assert_eq!(
                final_branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |s| s.stack.len()),
                usize::from(stored)
            );
            assert_eq!(
                Game::load_json(&final_branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                final_branch.game.public
            );
        }
    }
}

fn e134_a073_web_before_real_r4_stables() -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["A073".to_owned(), "E134".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.id != "A073" && card.id != "E134" && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let keep = usize::from(seat == 0);
            hand.extend(pool.by_ref().take(7 - keep).map(|card| card.id.clone()));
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
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("ordinary deal");
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && opening.contains(&RoundCard::MajorImprovement))
            .then_some(game)
        })
        .expect("Fencing available by R2");
    let work = |game: &mut Game, player: usize, space: Space, detail: Detail| {
        assert_eq!(game.public.active_player, player);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E134".into(),
                },
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Forest,
                Detail::None,
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![6]],
                },
            ),
            _ => (
                Space::MajorImprovement,
                Detail::PlayMinor {
                    card_id: "A073".into(),
                },
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        let last = if round == 3 {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        };
        work(&mut game, 1, last, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::FarmExpansion,"detail":
        Detail::Build { rooms:vec![], stables:vec![3,4] }}))
        .unwrap();
    session
}

#[test]
fn e134_actual_r4_a073_two_stables_new_crop_storage() {
    use crate::model::{Crop, Tile};
    let session = e134_a073_web_before_real_r4_stables();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a073_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    for sowed in [false, true] {
        let mut prepared = session.clone();
        prepared
            .resolve_decision(&json!({"decision_id":id,"plantings":
                if sowed { json!([{"cell":2,"crop":"grain"}]) } else { Value::Null }
            }))
            .unwrap();
        assert_eq!(
            prepared.view()["harvest"]["e134_crop_options"],
            if sowed {
                json!([Good::Grain])
            } else {
                Value::Null
            }
        );
        for accepted in [false, true] {
            let mut branch = prepared.clone();
            let input = json!({"feeding":FeedingPlan {
                e134_store_crop: accepted.then_some(Good::Grain),
                ..FeedingPlan::default()
            }});
            if accepted && !sowed {
                let before = branch.game.public.clone();
                assert!(branch.harvest(&input).is_err());
                assert_eq!(branch.game.public, before);
                continue;
            }
            branch.harvest(&input).unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
            };
            let fed = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            assert!(branch.game.public.players[0].farm[3].stable);
            assert!(branch.game.public.players[0].farm[4].stable);
            assert_eq!(
                branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |stack| stack.stack.len()),
                usize::from(accepted)
            );
            assert!(matches!(branch.game.public.players[0].farm[2].tile,
                Tile::Field { crop, remaining } if crop == sowed.then_some(Crop::Grain)
                    && remaining == if sowed { 2 } else { 0 }));
            assert_eq!(
                Game::load_json(&branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.game.public
            );
        }
    }
}

#[test]
fn e134_actual_r7_a073_two_stables_c098_early_crop() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, RoundCard};
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A073", "C098"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::Fencing)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(1)
                    .any(|c| *c == RoundCard::Fencing))
            .then_some(game)
        })
        .unwrap();
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: 2 }),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (
            0,
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![6]],
            },
        ),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (
            0,
            Space::MajorImprovement,
            Detail::PlayMinor {
                card_id: "A073".into(),
            },
        ),
        (1, Space::Grove, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Grove, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::Hollow, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        let round = game.public.round;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
    }
    assert_eq!(game.public.round, 7);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.wood >= 5);
    assert!(game.public.players[0].supply.food >= 1);
    assert!(game.public.players[0].supply.grain >= 1);
    let wood = game.public.players[0].supply.wood;
    let bonus = game.public.players[0].bonus_points;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::FarmExpansion,
        "detail":Detail::Build {rooms:vec![],stables:vec![3,4]}}))
        .unwrap();
    let sow = session.view()["decision"].clone();
    assert_eq!(sow["type"], "a073_sow");
    session
        .resolve_decision(
            &json!({"decision_id":sow["decision_id"],"plantings":[{"cell":2,"crop":Crop::Grain}]}),
        )
        .unwrap();
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["source_card"], "C098");
    assert_eq!(c098["e134_crop_options"], json!([Good::Grain]));
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"cube_cutter":true,"decision_id":c098["decision_id"],
            "confirmed":accepted,"e134_store_crop":Good::Grain}),
            )
            .unwrap();
        let feed = branch.view()["harvest"].clone();
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
        let view = branch.view()["harvest"].clone();
        let Some(PendingHarvest::CubeCutter(stage)) = &branch.pending else {
            panic!("canonical replan")
        };
        let plan = BreedingPlan::simple(&stage.staged.public.players[0]);
        branch
            .harvest(&json!({"cube_cutter":true,"decision_id":view["decision_id"],"breeding":plan}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.wood, wood - 4 - u32::from(accepted));
        assert_eq!(owner.bonus_points, bonus + i32::from(accepted));
        assert!(owner.farm[3].stable && owner.farm[4].stable);
        assert_eq!(
            branch
                .game
                .public
                .card_storage(0, "E134")
                .unwrap()
                .stack
                .len(),
            1
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e134_actual_r7_a073_two_stables_c098_late_newborn() {
    use crate::breeding::{BirthChoice, BirthDestination};
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Animal, Crop, RoundCard};
    let set = card_set_for_game(3, true);
    let featured = ["E134", "A073", "C098"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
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
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::Fencing)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(1)
                    .any(|c| *c == RoundCard::Fencing))
            .then_some(game)
        })
        .unwrap();
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E134".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::Farmland, Detail::Plow { cell: 2 }),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (
            0,
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![6]],
            },
        ),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (
            0,
            Space::MajorImprovement,
            Detail::PlayMinor {
                card_id: "A073".into(),
            },
        ),
        (1, Space::Grove, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Grove, Detail::None),
        (2, Space::Hollow, Detail::None),
        (0, Space::GrainSeeds, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::MeetingPlace, Detail::None),
        (2, Space::Grove, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        let round = game.public.round;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let pasture = game.public.players[0].pastures[0].id;
    let mut animals = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    animals.to_pastures = vec![(pasture, 2)];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(animals),
    })
    .unwrap();
    game.apply(Action {
        space: Space::Grove,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Hollow,
        detail: Detail::None,
    })
    .unwrap();
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.wood >= 5);
    assert!(game.public.players[0].supply.food >= 1);
    assert!(game.public.players[0].supply.grain >= 1);
    let wood = game.public.players[0].supply.wood;
    let bonus = game.public.players[0].bonus_points;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::FarmExpansion,
        "detail":Detail::Build {rooms:vec![],stables:vec![3,4]}}))
        .unwrap();
    let sow = session.view()["decision"].clone();
    assert_eq!(sow["type"], "a073_sow");
    session
        .resolve_decision(
            &json!({"decision_id":sow["decision_id"],"plantings":[{"cell":2,"crop":Crop::Grain}]}),
        )
        .unwrap();
    let c098 = session.view()["decision"].clone();
    assert_eq!(c098["source_card"], "C098");
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"cube_cutter":true,"decision_id":c098["decision_id"],"confirmed":accepted}),
            )
            .unwrap();
        let feed = branch.view()["harvest"].clone();
        branch.harvest(&json!({"cube_cutter":true,"decision_id":feed["decision_id"],"feeding":FeedingPlan::default()})).unwrap();
        let view = branch.view()["harvest"].clone();
        assert_eq!(view["e134_newborn_options"], json!([Animal::Sheep]));
        for stored in [false, true] {
            let mut final_branch = branch.clone();
            let plan = BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Stable(3),
                }],
                before_birth: None,
                e090_plows: 0,
            };
            final_branch
                .harvest(
                    &json!({"cube_cutter":true,"decision_id":view["decision_id"],
                "breeding":plan,"e134_store_newborn":stored.then_some(Animal::Sheep)}),
                )
                .unwrap();
            assert_eq!(final_branch.game.public.round, 8);
            let owner = &final_branch.game.public.players[0];
            assert_eq!(owner.supply.wood, wood - 4 - u32::from(accepted));
            assert_eq!(owner.bonus_points, bonus + i32::from(accepted));
            assert!(owner.farm[3].stable && owner.farm[4].stable);
            assert_eq!(
                owner.farm[3].stable_animal,
                (!stored).then_some(Animal::Sheep)
            );
            assert_eq!(
                owner
                    .pastures
                    .iter()
                    .find(|p| p.id == pasture)
                    .unwrap()
                    .quantity,
                2
            );
            assert_eq!(
                final_branch
                    .game
                    .public
                    .card_storage(0, "E134")
                    .map_or(0, |s| s.stack.len()),
                usize::from(stored)
            );
            assert_eq!(
                Game::load_json(&final_branch.game.save_json().unwrap())
                    .unwrap()
                    .public,
                final_branch.game.public
            );
        }
    }
}

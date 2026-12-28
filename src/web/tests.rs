use super::*;
use crate::evaluation::EvaluationPolicy;

mod a001;
mod a003;
mod a023;
mod a029;
mod a037;
mod a059;
mod a061;
mod a073;
mod a089;
mod a095;
mod a129;
mod a149;
mod a156;
mod a168;
mod b019;
mod b025;
mod b026;
mod b048;
mod b063;
mod b082;
mod b091;
mod b130;
mod c016;
mod c042;
mod c059;
mod c060;
mod c070;
mod c071;
mod c092;
mod c093;
mod c138;
mod c147;
mod c152;
mod d016;
mod d018;
mod d062;
mod d069;
mod d093;
mod d095;
mod d102;
mod d108;
mod d119;
mod d130;
mod d131;
mod d132;
mod d133;
mod d151;
mod d159;
mod e003;
mod e013;
mod e020;
mod e023;
mod e063;
mod e064;
mod e090;
mod e097;
mod e102;
mod e112;
mod e115;
mod e132;
mod e142;
mod e144;
mod e152;
mod e167;
mod replay;

fn a129_use_space(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    game.apply(Action { space, detail }).unwrap();
}

#[test]
fn returning_home_generic_web_view_and_decline_round_trip() {
    use crate::pending::{Continuation, PendingDecision, PendingKind};
    use crate::returning_home::{
        ReturningHomeContinuation, ReturningHomeOp, ReturningHomeStage, ScheduledHomeEffect,
    };

    fn session_with_op(op: ReturningHomeOp) -> (Session, u64) {
        let mut session = Session::new(Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        })
        .unwrap();
        let effect = ScheduledHomeEffect {
            stage: ReturningHomeStage::RoundEnd,
            owner: 0,
            card_id: "D051".into(),
            effect_order: 0,
            max_per_round: Some(1),
            worker_index: None,
            op,
        };
        let pending = PendingDecision {
            id: 424242,
            player: 0,
            kind: PendingKind::Custom {
                source_card: "D051".into(),
                payload: json!({"type": "returning_home_decision", "stage": "round_end", "card_id": "D051"}),
            },
            state_hash_before: session.game.state_hash(),
            context: json!({"type": "returning_home_decision", "effect": effect}),
            continuation: Continuation::ReturningHome(Box::new(ReturningHomeContinuation {
                stage: ReturningHomeStage::RoundEnd,
                pending_effects: vec![],
                resume_round: session.game.public.round,
                worker_index: None,
                already_applied_count: 0,
            })),
        };
        session.game.pending = Some(pending);
        (session, 424242)
    }

    // Archway relocation: decline and accept are both answered through
    // the generic returning_home_decision channel.
    let (mut session, id) = session_with_op(ReturningHomeOp::RelocateArchwayWorker {
        candidate_spaces: vec![Space::Fishing],
    });
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "returning_home_decision");
    assert_eq!(view["op"]["op"], "relocate_archway_worker");
    assert_eq!(view["decision_id"], id);
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "returning_home_response": null}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": null}))
        .unwrap();

    // Choice op: an index answer is validated; decline requires allow_decline.
    let (mut session, id) = session_with_op(ReturningHomeOp::Choice {
        options: vec![crate::returning_home::ReturningHomeChoiceOption {
            label: "gain".into(),
            cost: Default::default(),
            gain_goods: Default::default(),
            gain_points: 1,
            extra_action: None,
            workerless_space: None,
            discard_all_clay: false,
        }],
        allow_decline: true,
    });
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "returning_home_decision");
    assert_eq!(view["op"]["op"], "choice");
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": 9}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": 0}))
        .unwrap();
    assert_eq!(session.game.public.players[0].bonus_points, 1);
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
fn a_save_name_is_a_safe_file_name() {
    let session = seeded_session(48);
    let name = session.save_name();
    assert!(name.starts_with("agricola-2p-seed48-round1"), "{name}");
    assert!(!name.contains('/') && !name.contains('\\'), "{name}");
}

fn final_major_oven_with_registered_minor_game_for(
    renovation: bool,
    occupation: Option<&str>,
) -> Game {
    final_oven_purchase_game_for(renovation, occupation, true)
}

fn final_oven_purchase_game_for(
    renovation: bool,
    occupation: Option<&str>,
    prior_oven: bool,
) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(2, true);
    set.definitions
        .push(crate::cards::card_definition("E064").unwrap());
    set.definitions
        .sort_by_key(|card| card.id != "E064" && occupation != Some(card.id.as_str()));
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
            seed: 3600,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ResourceMarket, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            if prior_oven {
                Detail::PlayMinor {
                    card_id: "E064".into(),
                }
            } else {
                Detail::None
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        // E064 costs two clay, so complete the first harvest before
        // accumulating the three additional clay for the major oven.
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            if renovation {
                Space::ReedBank
            } else {
                Space::DayLaborer
            },
            Detail::None,
        ),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert!(game.public.players[0].supply.clay >= 3);
    assert!(game.public.players[0].supply.stone >= 1);
    game
}

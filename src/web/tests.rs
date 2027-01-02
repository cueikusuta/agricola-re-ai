use super::*;
use crate::evaluation::EvaluationPolicy;

mod a001;
mod a003;
mod a023;
mod a029;
mod a037;
mod a048;
mod a059;
mod a061;
mod a073;
mod a081;
mod a089;
mod a095;
mod a128;
mod a129;
mod a131;
mod a149;
mod a154;
mod a156;
mod a158;
mod a168;
mod after_worker;
mod b019;
mod b025;
mod b026;
mod b048;
mod b063;
mod b082;
mod b091;
mod b130;
mod b167;
mod c016;
mod c042;
mod c056;
mod c059;
mod c060;
mod c070;
mod c071;
mod c092;
mod c093;
mod c112;
mod c138;
mod c140;
mod c146;
mod c147;
mod c152;
mod c153;
mod c154;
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
mod d149;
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
mod e103;
mod e106;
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

    // Swap the target round card into `revealed[0]` (exchanging it with
    // the card already there in the hidden deck) so the revealed+hidden
    // deck stays a permutation of the 14 round cards after resume
    // advances into the next round.
    fn reveal_card(session: &mut Session, card: crate::model::RoundCard) {
        let original = session.game.public.revealed[0];
        if let Some(pos) = session
            .game
            .hidden_round_deck
            .iter()
            .position(|c| *c == card)
        {
            session.game.hidden_round_deck[pos] = original;
        }
        session.game.public.revealed[0] = card;
    }

    // CopyRoundSpace (Issue #3907): the view names the copied space,
    // exposes it as the single option, and carries the detail hints the
    // play editor needs. Accepting supplies the space's ordinary detail
    // (here a major-improvement purchase); declining changes nothing.
    // The setup below mutates the game after `session_with_op` inserted
    // the pending, so refresh its recorded state hash to the mutated
    // state before resolving (resolution validation pins the hash).
    for accept in [false, true] {
        let (mut session, id) = session_with_op(ReturningHomeOp::CopyRoundSpace {
            space: Space::MajorImprovement,
        });
        reveal_card(&mut session, crate::model::RoundCard::MajorImprovement);
        session.game.public.players[0]
            .supply
            .set(crate::model::Good::Clay, 9);
        let hash = session.game.state_hash();
        if let Some(pending) = session.game.pending.as_mut() {
            pending.state_hash_before = hash;
        }
        let view = session.view()["decision"].clone();
        assert_eq!(view["type"], "returning_home_decision");
        assert_eq!(view["op"]["op"], "copy_round_space");
        assert_eq!(view["op"]["space"], "major_improvement");
        assert_eq!(view["options"], json!(["major_improvement"]));
        assert!(view["detail_hints"]["improvements"].is_array());
        assert!(session
            .resolve_decision(&json!({"decision_id": id + 1, "returning_home_response": "None"}))
            .is_err());
        let response = if accept {
            json!({"Buy": {"improvement": "fireplace2", "instant_bake": 0}})
        } else {
            Value::Null
        };
        session
            .resolve_decision(&json!({"decision_id": id, "returning_home_response": response}))
            .unwrap();
        assert_eq!(
            session.game.public.players[0]
                .improvements
                .contains(&Improvement::Fireplace2),
            accept
        );
    }

    // A copied accumulation space accepts the plain `None` detail the
    // ordinary play editor would submit for it.
    let (mut session, id) = session_with_op(ReturningHomeOp::CopyRoundSpace {
        space: Space::WesternQuarry,
    });
    reveal_card(&mut session, crate::model::RoundCard::WesternQuarry);
    let hash = session.game.state_hash();
    if let Some(pending) = session.game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
    let view = session.view()["decision"].clone();
    assert_eq!(view["op"]["space"], "western_quarry");
    session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": "None"}))
        .unwrap();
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
            | PendingHarvest::CubeCutter(_)
            | PendingHarvest::OccupationPurchase { .. } => {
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
            PendingHarvest::BreedingBuy {
                work, feeding, id, ..
            } => {
                session
                    .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
                    .unwrap();
                let preview = work.preview(&session.game, Some(&feeding)).unwrap();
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
                | PendingHarvest::PlowFields { .. }
                | PendingHarvest::OccupationPurchase { .. } => {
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
                PendingHarvest::BreedingBuy {
                    work, feeding, id, ..
                } => {
                    session
                        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
                        .unwrap();
                    let preview = work.preview(&session.game, Some(&feeding)).unwrap();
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
        harvest_spend_done: Vec::new(),
        harvest_spend_choices: Vec::new(),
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
    if set.definition("E064").is_none() {
        set.definitions
            .push(crate::cards::card_definition("E064").unwrap());
    }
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

// Tests and helpers that main added inline to src/web/tests.rs (up to 226c1cc9d),
// kept in the parent module in their original relative order so that the module
// scope they were written against is preserved.
// e132_finish_web_harvest was relocated here from src/web/tests/e132.rs (which the
// module split created) because main's new parent-scope tests and tests/c153.rs call it;
// the tests in e132.rs still reach it through `use super::*`.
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
fn e014_web_ordinary_deal_explicit_nonfirst_paid_room_replays() {
    let (initial, game) =
        crate::cards::per_card_generated::e014::tests::room_build_ready_from_draft();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert_eq!(session.game.public.active_player, 0);
    assert!(session.game.public.players[1].family > session.game.public.players[0].family);
    let before = session.game.public.clone();
    let view = session.view();
    let choices: Vec<_> = view["free_action_hints"]["exchanges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|action| action["CardAnytime"]["card_id"] == "E014")
        .collect();
    assert!(choices.len() >= 2);
    let selected = choices.last().unwrap();
    let site = selected["CardAnytime"]["payload"]["farm_cells"][0]
        .as_u64()
        .unwrap() as usize;
    assert_ne!(
        selected["CardAnytime"]["payload"],
        choices.first().unwrap()["CardAnytime"]["payload"]
    );
    let saved_before = session.export_save().unwrap();
    for bad in [json!([]), json!([site, site]), json!([99])] {
        let mut action = (**selected).clone();
        action["CardAnytime"]["payload"]["farm_cells"] = bad;
        assert!(session.free(&json!({"action": action})).is_err());
        assert_eq!(session.export_save().unwrap(), saved_before);
    }
    session.free(&json!({"action": selected})).unwrap();
    let after = &session.game.public;
    let owner = &after.players[0];
    assert_eq!(owner.farm[site].tile, crate::model::Tile::Room);
    assert_eq!(owner.rooms(), before.players[0].rooms() + 1);
    assert_eq!(owner.supply.wood, before.players[0].supply.wood - 5);
    assert_eq!(owner.supply.reed, before.players[0].supply.reed - 2);
    assert_eq!(after.workers_placed, before.workers_placed);
    assert_eq!(after.work_quota, before.work_quota);
    assert_eq!(after.active_player, before.active_player);
    assert_eq!(after.round, before.round);
    let saved = session.export_save().unwrap();
    let mut restored = session.clone();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    assert_eq!(restored.export_save().unwrap(), saved);
    crate::engine::action_grant_tests::replay(initial, &session.game);
}

fn e146_real_web_game(start: usize) -> Game {
    use crate::cards::{
        e146_reseller, verified_extra_simple_cards, CardDefinition, CardKind, CardSet,
        PostPlayDestination,
    };

    let b010 = verified_extra_simple_cards()
        .into_iter()
        .find(|card| card.id == "B010")
        .unwrap();
    let mut definitions = vec![e146_reseller(), b010];
    let mut hands = vec![Vec::new(); 2];
    hands[0].push("B010".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            // Seat 0 already holds B010 (a MinorImprovement) above, so it
            // needs one fewer synthetic minor improvement to reach the
            // seven of each kind that `CardState::from_hands` requires.
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            for index in 0..count {
                let id = format!("E146_WEB_{kind:?}_{seat}_{index}");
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
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3918,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        start,
    )
    .unwrap();
    game.cards.undealt.retain(|id| id != "E146");
    game.public.players[0].played_cards.push("E146".into());
    game
}

#[test]
fn e146_web_offer_accepts_and_declines_printed_cost() {
    let mut game = e146_real_web_game(0);
    game.public.players[0].supply.wood = 10;
    game.public.players[0].supply.food = 8;
    let transition = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B010".into(),
            },
        })
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let pending = game.pending().unwrap();
    assert_eq!(pending.player, 0);
    match &pending.kind {
        PendingKind::AfterImprovementPrintedCostGain {
            source_card,
            improvement,
            gains,
        } => {
            assert_eq!(source_card, "E146");
            assert_eq!(improvement, "B010");
            assert_eq!(gains, &[(Good::Wood, 3), (Good::Food, 3)]);
        }
        other => panic!("expected the E146 printed-cost offer, got {other:?}"),
    }

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e146_printed_cost_gain");
    assert_eq!(offer["source_card"], "E146");
    assert_eq!(offer["improvement"], "B010");
    assert_eq!(offer["gains"], json!([["wood", 3], ["food", 3]]));
    let id = offer["decision_id"].as_u64().unwrap();

    let before = session.game.save_json().unwrap();
    for invalid in [
        json!({"decision_id":id + 1,"e146_accept":true}),
        json!({"decision_id":id}),
        json!({"decision_id":id,"e146_accept":"yes"}),
        json!({"decision_id":id,"e146_accept":true,"extra":1}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.game.save_json().unwrap(), before);
        assert_eq!(session.view()["decision"], offer);
    }

    let supply = session.game.public.players[0].supply.clone();
    for confirmed in [true, false] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"e146_accept":confirmed}))
            .unwrap();
        let gained = u32::from(confirmed) * 3;
        assert_eq!(
            branch.game.public.players[0].supply.wood,
            supply.wood + gained
        );
        assert_eq!(
            branch.game.public.players[0].supply.food,
            supply.food + gained
        );
        assert!(branch.game.pending().is_none());
    }
}

#[test]
fn e146_web_final_worker_stages_choice_before_manual_harvest() {
    let mut game = e146_real_web_game(1);
    let work = |game: &mut Game, seat, space| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    for _ in 1..=3 {
        work(&mut game, 1, Space::Forest);
        work(&mut game, 0, Space::DayLaborer);
        work(&mut game, 1, Space::ClayPit);
        work(&mut game, 0, Space::Fishing);
    }
    assert_eq!(game.public.round, 4);
    work(&mut game, 1, Space::Forest);
    work(&mut game, 0, Space::DayLaborer);
    work(&mut game, 1, Space::ClayPit);
    assert!(game.will_harvest_after_work());
    game.public.players[0].supply.wood = 10;
    game.public.players[0].supply.food = 8;

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "B010".into() },
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e146_printed_cost_gain");
    assert!(matches!(
        &session.pending,
        Some(PendingHarvest::PostWorkSequence { .. })
    ));
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.save_json().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id + 1,"e146_accept":true}))
        .is_err());
    assert_eq!(session.game.save_json().unwrap(), before);
    assert_eq!(session.view()["decision"], offer);

    let mut projected_supplies = Vec::new();
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"e146_accept":confirmed}))
            .unwrap();
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding after the E146 answer");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        projected_supplies.push(projected.players[0].supply.clone());
    }
    assert_eq!(projected_supplies[1].wood, projected_supplies[0].wood + 3);
    assert_eq!(projected_supplies[1].food, projected_supplies[0].food + 3);
}

/// A151 remains outside ordinary deal eligibility. Give it a legal test
/// opening hand in a complete card set before creating the game, then reach
/// the real R4 returning-home offer entirely through recorded placements.
#[test]
fn a151_copy_round_space_genuine_play_web_round_trip() {
    use crate::cards::{card_definition, card_set_for_game, CardKind};
    use crate::engine::{Action, AnimalPlan, Detail, Plant};
    use crate::model::{Animal, Config, Crop, Game, Space, Tile};
    use crate::pending::Transition;
    use crate::returning_home::{
        apply_returning_home_resolution, is_copy_offer, returning_home_effect, ReturningHomeOp,
        ReturningHomeResolution,
    };

    let mut set = card_set_for_game(4, true);
    assert!(set.definition("A151").is_none(), "ordinary deal hold");
    set.definitions.push(card_definition("A151").unwrap());
    let mut hands = vec![vec!["A151".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A151");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    // Select a real seeded opening where the first stage-1 space is Sheep
    // Market. It can be used in R1 without hypothetical starting resources.
    let game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (Space::from(game.public.revealed[0]) == Space::SheepMarket).then_some(game)
        })
        .expect("a real R1 Sheep Market opening");
    let config = game.config.clone();
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;

    fn place(session: &mut Session, seat: usize, space: Space, detail: Detail) {
        assert_eq!(session.game.public.active_player, seat);
        assert!(matches!(
            session
                .game
                .apply_with_decisions(Action { space, detail })
                .unwrap(),
            Transition::Completed
        ));
    }
    // R1: actually play A151 and collect clay; take the revealed market so
    // zero of the first four currently revealed spaces are unused.
    place(
        &mut session,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A151".to_owned(),
        },
    );
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A151"));
    place(&mut session, 1, Space::Forest, Detail::None);
    let sheep = session.game.public.animal_accumulations[&Space::SheepMarket];
    place(
        &mut session,
        2,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, sheep)),
    );
    place(&mut session, 3, Space::Fishing, Detail::None);
    place(&mut session, 0, Space::ClayPit, Detail::None);
    place(&mut session, 1, Space::Copse, Detail::None);
    place(&mut session, 2, Space::ReedBank, Detail::None);
    place(&mut session, 3, Space::DayLaborer, Detail::None);
    assert_eq!(session.game.public.round, 2);
    // R2-3: no round-card spaces used, so neither round has exactly one
    // unused revealed round-card space. Collect grain, clay, and fence wood.
    let plow_cell = session.game.public.players[0]
        .farm
        .iter()
        .position(|cell| cell.tile == Tile::Empty)
        .unwrap();
    place(
        &mut session,
        0,
        Space::Farmland,
        Detail::Plow { cell: plow_cell },
    );
    for (seat, space) in [
        (1, Space::Forest),
        (2, Space::ClayPit),
        (3, Space::Fishing),
        (0, Space::GrainSeeds),
        (1, Space::Copse),
        (2, Space::ReedBank),
        (3, Space::DayLaborer),
    ] {
        place(&mut session, seat, space, Detail::None);
    }
    assert_eq!(session.game.public.round, 3);
    for (seat, space) in [
        (0, Space::ClayPit),
        (1, Space::Forest),
        (2, Space::ReedBank),
        (3, Space::Fishing),
        (0, Space::DayLaborer),
        (1, Space::Copse),
        (2, Space::Grove),
        (3, Space::Hollow),
    ] {
        place(&mut session, seat, space, Detail::None);
    }
    assert_eq!(session.game.public.round, 4);

    place(
        &mut session,
        0,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: plow_cell,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    );
    let fence_cell = session.game.public.players[1]
        .farm
        .iter()
        .position(|cell| cell.tile == Tile::Empty)
        .unwrap();
    place(
        &mut session,
        1,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![fence_cell]],
        },
    );
    let sheep = session.game.public.animal_accumulations[&Space::SheepMarket];
    place(
        &mut session,
        2,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, sheep)),
    );
    for (seat, space) in [
        (3, Space::Fishing),
        (0, Space::DayLaborer),
        (1, Space::Forest),
        (2, Space::ClayPit),
    ] {
        place(&mut session, seat, space, Detail::None);
    }
    assert_eq!(session.game.public.active_player, 3);
    assert!(session.game.will_harvest_after_work());
    assert!(matches!(
        session
            .game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .unwrap(),
        Transition::Paused(_)
    ));

    // --- The engine-generated offer: owner player 0, A151, the single empty
    // stage-1 space, at the returning-home start stage.
    let pending = session
        .game
        .pending
        .as_ref()
        .expect("the engine paused on the A151 copy offer");
    assert_eq!(pending.player, 0);
    assert!(is_copy_offer(pending));
    let effect = returning_home_effect(pending).expect("scheduled effect");
    assert_eq!(effect.card_id, "A151");
    assert_eq!(effect.owner, 0);
    match &effect.op {
        ReturningHomeOp::CopyRoundSpace { space } => {
            assert_eq!(*space, Space::MajorImprovement)
        }
        other => panic!("unexpected returning-home op {other:?}"),
    }

    // --- The web view the editor consumes: the copied space named as the
    // single option, with the improvement hints the Buy detail needs.
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "returning_home_decision");
    assert_eq!(view["op"]["op"], "copy_round_space");
    assert_eq!(view["op"]["space"], "major_improvement");
    assert_eq!(view["options"], json!(["major_improvement"]));
    assert!(view["detail_hints"]["improvements"].is_array());

    // --- Workerless / no-slot invariance at the offer point, through the same
    // resolution function the web path runs (on clones: the web resume
    // continues into the harvest and the round tail).
    for accept in [false, true] {
        let mut game = session.game.clone();
        let placed = game.public.workers_placed.clone();
        let used = game.public.used.clone();
        let supply_before = game.public.players[0].supply.clone();
        let improvement = game.public.improvement_market[0];
        let offer_pending = game.pending.clone().expect("copy offer pending");
        game.pending = None;
        let payload = if accept {
            let mut p = serde_json::to_value(ReturningHomeResolution::Accept).unwrap();
            p["detail"] = serde_json::to_value(Detail::Buy {
                improvement,
                instant_bake: 0,
            })
            .unwrap();
            p
        } else {
            serde_json::to_value(ReturningHomeResolution::Decline).unwrap()
        };
        apply_returning_home_resolution(&mut game, &offer_pending, &payload).unwrap();
        assert_eq!(game.public.workers_placed, placed, "the copy is workerless");
        assert_eq!(game.public.used, used, "the copy consumes no space");
        let owner = &game.public.players[0];
        assert_eq!(owner.improvements.contains(&improvement), accept);
        for (good, amount) in improvement.cost() {
            let expected = if accept {
                supply_before.get(good) - amount
            } else {
                supply_before.get(good)
            };
            assert_eq!(owner.supply.get(good), expected, "copy cost {good:?}");
        }
    }

    // --- Real paused-save round trip before answering either branch.
    let saved = session.export_save().unwrap();
    let decision_id = session.game.pending.as_ref().unwrap().id;
    let improvement = session.game.public.improvement_market[0];
    let supply_before = session.game.public.players[0].supply.clone();
    for accept in [false, true] {
        let mut restored = Session::new(config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], view);
        assert_eq!(restored.game.state_hash(), session.game.state_hash());
        assert_eq!(restored.export_save().unwrap(), saved);
        let response = if accept {
            serde_json::to_value(Detail::Buy {
                improvement,
                instant_bake: 0,
            })
            .unwrap()
        } else {
            Value::Null
        };
        restored
            .resolve_decision(&json!({
                "decision_id": decision_id,
                "returning_home_response": response,
            }))
            .unwrap();
        let owner = &restored.game.public.players[0];
        assert_eq!(owner.improvements.contains(&improvement), accept);
        for (good, amount) in improvement.cost() {
            assert_eq!(
                owner.supply.get(good),
                supply_before.get(good) - if accept { amount } else { 0 }
            );
        }
        // A returning-home copy must not bypass the user's actual R4
        // manual feeding and breeding. R5 alone would hide auto-harvest.
        assert_eq!(restored.game.public.round, 4);
        assert_eq!(restored.view()["harvest"]["phase"], "feeding");
        restored
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &restored.pending else {
            panic!("manual breeding must follow A151 feeding");
        };
        let projected = work.preview(&restored.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&projected.players[0]);
        restored.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(restored.game.public.round, 5);
        let final_save = restored.export_save().unwrap();
        let mut replayed = Session::new(config.clone()).unwrap();
        replayed.import_save(&final_save).unwrap();
        assert_eq!(replayed.game.public, restored.game.public);
        assert_eq!(replayed.game.state_hash(), restored.game.state_hash());
        assert_eq!(replayed.export_save().unwrap(), final_save);
    }
}

#[test]
fn e010_straw_hat_web_round_trip_and_cpu_default() {
    fn round3_e010_session(owner: usize) -> Session {
        let config = Config {
            players: 2,
            seed: 3605,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards(config.clone(), crate::cards::card_set_for_game(2, true)).unwrap();
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "E010");
        }
        game.cards.undealt.retain(|id| id != "E010");
        game.public.start_player = 0;
        game.public.active_player = 0;
        while (game.public.revealed.len() as u8) < 3 {
            let card = game.hidden_round_deck.pop().unwrap();
            game.public.revealed.push(card);
        }
        game.public.round = 3;
        game.public.players[owner].played_cards.push("E010".into());
        game.public.accumulations.insert(Space::Fishing, 2);

        if owner == 0 {
            game.apply(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            })
            .unwrap();
            game.apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        } else {
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            })
            .unwrap();
            game.apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .unwrap();
        }
        let transition = game
            .apply_web_round_boundary(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                &crate::harvest::SimpleHarvestDetails,
            )
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));

        let mut session = Session::new(config).unwrap();
        session.game = game;
        session
    }

    // Human owner: view exposes relocate_farmland_worker_or_food and rejects
    // bad answers atomically.
    let mut food_session = round3_e010_session(0);
    let view = food_session.view()["decision"].clone();
    assert_eq!(view["type"], "returning_home_decision");
    assert_eq!(view["source_card"], "E010");
    assert_eq!(view["op"]["op"], "relocate_farmland_worker_or_food");
    let id = view["decision_id"].as_u64().unwrap();
    let options = view["options"].as_array().unwrap();
    assert!(options.iter().any(|v| v == "fishing"));
    assert!(!options.iter().any(|v| v == "farmland" || v == "forest"));
    let hash_before = food_session.game.state_hash();
    assert!(food_session
        .resolve_decision(&json!({"decision_id": id + 1, "returning_home_response": "food"}))
        .is_err());
    assert!(food_session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": "forest"}))
        .is_err());
    assert!(food_session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": "invalid_choice"}))
        .is_err());
    assert_eq!(food_session.game.state_hash(), hash_before);

    // Food branch: +1 food, clears pending, advances to round 4.
    let food_before = food_session.game.public.players[0].supply.food;
    food_session
        .resolve_decision(&json!({"decision_id": id, "returning_home_response": "food"}))
        .unwrap();
    assert!(!food_session.game.has_pending());
    assert_eq!(food_session.game.public.round, 4);
    assert_eq!(
        food_session.game.public.players[0].supply.food,
        food_before + 1
    );

    // Relocation branch: moves from Farmland to Fishing and collects Fishing pile.
    let mut move_session = round3_e010_session(0);
    let move_id = move_session.view()["decision"]["decision_id"]
        .as_u64()
        .unwrap();
    let move_food_before = move_session.game.public.players[0].supply.food;
    move_session
        .resolve_decision(&json!({"decision_id": move_id, "returning_home_response": "fishing"}))
        .unwrap();
    assert!(!move_session.game.has_pending());
    assert_eq!(move_session.game.public.round, 4);
    assert_eq!(
        move_session.game.public.players[0].supply.food,
        move_food_before + 2
    );

    // Decline branch: 0 food delta, clears pending, advances to round 4.
    let mut decline_session = round3_e010_session(0);
    let decline_id = decline_session.view()["decision"]["decision_id"]
        .as_u64()
        .unwrap();
    let decline_food_before = decline_session.game.public.players[0].supply.food;
    decline_session
        .resolve_decision(&json!({"decision_id": decline_id, "returning_home_response": null}))
        .unwrap();
    assert!(!decline_session.game.has_pending());
    assert_eq!(decline_session.game.public.round, 4);
    assert_eq!(
        decline_session.game.public.players[0].supply.food,
        decline_food_before
    );

    // CPU owner: advance_cpu automatically resolves the CPU's E010 offer so Web play does not stall.
    let mut cpu_session = round3_e010_session(1);
    assert_eq!(cpu_session.game.pending().unwrap().player, 1);
    cpu_session.advance_cpu().unwrap();
    assert!(!cpu_session.game.has_pending());
    assert_eq!(cpu_session.game.public.round, 4);
}

/// A web session with a stone-house E088 owner. Only the resources are
/// injected here; the card is played and the house renovated through ordinary
/// actions by the regression test below.
fn e088_web_session() -> Session {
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
        harvest_spend_done: Vec::new(),
        harvest_spend_choices: Vec::new(),
        clock: crate::game_clock::GameClock::from_preset(
            2,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
    };
    session.game.public.start_player = 0;
    session
}

fn e088_cells(value: &Value) -> Vec<Vec<usize>> {
    serde_json::from_value(value.clone()).expect("fence regions")
}

fn e088_edges(regions: &[Vec<usize>]) -> std::collections::BTreeSet<(u8, u8)> {
    let mut edges = std::collections::BTreeSet::new();
    for cells in regions {
        edges.extend(crate::engine::boundary(cells));
    }
    edges
}

fn e088_tier(decision: &Value, wood: u32) -> Value {
    decision["tiers"]
        .as_array()
        .expect("fence master tiers")
        .iter()
        .find(|tier| tier["wood"] == json!(wood))
        .cloned()
        .expect("the printed tier is offered")
}

#[test]
fn e088_web_owner_chooses_the_exact_fence_layout() {
    let mut session = e088_web_session();
    let owner = &mut session.game.public.players[0];
    owner.played_cards.push("E088".into());
    owner.house = crate::model::House::Stone;
    owner.supply.wood = 5;

    session.game.start_round().unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "fence_master");
    assert_eq!(decision["source_card"], "E088");
    assert_eq!(decision["options"], json!([[3, 4]]));
    let id = decision["decision_id"].as_u64().unwrap();
    let tier = e088_tier(&decision, 3);
    assert_eq!(tier["fences"], 4);
    assert_eq!(tier["cost_wood"], 3, "the printed price is quoted");
    let proposals = tier["proposals"].as_array().cloned().expect("proposals");
    assert!(
        proposals.len() > 1,
        "the owner must be able to pick between several exact layouts"
    );
    assert!(proposals.iter().all(|p| p["cost_wood"] == json!(3)));

    let original = session.game.state_hash();
    for answer in [
        json!({"decision_id":id + 1, "wood":3, "detail":{"Fence":{"pastures":proposals[0]["pastures"]}}}),
        json!({"decision_id":id, "wood":2, "detail":{"Fence":{"pastures":proposals[0]["pastures"]}}}),
        // A build must name the layout: the engine default is not a human choice.
        json!({"decision_id":id, "wood":3}),
        // A layout that does not add the printed four segments is refused.
        json!({"decision_id":id, "wood":3, "detail":{"Fence":{"pastures":[[0, 1, 2, 3]]}}}),
        json!({"decision_id":id, "wood":3, "detail":{"Plow":{"cell":0}}}),
    ] {
        assert!(
            session.resolve_decision(&answer).is_err(),
            "{answer} must fail"
        );
        assert_eq!(
            session.game.state_hash(),
            original,
            "a refusal changes nothing"
        );
    }

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id":id, "wood":null}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.wood, 5);
    assert!(decline.game.public.players[0].fences.is_empty());
    assert!(!decline.game.has_pending());

    // The second offered layout (not the engine's first) is what gets built.
    let chosen = e088_cells(&proposals[1]["pastures"]);
    let expected = e088_edges(&chosen);
    // A second session from the same pause settles the same owner answer.
    let mut replay = session.clone();
    session
        .resolve_decision(&json!({
            "decision_id":id, "wood":3,
            "detail":{"Fence":{"pastures":proposals[1]["pastures"]}}
        }))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(
        player.fences, expected,
        "the owner's own regions are fenced"
    );
    assert_eq!(player.supply.wood, 2);
    assert_eq!(player.pastures.len(), chosen.len());
    assert!(!session.game.has_pending());
    // The recorded resolution carries the exact layout for replay.
    let recorded = json!(crate::engine::RecordedAction::PendingResolution {
        player: 0,
        decision_id: id,
        resolution: crate::pending::PendingResolution::Custom {
            payload: json!(
                crate::round_boundary::RoundBoundaryResolution::BuildFences {
                    wood: 3,
                    detail: Some(Detail::Fence {
                        pastures: chosen.clone(),
                    }),
                }
            ),
        },
        from_resume: true,
    });
    assert!(
        session
            .game
            .log
            .events
            .iter()
            .any(|event| event.kind == "pending_resolution" && event.payload == recorded),
        "the recorded resolution keeps the exact layout"
    );
    assert!(!player
        .round_start_plans
        .plans_by_card_and_round
        .contains_key("E088"));

    let replay_id = replay.view()["decision"]["decision_id"]
        .as_u64()
        .expect("the same decision id");
    assert_eq!(replay_id, id);
    replay
        .resolve_decision(&json!({
            "decision_id":replay_id, "wood":3,
            "detail":{"Fence":{"pastures":proposals[1]["pastures"]}}
        }))
        .unwrap();
    assert_eq!(replay.game.public, session.game.public);

    // Next round the geometry allows the 3-fence tier; the owner still picks.
    session.game.start_round().unwrap();
    let next = session.view()["decision"].clone();
    assert_eq!(next["type"], "fence_master");
    let next_id = next["decision_id"].as_u64().unwrap();
    let tier = e088_tier(&next, 2);
    assert_eq!(tier["fences"], 3);
    let proposals = tier["proposals"].as_array().cloned().expect("proposals");
    let chosen = e088_cells(&proposals[proposals.len() - 1]["pastures"]);
    let before = session.game.public.players[0].fences.clone();
    let expected: std::collections::BTreeSet<(u8, u8)> =
        before.union(&e088_edges(&chosen)).copied().collect();
    session
        .resolve_decision(&json!({
            "decision_id":next_id, "wood":2,
            "detail":{"Fence":{"pastures":proposals[proposals.len() - 1]["pastures"]}}
        }))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.fences, expected);
    assert_eq!(player.supply.wood, 0);
    assert!(!session.game.has_pending());
}

#[test]
fn e088_web_refuses_an_offer_owned_by_another_seat() {
    let mut session = e088_web_session();
    let other = &mut session.game.public.players[1];
    other.played_cards.push("E088".into());
    other.house = crate::model::House::Stone;
    other.supply.wood = 5;
    session.game.start_round().unwrap();
    let pending = session.game.pending().cloned().expect("seat 1's offer");
    assert_eq!(pending.player, 1);
    assert_ne!(session.view()["decision"]["type"], "fence_master");
    let id = pending.id;
    assert!(session
        .resolve_decision(&json!({
            "decision_id":id, "wood":2,
            "detail":{"Fence":{"pastures":[[0]]}}
        }))
        .is_err());
    assert!(session.game.public.players[1].fences.is_empty());
    assert!(session.game.public.players[1]
        .played_cards
        .iter()
        .any(|card| card == "E088"));
}

#[test]
fn e088_web_split_layouts_keep_the_animals_and_quote_the_printed_price() {
    let mut session = e088_web_session();
    let owner = &mut session.game.public.players[0];
    owner.played_cards.push("E088".into());
    owner.house = crate::model::House::Stone;
    owner.supply.wood = 20;
    // One occupied 3x2 pasture and no vacant land: every printed tier has to
    // subdivide it, which needs an explicit animal allocation.
    crate::engine::build_pastures_with_plan(owner, &[vec![2, 3, 4, 7, 8, 9]], None, None).unwrap();
    owner.pastures[0].animal = Some(crate::model::Animal::Sheep);
    owner.pastures[0].quantity = 8;
    for cell in &mut owner.farm {
        if matches!(cell.tile, crate::model::Tile::Empty) {
            cell.tile = crate::model::Tile::Room;
        }
    }
    let fences_before = owner.fences.clone();

    for wood in [2u32, 3] {
        let mut branch = session.clone();
        branch.game.start_round().unwrap();
        let decision = branch.view()["decision"].clone();
        assert_eq!(decision["type"], "fence_master");
        let id = decision["decision_id"].as_u64().unwrap();
        let tier = e088_tier(&decision, wood);
        let printed_fences = tier["fences"].as_u64().expect("printed fences") as usize;
        let proposals = tier["proposals"].as_array().cloned().expect("proposals");
        let split = proposals
            .iter()
            .find(|proposal| !proposal["occupancy"].is_null())
            .expect("the split offers its animal allocation");
        assert_eq!(split["cost_wood"], json!(wood));
        let chosen = e088_cells(&split["pastures"]);
        branch
            .resolve_decision(&json!({
                "decision_id":id, "wood":wood,
                "detail":{"FenceDetailed":{
                    "pastures":split["pastures"],
                    "occupancy":split["occupancy"],
                }}
            }))
            .unwrap();
        let player = &branch.game.public.players[0];
        assert!(fences_before.is_subset(&player.fences));
        assert_eq!(
            player.fences.len(),
            fences_before.len() + printed_fences,
            "the printed number of fences for this tier"
        );
        assert_eq!(player.animal_count(crate::model::Animal::Sheep), 8);
        assert!(player.pastures.len() > 1);
        for pasture in &player.pastures {
            assert!(pasture.quantity <= player.pasture_capacity(pasture));
        }
        let chosen_edges = e088_edges(&chosen);
        assert!(
            chosen_edges.is_subset(&player.fences),
            "the split uses the owner's regions"
        );
        assert!(!branch.game.has_pending());
    }
}

fn before_web_baking(owner: usize, last: bool, fences: bool) -> Session {
    use crate::cards::{verified_band_c_cards, verified_basic_card_set, CardKind};
    let mut set = verified_basic_card_set(2).unwrap();
    if set.definition("C061").is_none() {
        let card = verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C061")
            .unwrap();
        set.definitions.push(card);
    }
    let mut hands = vec![Vec::new(), Vec::new()];
    if fences {
        if set.definition("B026").is_none() {
            set.definitions
                .push(crate::cards::per_card_generated::b026::card_definition());
        }
        if set.definition("A030").is_none() {
            let card = crate::cards::verified_band_a_cards()
                .into_iter()
                .find(|card| card.id == "A030")
                .unwrap();
            set.definitions.push(card);
        }
        hands[owner].extend(["A030".to_owned(), "B026".to_owned()]);
    } else {
        hands[owner].push("C061".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            !["C061", "A030", "B026"].contains(&card.id.as_str()) && card.kind == kind
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == owner && kind == CardKind::MinorImprovement {
                6 - usize::from(fences)
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 0xA030,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, owner).unwrap();
    let mut work = |space, detail| game.apply(Action { space, detail }).unwrap();
    let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
    if fences {
        work(Space::MeetingPlace, minor("A030"));
        work(Space::Fishing, Detail::None);
        work(Space::GrainSeeds, Detail::None);
        work(Space::DayLaborer, Detail::None);
        work(Space::MeetingPlace, minor("B026"));
        work(Space::Fishing, Detail::None);
        work(Space::GrainSeeds, Detail::None);
        work(Space::DayLaborer, Detail::None);
        work(Space::Forest, Detail::None);
    } else {
        work(Space::ClayPit, Detail::None);
        work(Space::Fishing, Detail::None);
        work(Space::MeetingPlace, minor("C061"));
        work(Space::Forest, Detail::None);
        work(Space::GrainSeeds, Detail::None);
        work(Space::Fishing, Detail::None);
        work(Space::DayLaborer, Detail::None);
        work(Space::Forest, Detail::None);
        work(Space::GrainSeeds, Detail::None);
    }
    work(Space::Fishing, Detail::None);
    work(Space::ClayPit, Detail::None);
    if last {
        work(Space::MeetingPlace, Detail::None);
        work(Space::Fishing, Detail::None);
    } else {
        work(Space::Forest, Detail::None);
    }
    work(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: crate::model::Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    work(Space::Forest, Detail::None);
    assert_eq!(game.public.active_player, owner);
    assert_eq!(game.will_harvest_after_work(), last);
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
}

fn web_exchange_bake_action() -> Action {
    Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    }
}

#[test]
fn c061_live_exchange_replays_and_rejects_changed_terms() {
    let mut session = before_web_baking(0, false, false);
    session.play(&json!(web_exchange_bake_action())).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "C061");
    let save = session.export_save().unwrap();
    let mut changed = session.game.clone();
    let PendingKind::AfterBakeBreadOptionalExchange { bonus_points, .. } =
        &mut changed.pending.as_mut().unwrap().kind
    else {
        panic!("expected an exchange");
    };
    *bonus_points += 1;
    assert!(Game::load_json(&changed.save_json().unwrap()).is_err());
    for confirmed in [false, true] {
        session.import_save(&save).unwrap();
        assert_eq!(session.view()["decision"], offer);
        session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"confirmed":confirmed}))
            .unwrap();
        let player = &session.game.public.players[0];
        assert_eq!(player.bonus_points, i32::from(confirmed));
        assert_eq!(player.supply.grain, u32::from(!confirmed));
    }
}

#[test]
fn final_bake_allows_cancel_and_cpu_declines_exchange_and_fences_before_harvest() {
    for (owner, fences) in [(0, false), (1, false), (1, true)] {
        let mut session = before_web_baking(owner, true, fences);
        let before = session.game.public.clone();
        if owner == 0 {
            let action = json!(web_exchange_bake_action());
            session.play(&action).unwrap();
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["cancellable"], true);
            assert!(session.export_save().is_err());
            session
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"cancel":true}))
                .unwrap();
            assert_eq!(session.game.public, before);
            session.play(&action).unwrap();
            let id = session.view()["decision"]["decision_id"].clone();
            session
                .resolve_decision(&json!({"decision_id":id,"confirmed":true}))
                .unwrap();
        } else {
            session.queue_or_apply(web_exchange_bake_action()).unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("manual feeding must follow baking");
        };
        if fences {
            let HarvestWork::PostWorkSequence { answers, .. } = work else {
                panic!("expected the CPU baking sequence");
            };
            assert_eq!(
                answers.as_slice(),
                &[
                    PendingResolution::AfterBakeBreadOptionalExchange { confirmed: false },
                    PendingResolution::AfterWorkerBuildFencesReplacement { detail: None },
                ]
            );
        }
        let preview = work.preview(&session.game, None).unwrap();
        assert_eq!(preview.players[owner].supply.grain, owner as u32);
        assert_eq!(session.game.public, before);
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
        assert_eq!(
            session.game.public.players[owner].bonus_points,
            i32::from(owner == 0)
        );
        let save = session.export_save().unwrap();
        session.import_save(&save).unwrap();
    }
}

fn a030_web_session() -> Session {
    use crate::cards::{verified_basic_card_set, CardKind};

    let mut set = verified_basic_card_set(2).expect("basic set");
    if set.definition("A030").is_none() {
        if let Some(a030) = crate::cards::verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A030")
        {
            set.definitions.push(a030);
        }
    }
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::MinorImprovement && d.id != "A030")
        .map(|d| d.id.clone())
        .collect();
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::Occupation)
        .map(|d| d.id.clone())
        .collect();
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[0].extend(minors[0..7].iter().cloned());
    hands[1].extend(minors[7..14].iter().cloned());
    hands[0].extend(occupations[0..7].iter().cloned());
    hands[1].extend(occupations[7..14].iter().cloned());

    // Seed 0xA030 reveals Grain Utilization in round 1 (same fixture as the
    // per-card A030 tests); seat 0 owns A030 and a Fireplace 2 to bake with.
    let config = Config {
        players: 2,
        seed: 0xA030,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0)
        .expect("game setup");
    game.public.players[0].played_cards.push("A030".into());
    game.public.players[0]
        .improvements
        .push(crate::model::Improvement::Fireplace2);
    game.public.players[0].supply.grain = 2;

    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
}

#[test]
fn a030_web_after_bake_exchange_offer_can_confirm_or_decline() {
    for accepted in [false, true] {
        let mut session = a030_web_session();
        session
            .play(&json!({"space":Space::GrainUtilization,"detail":Detail::Sow { plantings: vec![], bake: 1 }}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "after_bake_bread_optional_exchange");
        assert_eq!(offer["source_card"], "A030");
        assert_eq!(offer["cancellable"], false);
        assert_eq!(offer["give"], "grain");
        assert_eq!(offer["give_amount"], 1);
        assert_eq!(offer["receive"], "food");
        assert_eq!(offer["receive_amount"], 2);
        assert_eq!(offer["bonus_points"], 1);
        let id = offer["decision_id"].as_u64().unwrap();
        // Malformed answers are rejected without consuming the offer.
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"confirmed":true}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"confirmed":true,"extra":1}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);

        let grain_at_offer = session.game.public.players[0].supply.grain;
        let food_at_offer = session.game.public.players[0].supply.food;
        let bonus_at_offer = session.game.public.players[0].bonus_points;
        session
            .resolve_decision(&json!({"decision_id":id,"confirmed":accepted}))
            .unwrap();
        assert!(session.view()["decision"].is_null());
        let owner = &session.game.public.players[0];
        if accepted {
            assert_eq!(owner.supply.grain, grain_at_offer - 1);
            assert_eq!(owner.supply.food, food_at_offer + 2);
            assert_eq!(owner.bonus_points, bonus_at_offer + 1);
        } else {
            assert_eq!(owner.supply.grain, grain_at_offer);
            assert_eq!(owner.supply.food, food_at_offer);
            assert_eq!(owner.bonus_points, bonus_at_offer);
        }
    }
}

fn d066_web_session() -> Session {
    use crate::cards::{verified_basic_card_set, CardKind};
    use crate::pending::Transition;
    use std::collections::BTreeMap;

    let mut set = verified_basic_card_set(2).expect("basic set");
    if set.definition("D066").is_none() {
        if let Some(d066) = crate::cards::verified_band_d_cards()
            .into_iter()
            .find(|card| card.id == "D066")
        {
            set.definitions.push(d066);
        }
    }
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::MinorImprovement && d.id != "D066")
        .map(|d| d.id.clone())
        .collect();
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::Occupation)
        .map(|d| d.id.clone())
        .collect();
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[0].extend(minors[0..7].iter().cloned());
    hands[1].extend(minors[7..14].iter().cloned());
    hands[0].extend(occupations[0..7].iter().cloned());
    hands[1].extend(occupations[7..14].iter().cloned());

    let config = Config {
        players: 2,
        seed: 0xA030,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0)
        .expect("game setup");
    game.public.players[0].played_cards.push("D066".into());
    game.public.players[0].supply.clay = 1;

    // The typed BeforeBakeBreadOptionalExchange decision is raised by the
    // dispatcher (resolve.rs handle_bake_bread_optional_exchange); fire it
    // directly, as tests/card_events_dispatch_bake_bread.rs does, and stamp
    // the hash the resume path validates.
    let occupants: BTreeMap<Space, Vec<usize>> = BTreeMap::new();
    let transition = crate::card_events::dispatch_before_bake_bread(
        game.card_set.card_set(),
        0,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        &game.public.used,
        &occupants,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let hash = game.state_hash();
    game.pending
        .as_mut()
        .expect("D066 before-bake offer")
        .state_hash_before = hash;

    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
}

#[test]
fn d066_web_before_bake_exchange_offer_can_confirm_or_decline() {
    for accepted in [false, true] {
        let mut session = d066_web_session();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "before_bake_bread_optional_exchange");
        assert_eq!(offer["source_card"], "D066");
        assert_eq!(offer["cancellable"], false);
        assert_eq!(offer["give"], "clay");
        assert_eq!(offer["give_amount"], 1);
        assert_eq!(offer["receive"], "grain");
        assert_eq!(offer["receive_amount"], 1);
        assert_eq!(offer["bonus_points"], 0);
        let id = offer["decision_id"].as_u64().unwrap();
        // Malformed answers are rejected without consuming the offer.
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"confirmed":true}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"confirmed":true,"extra":1}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);

        let grain_at_offer = session.game.public.players[0].supply.grain;
        let clay_at_offer = session.game.public.players[0].supply.clay;
        session
            .resolve_decision(&json!({"decision_id":id,"confirmed":accepted}))
            .unwrap();
        assert!(session.view()["decision"].is_null());
        let owner = &session.game.public.players[0];
        if accepted {
            assert_eq!(owner.supply.clay, clay_at_offer - 1);
            assert_eq!(owner.supply.grain, grain_at_offer + 1);
        } else {
            assert_eq!(owner.supply.clay, clay_at_offer);
            assert_eq!(owner.supply.grain, grain_at_offer);
        }
    }
}

fn d051_real_r4_archway_ready_game() -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Archway, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    game
}

fn d051_real_r4_archway_web_session() -> Session {
    let mut game = d051_real_r4_archway_ready_game();
    for space in [Space::Archway, Space::Fishing, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Forest,
        detail: Detail::None
    }));
    session
}

#[test]
fn d051_normal_web_archway_editor_and_session_agree_on_no_detail_action() {
    // The embedded HTML must open a no-detail editor for this actual
    // card space, rather than throwing "unsupported action" after opening.
    let fields = INDEX
        .split_once("function workFields(space,hints)")
        .unwrap()
        .1;
    let no_detail = fields
        .split_once("const none=[")
        .unwrap()
        .1
        .split_once("];")
        .unwrap()
        .0;
    assert!(no_detail.split(',').any(|space| space == "\"archway\""));
    let detail = INDEX.split_once("function workDetail(space)").unwrap().1;
    assert!(detail.contains("case \"archway\":return \"None\";"));

    // Use that same payload on a real legally played D051 in its ordinary
    // work window. The relocation tests below reuse this exact setup.
    let game = d051_real_r4_archway_ready_game();
    let food = game.public.players[0].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.view()["legal"]
        .as_array()
        .unwrap()
        .contains(&json!("archway")));
    session
        .play(&json!({"space": "archway", "detail": "None"}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.food, food + 1);
    assert_eq!(session.game.public.workers_placed[0], 1);
    assert_eq!(session.view()["public"]["space_occupants"]["archway"], 1);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_ordinary_web_archway_before_r4_manual_harvest_preserves_actual_worker() {
    use crate::model::Tile;
    let mut session = d051_real_r4_archway_web_session();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let options = offer["options"].as_array().unwrap();
    let (index, chosen) = options
        .iter()
        .enumerate()
        .find(|(_, option)| option["space"] == "farmland")
        .unwrap();
    let cell = chosen["detail"]["Plow"]["cell"].as_u64().unwrap() as usize;
    let before = session.game.public.clone();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"d051_archway":index}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"d051_archway":options.len()}))
        .is_err());
    assert_eq!(session.game.public, before);
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":accepted.then_some(index)}))
            .unwrap();
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            matches!(
                branch.game.public.players[0].farm[cell].tile,
                Tile::Field { .. }
            ),
            accepted
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            matches!(
                branch.game.public.players[0].farm[cell].tile,
                Tile::Field { .. }
            ),
            accepted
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
fn d051_ordinary_web_archway_builds_two_stables_before_manual_harvest() {
    let mut session = d051_real_r4_archway_web_session();
    let offer = session.view()["decision"].clone();
    let id = offer["decision_id"].as_u64().unwrap();
    assert_eq!(offer["type"], "d051_archway");
    let hints = offer["build_hints"]["stable_cells"].as_array().unwrap();
    assert!(hints.contains(&json!(9)) && hints.contains(&json!(10)));
    let before = session.game.public.clone();
    let invalid = Detail::Build {
        rooms: vec![],
        stables: vec![9, 9],
    };
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_build":invalid}))
        .is_err());
    let build = Detail::Build {
        rooms: vec![],
        stables: vec![9, 10],
    };
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"d051_archway_build":build}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_build":build,"d051_archway":null}))
        .is_err());
    assert_eq!(session.game.public, before);
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_build":build}))
        .unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(
        session.game.public.players[0].supply.wood,
        before.players[0].supply.wood - 4
    );
    assert!(
        session.game.public.players[0].farm[9].stable
            && session.game.public.players[0].farm[10].stable
    );
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_ordinary_web_archway_places_actual_sheep_before_manual_harvest() {
    use crate::engine::AnimalPlan;
    let mut session = d051_real_r4_archway_web_session();
    let offer = session.view()["decision"].clone();
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(offer["animal_markets"]
        .as_array()
        .unwrap()
        .contains(&json!(Space::SheepMarket)));
    let quantity = session.game.public.animal_accumulations[&Space::SheepMarket];
    assert!(quantity >= 1);
    let mut plan = AnimalPlan::discard_all(Animal::Sheep, quantity - 1);
    plan.pet = true;
    let mut wrong = plan.clone();
    wrong.animal = Animal::Boar;
    let before = session.game.public.clone();
    let answer = |decision_id, plan| {
        json!({"decision_id":decision_id,"d051_archway_animal":
        Action {space:Space::SheepMarket,detail:Detail::Animals(plan)}})
    };
    assert!(session.resolve_decision(&answer(id, wrong)).is_err());
    assert!(session
        .resolve_decision(&answer(id + 1, plan.clone()))
        .is_err());
    assert_eq!(session.game.public, before);
    session.resolve_decision(&answer(id, plan)).unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.players[0].pet, Some(Animal::Sheep));
    assert!(!session
        .game
        .public
        .animal_accumulations
        .contains_key(&Space::SheepMarket));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(session.game.public.players[0].pet, Some(Animal::Sheep));
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_three_player_archway_web_market_quotes_both_resources() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(3, true);
    let mut hands = vec![vec!["D051".to_owned()], Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Hollow, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Grove, Detail::None),
        (Space::Archway, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Grove,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let options = offer["options"].as_array().unwrap();
    let before = session.game.public.clone();
    let market: Vec<_> = options
        .iter()
        .enumerate()
        .filter(|(_, option)| option["space"] == "resource_market")
        .collect();
    assert_eq!(market.len(), 2);
    for good in [Good::Reed, Good::Stone] {
        let expected = json!(Detail::MarketChoice(good));
        let index = market
            .iter()
            .find(|(_, option)| option["detail"] == expected)
            .unwrap()
            .0;
        let mut branch = session.clone();
        assert!(branch
            .resolve_decision(&json!({"decision_id":id+1,"d051_archway":index}))
            .is_err());
        assert_eq!(branch.game.public, before);
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        let stock = &branch.game.public.players[0].supply;
        let old = &before.players[0].supply;
        assert_eq!(stock.reed, old.reed + u32::from(good == Good::Reed));
        assert_eq!(stock.stone, old.stone + u32::from(good == Good::Stone));
        assert_eq!(stock.food, old.food + 1);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_ordinary_web_archway_builds_actual_pasture_before_manual_harvest() {
    let mut session = d051_real_r4_archway_web_session();
    let offer = session.view()["decision"].clone();
    let id = offer["decision_id"].as_u64().unwrap();
    assert_eq!(offer["type"], "d051_archway");
    assert!(!offer["fence_hints"]["proposals"]
        .as_array()
        .unwrap()
        .is_empty());
    let before = session.game.public.clone();
    assert!(before.players[0].supply.wood >= 4);
    let fence = Detail::Fence {
        pastures: vec![vec![4]],
    };
    let invalid = Detail::Fence {
        pastures: vec![vec![4], vec![4]],
    };
    for input in [
        json!({"decision_id":id+1,"d051_archway_fence":fence}),
        json!({"decision_id":id,"d051_archway_fence":invalid}),
        json!({"decision_id":id,"d051_archway_fence":fence,"d051_archway":null}),
    ] {
        assert!(session.resolve_decision(&input).is_err());
        assert_eq!(session.game.public, before);
    }
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_fence":fence}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(
        session.game.public.players[0].supply.wood,
        before.players[0].supply.wood - 4
    );
    assert_eq!(
        session.game.public.players[0].fences.len(),
        before.players[0].fences.len() + 4
    );
    assert!(matches!(
        session.game.public.players[0].farm[4].tile,
        crate::model::Tile::Pasture { .. }
    ));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_web_archway_sows_before_field_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Tile};
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Archway, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Archway, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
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
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    assert_eq!(offer["sow_available"], true);
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let grain = before.players[0].supply.grain;
    assert!(grain >= 1);
    let plant = Plant {
        cell: 2,
        crop: Crop::Grain,
        extra: false,
    };
    let detail = Detail::Sow {
        plantings: vec![plant.clone()],
        bake: 0,
    };
    for input in [
        json!({"decision_id":id+1,"d051_archway_sow":detail}),
        json!({"decision_id":id,"d051_archway_sow":Detail::Sow {plantings:vec![plant.clone(),plant.clone()],bake:0}}),
        json!({"decision_id":id,"d051_archway_sow":Detail::Sow {plantings:vec![plant.clone()],bake:1}}),
    ] {
        assert!(session.resolve_decision(&input).is_err());
        assert_eq!(session.game.public, before);
    }
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_sow":detail}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.players[0].supply.grain, grain - 1);
    assert!(matches!(
        session.game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    ));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert!(matches!(
        session.game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    ));
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_web_archway_cultivation_plows_and_sows_before_r13_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Tile};
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 3..=12 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::GrainSeeds,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 13);
    for space in [Space::Archway, Space::Forest, Space::GrainSeeds] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let grain = before.players[0].supply.grain;
    assert!(grain >= 1);
    for sowed in [false, true] {
        let detail = Detail::Cultivate {
            plow: Some(2),
            plantings: if sowed {
                vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }]
            } else {
                vec![]
            },
        };
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == "cultivation" && option["detail"] == json!(detail)
            })
            .expect("actual ordinary cultivation option");
        let mut branch = session.clone();
        assert!(branch
            .resolve_decision(&json!({"decision_id":id+1,"d051_archway":index}))
            .is_err());
        assert_eq!(branch.game.public, before);
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            branch.game.public.players[0].supply.grain,
            grain - u32::from(sowed)
        );
        assert!(matches!(branch.game.public.players[0].farm[2].tile,
            Tile::Field { crop, remaining } if crop == sowed.then_some(Crop::Grain) && remaining == if sowed {3} else {0}));
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        assert!(
            matches!(fed.players[0].farm[2].tile, Tile::Field { remaining, .. } if remaining == if sowed {2} else {0})
        );
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 14);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_renovates_before_r7_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::House;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 3..=6 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 7);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    assert_eq!(before.players[0].house, House::Wood);
    let detail = Detail::Renovate {
        bonus_improvement: None,
        instant_bake: 0,
        pastures: vec![],
    };
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| {
            option["space"] == "house_redevelopment" && option["detail"] == json!(detail)
        })
        .expect("ordinary House Redevelopment");
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"d051_archway":index}))
        .is_err());
    assert_eq!(session.game.public, before);
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.players[0].house, House::Clay);
    assert_eq!(
        session.game.public.players[0].supply.clay,
        before.players[0].supply.clay - 2
    );
    assert_eq!(
        session.game.public.players[0].supply.reed,
        before.players[0].supply.reed - 1
    );
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 8);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_web_archway_farm_redevelopment_renovates_and_fences_before_final_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::House;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 3..=13 {
        assert_eq!(game.public.round, round);
        let (first, other) = if round <= 5 {
            (Space::ClayPit, Space::Forest)
        } else {
            (Space::Forest, Space::ClayPit)
        };
        for space in [first, other, Space::DayLaborer, Space::Fishing] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 14);
    for space in [Space::Archway, Space::ClayPit, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    assert_eq!(before.players[0].house, House::Wood);
    assert!(before.players[0].supply.wood >= 4);
    let detail = Detail::Renovate {
        bonus_improvement: None,
        instant_bake: 0,
        pastures: vec![],
    };
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| {
            option["space"] == "farm_redevelopment" && option["detail"] == json!(detail)
        })
        .expect("ordinary Farm Redevelopment decline fencing");
    assert!(!offer["redevelopment_hints"]["proposals"]
        .as_array()
        .unwrap()
        .is_empty());
    let fence = Detail::Fence {
        pastures: vec![vec![4]],
    };
    assert!(session
        .resolve_decision(
            &json!({"decision_id":id,"d051_archway_redevelopment":fence,"d051_archway":index})
        )
        .is_err());
    assert_eq!(session.game.public, before);
    for fenced in [false, true] {
        let mut branch = session.clone();
        let answer = if fenced {
            json!({"decision_id":id,"d051_archway_redevelopment":fence})
        } else {
            json!({"decision_id":id,"d051_archway":index})
        };
        branch.resolve_decision(&answer).unwrap();
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.house, House::Clay);
        assert_eq!(owner.supply.clay, before.players[0].supply.clay - 2);
        assert_eq!(owner.supply.reed, before.players[0].supply.reed - 1);
        assert_eq!(
            owner.supply.wood,
            before.players[0].supply.wood - 4 * u32::from(fenced)
        );
        assert_eq!(
            owner.fences.len(),
            before.players[0].fences.len() + 4 * usize::from(fenced)
        );
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert!(branch.game.public.finished);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_bakes_with_owned_fireplace_before_r7_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::BakeAllocation;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 5..=6 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::GrainSeeds,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 7);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    assert_eq!(offer["bake_available"], true);
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let good = BakeAllocation {
        improvement: Improvement::Fireplace2,
        grain: 1,
    };
    let correct = Detail::SowDetailed {
        plantings: vec![],
        baking: vec![good.clone()],
    };
    let wrong = Detail::SowDetailed {
        plantings: vec![],
        baking: vec![BakeAllocation {
            improvement: Improvement::ClayOven,
            grain: 1,
        }],
    };
    for input in [
        json!({"decision_id":id+1,"d051_archway_bake":correct}),
        json!({"decision_id":id,"d051_archway_bake":wrong}),
        json!({"decision_id":id,"d051_archway_bake":Detail::SowDetailed {plantings:vec![],baking:vec![good.clone(),good.clone()]}}),
    ] {
        assert!(session.resolve_decision(&input).is_err());
        assert_eq!(session.game.public, before);
    }
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_bake":correct}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.grain, before.players[0].supply.grain - 1);
    assert_eq!(owner.supply.food, before.players[0].supply.food + 2);
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 8);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_web_archway_growth_ordinary_minor_or_decline() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;
    let set = card_set_for_game(2, true);
    let featured = ["D051", "D066"];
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
            (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::FamilyGrowthWithRoom))
                .then_some(game)
        })
        .expect("R5 Family Growth");
    let room = 1; // same initial farm site as the existing genuine D051 growth regression
    for (seat, space, detail) in [
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (0, Space::ReedBank, Detail::None),
        (1, Space::DayLaborer, Detail::None),
        (0, Space::ClayPit, Detail::None),
        (1, Space::Forest, Detail::None),
        (
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (0, Space::Forest, Detail::None),
        (1, Space::Fishing, Detail::None),
        (0, Space::ReedBank, Detail::None),
        (1, Space::DayLaborer, Detail::None),
        (
            0,
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![room],
                stables: vec![],
            },
        ),
        (1, Space::Forest, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (0, Space::Archway, Detail::None),
        (1, Space::Forest, Detail::None),
        (0, Space::DayLaborer, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].rooms(), 3);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let options = offer["options"].as_array().unwrap();
    for bought in [false, true] {
        let detail = if bought {
            Detail::GrowWithMinor {
                card_id: "D066".into(),
            }
        } else {
            Detail::None
        };
        let index = options
            .iter()
            .position(|o| {
                o["space"] == json!(Space::FamilyGrowthWithRoom) && o["detail"] == json!(detail)
            })
            .expect("genuine growth option");
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        assert_eq!(branch.game.public.round, 6);
        assert_eq!(branch.game.public.players[0].family, 3);
        assert_eq!(branch.game.public.work_quota[0], 3);
        assert_eq!(
            branch.game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D066"),
            bought
        );
        assert_eq!(
            branch.game.cards.hands[0].iter().any(|id| id == "D066"),
            !bought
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
fn d051_actual_web_archway_house_redevelopment_major_minor_or_decline() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::House;
    let set = card_set_for_game(2, true);
    let featured = ["D051", "D066", "A109"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A109".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 4..=6 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 7);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    for (detail, major, minor) in [
        (
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
            false,
            false,
        ),
        (
            Detail::Renovate {
                bonus_improvement: Some(Improvement::Fireplace2),
                instant_bake: 0,
                pastures: vec![],
            },
            true,
            false,
        ),
        (
            Detail::RenovateAndPlayMinor {
                card_id: "D066".into(),
                pastures: vec![],
            },
            false,
            true,
        ),
    ] {
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == "house_redevelopment" && option["detail"] == json!(detail)
            })
            .expect("native House Redevelopment option");
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.house, House::Clay);
        assert_eq!(
            owner.supply.clay,
            before.players[0].supply.clay - 2 - 2 * u32::from(major)
        );
        assert_eq!(owner.supply.reed, before.players[0].supply.reed - 1);
        assert_eq!(
            owner.supply.food,
            before.players[0].supply.food + 3 * u32::from(minor)
        );
        assert_eq!(owner.improvements.contains(&Improvement::Fireplace2), major);
        assert_eq!(owner.played_cards.iter().any(|id| id == "D066"), minor);
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_day_laborer_a114_owner_crop() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "A114"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A114".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 4..=6 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 7);
    for space in [Space::Archway, Space::Forest, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    for good in [Good::Grain, Good::Vegetable] {
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == "day_laborer"
                    && option["detail"] == json!(Detail::DayLaborerGain(good))
            })
            .expect("both native A114 crop choices");
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        let stock = &branch.game.public.players[0].supply;
        assert_eq!(stock.food, before.players[0].supply.food + 2);
        assert_eq!(
            stock.grain,
            before.players[0].supply.grain + u32::from(good == Good::Grain)
        );
        assert_eq!(
            stock.vegetable,
            before.players[0].supply.vegetable + u32::from(good == Good::Vegetable)
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_quarries_and_traveling_players() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(4, true);
    let featured = ["D051", "D105"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "D105".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (0, Space::Hollow, Detail::None),
        (1, Space::DayLaborer, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
        (
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (1, Space::Fishing, Detail::None),
        (2, Space::Forest, Detail::None),
        (3, Space::ReedBank, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Hollow, Detail::None),
        (2, Space::Copse, Detail::None),
        (3, Space::Grove, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 3..=10 {
        assert_eq!(game.public.round, round);
        for (i, space) in [
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::ReedBank,
            Space::DayLaborer,
            Space::Hollow,
            Space::Copse,
            Space::Grove,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(game.public.active_player, i % 4);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 11);
    for (i, space) in [
        Space::Archway,
        Space::Fishing,
        Space::Forest,
        Space::ReedBank,
        Space::DayLaborer,
        Space::Hollow,
        Space::Copse,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(game.public.active_player, i % 4);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Grove,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    for (space, good, quarry) in [
        (Space::WesternQuarry, Good::Stone, true),
        (Space::EasternQuarry, Good::Stone, true),
        (Space::TravelingPlayers, Good::Food, false),
    ] {
        let amount = before.accumulations[&space];
        assert!(amount > 0);
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == json!(space) && option["detail"] == json!(Detail::None)
            })
            .expect("unoccupied ordinary accumulation site");
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        let stock = &branch.game.public.players[0].supply;
        let old = &before.players[0].supply;
        assert_eq!(stock.get(good), old.get(good) + amount);
        assert_eq!(stock.grain, old.grain + u32::from(quarry));
        assert_eq!(
            branch
                .game
                .public
                .accumulations
                .get(&space)
                .copied()
                .unwrap_or(0),
            0
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 12);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_hearth_payment_or_fireplace_exchange() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::PurchaseMode;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 5..=8 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 9);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    assert!(before.players[0].supply.clay >= 4);
    for exchanged in [false, true] {
        let mode = if exchanged {
            PurchaseMode::Exchange(Improvement::Fireplace2)
        } else {
            PurchaseMode::Pay
        };
        let detail = Detail::BuyWithMode {
            improvement: Improvement::Hearth4,
            instant_baking: vec![],
            mode,
        };
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == "major_improvement" && option["detail"] == json!(detail)
            })
            .expect("both explicit legal Hearth acquisition modes");
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert!(owner.improvements.contains(&Improvement::Hearth4));
        assert_eq!(
            owner.improvements.contains(&Improvement::Fireplace2),
            !exchanged
        );
        assert_eq!(
            branch
                .game
                .public
                .improvement_market
                .contains(&Improvement::Fireplace2),
            exchanged
        );
        assert_eq!(
            owner.supply.clay,
            before.players[0].supply.clay - 4 * u32::from(!exchanged)
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 10);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_cultivation_sows_existing_field_without_plow() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Tile};
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 3..=12 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::GrainSeeds,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 13);
    for space in [Space::Archway, Space::Forest, Space::GrainSeeds] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let grain = before.players[0].supply.grain;
    assert!(grain >= 1);
    assert!(matches!(
        before.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));
    let fields = before.players[0].farm_fields();
    let detail = Detail::Cultivate {
        plow: None,
        plantings: vec![Plant {
            cell: 2,
            crop: Crop::Grain,
            extra: false,
        }],
    };
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["space"] == "cultivation" && option["detail"] == json!(detail))
        .expect("legal sow-only on an existing field");
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.players[0].farm_fields(), fields);
    assert_eq!(session.game.public.players[0].supply.grain, grain - 1);
    assert!(matches!(
        session.game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    ));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    assert!(matches!(
        fed.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    ));
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 14);
    assert_eq!(session.game.public.players[0].farm_fields(), fields);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_web_archway_renovation_and_hearth_payment_or_exchange() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::PurchaseMode;
    use crate::model::House;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 5..=10 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 11);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    assert!(before.players[0].supply.clay >= 6);
    assert!(before.players[0].supply.reed >= 1);
    for exchanged in [false, true] {
        let mode = if exchanged {
            PurchaseMode::Exchange(Improvement::Fireplace2)
        } else {
            PurchaseMode::Pay
        };
        let detail = Detail::RenovateDetailed {
            bonus_improvement: Some(Improvement::Hearth4),
            instant_baking: vec![],
            purchase_mode: mode,
            pastures: vec![],
            occupancy: None,
        };
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == "house_redevelopment" && option["detail"] == json!(detail)
            })
            .expect("both explicit legal Hearth acquisition modes");
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.house, House::Clay);
        assert_eq!(owner.supply.reed, before.players[0].supply.reed - 1);
        assert!(owner.improvements.contains(&Improvement::Hearth4));
        assert_eq!(
            owner.improvements.contains(&Improvement::Fireplace2),
            !exchanged
        );
        assert_eq!(
            branch
                .game
                .public
                .improvement_market
                .contains(&Improvement::Fireplace2),
            exchanged
        );
        assert_eq!(
            owner.supply.clay,
            before.players[0].supply.clay - 2 - 4 * u32::from(!exchanged)
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 12);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_web_archway_sows_and_bakes_in_one_relocated_action() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::BakeAllocation;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 5..=6 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::GrainSeeds,
            Space::Forest,
            Space::DayLaborer,
            Space::Fishing,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 7);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    assert_eq!(offer["sow_and_bake_available"], true);
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let good = BakeAllocation {
        improvement: Improvement::Fireplace2,
        grain: 1,
    };
    let correct = Detail::SowDetailed {
        plantings: vec![Plant {
            cell,
            crop: crate::model::Crop::Grain,
            extra: false,
        }],
        baking: vec![good.clone()],
    };
    let wrong = Detail::SowDetailed {
        plantings: vec![Plant {
            cell,
            crop: crate::model::Crop::Grain,
            extra: false,
        }],
        baking: vec![BakeAllocation {
            improvement: Improvement::ClayOven,
            grain: 1,
        }],
    };
    for input in [
        json!({"decision_id":id+1,"d051_archway_sow_and_bake":correct}),
        json!({"decision_id":id,"d051_archway_sow_and_bake":wrong}),
        json!({"decision_id":id,"d051_archway_sow_and_bake":Detail::SowDetailed {plantings:vec![Plant {cell,crop:crate::model::Crop::Grain,extra:false}],baking:vec![good.clone(),good.clone()]}}),
    ] {
        assert!(session.resolve_decision(&input).is_err());
        assert_eq!(session.game.public, before);
    }
    session
        .resolve_decision(&json!({"decision_id":id,"d051_archway_sow_and_bake":correct}))
        .unwrap();
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.grain, before.players[0].supply.grain - 2);
    assert_eq!(owner.supply.food, before.players[0].supply.food + 2);
    assert!(matches!(
        owner.farm[cell].tile,
        crate::model::Tile::Field {
            crop: Some(crate::model::Crop::Grain),
            remaining: 3
        }
    ));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 8);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_cpu_archway_uses_profitable_native_resource_action() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let mut hands = vec![Vec::new(), vec!["D051".to_owned()]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D051");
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    let work = |g: &mut Game, space, detail| g.apply(Action { space, detail }).unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::Archway, Space::Forest, Space::DayLaborer] {
        work(&mut game, space, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
    let pending = session.game.pending().expect("real CPU Archway");
    assert_eq!(pending.player, 1);
    let before = session.game.public.clone();
    let PendingResolution::Custom { payload } =
        cpu_d051_archway_choice(&session.game, pending).unwrap()
    else {
        panic!("CPU answer")
    };
    assert_eq!(payload["action"], "accept");
    assert_eq!(payload["space"], json!(Space::ReedBank));
    let reeds = before.accumulations[&Space::ReedBank];
    assert!(reeds > 0);
    session.advance_cpu().unwrap();
    assert_eq!(
        session.game.public.players[1].supply.reed,
        before.players[1].supply.reed + reeds
    );
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn d051_actual_archway_day_laborer_preserves_b091_optional_child() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "B091"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Archway, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 1);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("actual Archway returning-home offer")
    };
    assert_eq!(offer.player, 0);
    assert!(crate::returning_home::is_archway_offer(&offer));
    let before = game.public.clone();
    let mut web = Session::new(game.config.clone()).unwrap();
    web.game = game.clone();
    let view = web.view()["decision"].clone();
    let index = view["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["space"] == "day_laborer")
        .expect("legal Day Laborer destination is visible");
    web.resolve_decision(&json!({"decision_id":view["decision_id"],"d051_archway":index}))
        .unwrap();
    let plow = web.view()["decision"].clone();
    assert_eq!(plow["type"], "archway_b091_plow");
    let before_answer = web.game.public.clone();
    assert!(web
        .resolve_decision(&json!({"decision_id":plow["decision_id"],"cancel":true}))
        .is_err());
    assert_eq!(web.game.public, before_answer);
    web.resolve_decision(&json!({"decision_id":plow["decision_id"],"cell":plow["valid_sites"][0]}))
        .unwrap();
    assert_eq!(web.game.public.round, 4);
    assert_eq!(
        web.game.public.players[0].farm_fields(),
        before.players[0].farm_fields() + 1
    );
    assert_eq!(
        Game::load_json(&web.game.save_json().unwrap())
            .unwrap()
            .public,
        web.game.public
    );
    let Transition::Paused(child) = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"action":"accept","space":Space::DayLaborer}),
        })
        .expect("actual optional B091 child must not make a legal Archway destination unusable")
    else {
        panic!("B091 optional plow must be answered before returning home continues")
    };
    let PendingKind::PlowFields {
        source_card,
        valid_sites,
        ..
    } = &child.kind
    else {
        panic!("typed B091 child")
    };
    assert_eq!(source_card, "B091");
    assert!(!valid_sites.is_empty());
    assert_eq!(child.player, 0);
    assert_eq!(game.public.workers_placed, before.workers_placed);
    assert_eq!(
        game.public.players[0].supply.food,
        before.players[0].supply.food + 2
    );
    assert!(game.public.used_by_player[0].contains(&Space::DayLaborer));
    assert!(!game.public.used_by_player[0].contains(&Space::Archway));
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.public, game.public);
    assert_eq!(restored.pending(), game.pending());
    let mut forged = restored.clone();
    forged.pending_mut().unwrap().context["archway_b091_resume"]["after"]["effect_index"] =
        json!(99);
    assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
    for accepted in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: if accepted { vec![0] } else { vec![] },
            })
            .unwrap();
        assert_eq!(branch.public.round, 4);
        assert_eq!(
            branch.public.players[0].supply.food,
            before.players[0].supply.food + 2
        );
        assert_eq!(
            branch.public.players[0].farm_fields(),
            before.players[0].farm_fields() + usize::from(accepted)
        );
        assert_eq!(
            Game::load_json(&branch.save_json().unwrap())
                .unwrap()
                .public,
            branch.public
        );
    }
}

#[test]
fn d051_actual_archway_b091_child_retains_manual_r4_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "B091"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::Archway, Space::Forest, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["space"] == "day_laborer")
        .unwrap();
    let before = session.game.public.clone();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"d051_archway":index}))
        .unwrap();
    let child = session.view()["decision"].clone();
    assert_eq!(child["type"], "archway_b091_plow");
    for accepted in [false, true] {
        let mut branch = session.clone();
        let value = if accepted {
            child["valid_sites"][0].clone()
        } else {
            Value::Null
        };
        branch
            .resolve_decision(&json!({"decision_id":child["decision_id"],"cell":value}))
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            branch.game.public.players[0].supply.food,
            before.players[0].supply.food + 2
        );
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch.game.public.players[0].farm_fields(),
            before.players[0].farm_fields() + usize::from(accepted)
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
fn d051_archway_b091_child_resumes_e040_native_tail_once() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "B091", "E040"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "E040".into(),
            },
        ),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(
        crate::e040_bee_statue_ops::remaining_e040_tokens(&game, 0),
        5
    );
    for space in [Space::Archway, Space::Forest, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let Transition::Paused(_) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("real Archway offer")
    };
    let stock = game.public.players[0].supply.clone();
    let Transition::Paused(child) = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"action":"accept","space":Space::DayLaborer}),
        })
        .unwrap()
    else {
        panic!("real B091 child before post-worker tail")
    };
    assert!(crate::returning_home::is_archway_b091_child(&child));
    assert_eq!(
        crate::e040_bee_statue_ops::remaining_e040_tokens(&game, 0),
        5
    );
    assert_eq!(game.public.players[0].supply.grain, stock.grain);
    for accepted in [false, true] {
        let mut branch = game.clone();
        branch
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: if accepted { vec![0] } else { vec![] },
            })
            .unwrap();
        assert_eq!(branch.public.round, 6);
        assert_eq!(
            crate::e040_bee_statue_ops::remaining_e040_tokens(&branch, 0),
            4
        );
        assert_eq!(branch.public.players[0].supply.grain, stock.grain + 1);
        assert_eq!(branch.public.players[0].supply.food, stock.food + 2);
        assert_eq!(
            Game::load_json(&branch.save_json().unwrap())
                .unwrap()
                .public,
            branch.public
        );
    }
}

#[test]
fn d051_archway_b091_child_charges_c037_only_when_plowing() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "B091", "C037"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C037".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Archway, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 1);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("actual Archway returning-home offer")
    };
    assert_eq!(offer.player, 0);
    assert!(crate::returning_home::is_archway_offer(&offer));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C037"));
    let before = game.public.players[0].supply.food;
    let Transition::Paused(child) = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"action":"accept","space":Space::DayLaborer}),
        })
        .unwrap()
    else {
        panic!("actual optional B091 child")
    };
    let PendingKind::PlowFields { valid_sites, .. } = &child.kind else {
        panic!("typed plow")
    };
    assert!(!valid_sites.is_empty());
    assert_eq!(game.public.players[0].supply.food, before + 2);
    for accepted in [false, true] {
        let mut branch = game.clone();
        branch
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: if accepted { vec![0] } else { vec![] },
            })
            .unwrap();
        assert_eq!(branch.public.round, 4);
        assert_eq!(
            branch.public.players[0].supply.food,
            before + 2 - u32::from(accepted)
        );
        assert_eq!(
            branch.public.players[0].farm_fields(),
            usize::from(accepted)
        );
        assert_eq!(
            Game::load_json(&branch.save_json().unwrap())
                .unwrap()
                .public,
            branch.public
        );
    }
}

#[test]
fn d051_actual_archway_b091_c080_preserves_paid_field_and_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "B091", "C080"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C080".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::Archway, Space::Forest, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["space"] == "day_laborer")
        .unwrap();
    let before = session.game.public.clone();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"d051_archway":index}))
        .unwrap();
    let child = session.view()["decision"].clone();
    assert_eq!(child["type"], "archway_b091_plow");
    assert!(before.players[0].played_cards.iter().any(|id| id == "C080"));
    let sites = child["valid_sites"].as_array().unwrap();
    assert!(
        !sites.is_empty(),
        "real B091 offer must retain a payable plow: {child}"
    );
    let before_stone = before.players[0].supply.stone;
    let before_food = before.players[0].supply.food;
    let before_fields = before.players[0].farm_fields();
    // Declining the original optional field must not offer C080.
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id":child["decision_id"],"cell":null}))
        .unwrap();
    assert_eq!(declined.view()["harvest"]["phase"], "feeding");
    // Accepting the actual field exposes the native after-field purchase.
    session
        .resolve_decision(
            &json!({"decision_id":child["decision_id"],"cell":child["valid_sites"][0]}),
        )
        .unwrap();
    let purchase = session.view()["decision"].clone();
    assert_eq!(
        purchase["type"],
        "archway_c080_purchase",
        "real B091 receipt: {:?}; player food {}, fields {} (before {}), prior cards {:?}, view {:?}",
        session.game.pending(),
        session.game.public.players[0].supply.food,
        session.game.public.players[0].farm_fields(),
        before_fields,
        before.players[0].played_cards,
        purchase
    );
    assert_eq!(purchase["source_card"], "C080");
    assert_eq!(purchase["options"].as_array().unwrap().len(), 1);
    assert_eq!(
        session.game.public.players[0].farm_fields(),
        before_fields + 1
    );
    assert_eq!(session.game.public.players[0].supply.food, before_food + 2);
    let saved = Game::load_json(&session.game.save_json().unwrap()).unwrap();
    assert_eq!(saved.pending(), session.game.pending());
    assert!(session
        .resolve_decision(&json!({"decision_id":purchase["decision_id"],"option_index":99}))
        .is_err());
    assert_eq!(session.game.pending(), saved.pending());
    for bought in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"decision_id":purchase["decision_id"],"option_index":bought.then_some(0)}),
            )
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            branch.game.public.players[0].supply.food,
            before_food + 2 - u32::from(bought)
        );
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            before_stone + u32::from(bought)
        );
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch.game.public.players[0].farm_fields(),
            before_fields + 1
        );
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            before_stone + u32::from(bought)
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
fn d051_actual_archway_farmland_c080_preserves_paid_field_and_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "C080"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C080".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::Archway, Space::Forest, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["space"] == "farmland")
        .unwrap();
    let before = session.game.public.clone();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"d051_archway":index}))
        .unwrap();
    let purchase = session.view()["decision"].clone();
    assert_eq!(purchase["type"], "archway_c080_purchase");
    assert_eq!(purchase["source_card"], "C080");
    let food = before.players[0].supply.food;
    let stone = before.players[0].supply.stone;
    let fields = before.players[0].farm_fields();
    assert_eq!(session.game.public.players[0].farm_fields(), fields + 1);
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert_eq!(session.game.public.players[0].supply.food, food);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .pending(),
        session.game.pending()
    );
    for bought in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"decision_id":purchase["decision_id"],"option_index":bought.then_some(0)}),
            )
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        assert_eq!(
            branch.game.public.players[0].supply.food,
            food - u32::from(bought)
        );
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            stone + u32::from(bought)
        );
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(branch.game.public.players[0].farm_fields(), fields + 1);
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            stone + u32::from(bought)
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
fn d051_actual_archway_cultivation_c080_only_for_new_field() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Tile};
    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| !["D051", "C080"].contains(&card.id.as_str()));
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C080".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for round in 3..=12 {
        assert_eq!(game.public.round, round);
        let first = if round == 12 {
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            }
        } else {
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }
        };
        game.apply(first).unwrap();
        for space in [Space::Forest, Space::DayLaborer, Space::Fishing] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 13);
    for space in [Space::Archway, Space::Forest, Space::GrainSeeds] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.public.clone();
    let grain = before.players[0].supply.grain;
    assert!(grain >= 1);
    let food = before.players[0].supply.food;
    let stone = before.players[0].supply.stone;
    assert!(food >= 1);
    assert!(matches!(
        before.players[0].farm[2].tile,
        Tile::Field { crop: None, .. }
    ));
    let new_cell = crate::sow_hooks::valid_plow_sites_for_player(&before.players[0])[0];
    for plowed in [false, true] {
        let mut branch = session.clone();
        let target = if plowed { new_cell } else { 2 };
        let detail = Detail::Cultivate {
            plow: plowed.then_some(new_cell),
            plantings: vec![Plant {
                cell: target,
                crop: Crop::Grain,
                extra: false,
            }],
        };
        let index = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["space"] == "cultivation" && option["detail"] == json!(detail)
            })
            .expect("real cultivation option");
        branch
            .resolve_decision(&json!({"decision_id":id,"d051_archway":index}))
            .unwrap();
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.game.public.players[0].supply.grain, grain - 1);
        assert_eq!(
            branch.game.public.players[0].farm_fields(),
            before.players[0].farm_fields() + usize::from(plowed)
        );
        assert!(matches!(
            branch.game.public.players[0].farm[target].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        ));
        if plowed {
            let purchase = branch.view()["decision"].clone();
            assert_eq!(purchase["type"], "archway_c080_purchase");
            branch
                .resolve_decision(&json!({"decision_id":purchase["decision_id"],"option_index":0}))
                .unwrap();
        } else {
            assert!(branch.view()["decision"].is_null());
        }
        assert_eq!(
            branch.game.public.players[0].supply.food,
            food - u32::from(plowed)
        );
        assert_eq!(
            branch.game.public.players[0].supply.stone,
            stone + u32::from(plowed)
        );
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        assert!(matches!(
            fed.players[0].farm[target].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        ));
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 14);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_archway_lessons_b063_before_fee_accept_or_decline() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let featured = ["D051", "B063", "A101", "B091"];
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B063".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A101".into(),
            },
        ),
        (Space::Forest, Detail::None),
    ] {
        let round = game.public.round;
        let seat = game.public.active_player;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::Archway, Space::Forest, Space::GrainSeeds] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    let offer = session.view()["decision"].clone();
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| {
            option["space"] == "lessons"
                && option["detail"]
                    == json!(Detail::PlayOccupation {
                        card_id: "B091".into()
                    })
        })
        .expect("genuine affordable native lesson");
    let before = session.game.public.clone();
    let food = before.players[0].supply.food;
    let grain = before.players[0].supply.grain;
    assert!(food >= 1 && grain >= 1);
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"d051_archway":index}))
        .unwrap();
    let child = session.view()["decision"].clone();
    assert_eq!(child["type"], "archway_b063_exchange");
    assert_eq!(session.game.public.players[0], before.players[0]);
    assert!(session.game.public.used_by_player[0].contains(&Space::Archway));
    assert!(!session.game.public.used_by_player[0].contains(&Space::Lessons));
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .pending(),
        session.game.pending()
    );
    assert!(session
        .resolve_decision(&json!({"decision_id":child["decision_id"],"cancel":true}))
        .is_err());
    for take in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":child["decision_id"],"confirmed":take}))
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(
            branch.game.public.players[0].supply.food,
            food + 4 * u32::from(take) - 1
        );
        assert_eq!(
            branch.game.public.players[0].supply.grain,
            grain - u32::from(take)
        );
        assert!(branch.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "B091"));
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert!(branch.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "B091"));
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d051_actual_archway_major_improvement_b128_discount_accept_and_decline() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::House;
    let set = card_set_for_game(3, true);
    let featured = ["D051", "B128"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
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
            seed: 3724,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    let round = |g: &mut Game, first: (Space, Detail), second: (Space, Detail)| {
        work(g, 0, first.0, first.1);
        work(g, 1, Space::Forest, Detail::None);
        work(g, 2, Space::Grove, Detail::None);
        work(g, 0, second.0, second.1);
        work(g, 1, Space::Fishing, Detail::None);
        work(g, 2, Space::DayLaborer, Detail::None);
    };
    work(&mut game, 0, Space::Hollow, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    work(&mut game, 0, Space::ClayPit, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 2, Space::DayLaborer, Detail::None);
    round(
        &mut game,
        (Space::Hollow, Detail::None),
        (Space::ClayPit, Detail::None),
    );
    round(
        &mut game,
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D051".into(),
            },
        ),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B128".into(),
            },
        ),
    );
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].house, House::Wood);
    // Hollow は 3人プレイで 1 粘土/回 (accumulation_for) を round1・round2 で 2 粘土供給する。
    // ClayPit を round1・round2 でさらに 2 粘土供給し、D051 の粘土2コストを支払った後の
    // 粘土は 2 になる。B128 は round3 の Lessons で通常プレイし、Archway 使用後は ClayPit を
    // 取らずに try_cpu_candidate で ClayPit の可用性を確認するため、粘土はそのまま 2 を
    // 維持し Fireplace2 購入 (粘土2) にちょうど足りる。購入後は粘土 0 に戻る。
    // reed は ReedBank で得て B128 改築承認 (木→粘土、割引後粘土0+ reed1) に充てる。
    assert_eq!(game.public.players[0].supply.clay, 2);
    work(&mut game, 0, Space::Archway, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d051_archway");
    let index = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| {
            option["space"] == "major_improvement"
                && option["detail"]
                    == json!(Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    })
        })
        .expect("actual native Fireplace purchase with B128 follow-up");
    let before = session.game.public.clone();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"d051_archway":index}))
        .unwrap();
    let child = session.view()["decision"].clone();
    assert_eq!(child["type"], "archway_b128_renovation");
    assert_eq!(child["ordinary"], true);
    assert_eq!(session.game.public.players[0].supply.clay, 0);
    assert_eq!(session.game.public.players[0].house, House::Wood);
    assert!(session.game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(session.game.public.workers_placed, before.workers_placed);
    assert!(session.game.public.used_by_player[0].contains(&Space::MajorImprovement));
    assert!(!session.game.public.used_by_player[0].contains(&Space::Archway));
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .pending(),
        session.game.pending()
    );
    let mut forged = session.game.clone();
    let pending = forged.pending.as_mut().unwrap();
    match &mut pending.kind {
        PendingKind::Renovate { cost, .. } | PendingKind::RenovationPayment { cost, .. } => {
            *cost = crate::cards::RenovateCost::MaterialDiscount { amount: 100 };
        }
        _ => panic!("B128 renovation quote"),
    }
    let forged_before = forged.public.clone();
    assert!(forged
        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .is_err());
    assert_eq!(forged.public, forged_before);
    for accept in [false, true] {
        let mut branch = session.clone();
        let payment = if accept { "ordinary" } else { "decline" };
        branch
            .resolve_decision(&json!({"decision_id":child["decision_id"],"payment":payment}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.house, if accept { House::Clay } else { House::Wood });
        assert_eq!(owner.supply.clay, 0);
        assert_eq!(
            owner.supply.reed,
            before.players[0].supply.reed - u32::from(accept)
        );
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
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
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn e130_web_live_offer_can_decline_or_buy_at_discount() {
    use crate::engine::action_grant_tests::draft;
    use crate::model::{Improvement, RoundCard, Tile};
    fn e130_web_session() -> Session {
        let mut game = draft("E130", 2);
        let round_card = RoundCard::FamilyGrowthWithRoom;
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].farm[2].tile = Tile::Room;
        game.public.players[0].supply.clay = 2;
        if !game.public.revealed.contains(&round_card) {
            game.public.revealed.push(round_card);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
        let config = game.config.clone();
        let mut session = Session::new(config).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::Lessons,"detail":Detail::PlayOccupation { card_id:"E130".into() }}))
            .unwrap();
        session
            .play(&json!({"space":Space::Fishing,"detail":Detail::None}))
            .unwrap();
        assert_eq!(session.game.public.active_player, 0);
        session
    }
    for accepted in [false, true] {
        let mut session = e130_web_session();
        session
            .play(&json!({"space":Space::FamilyGrowthWithRoom,"detail":Detail::None}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e130_discounted_improvement");
        assert_eq!(offer["source_card"], "E130");
        assert_eq!(offer["player"], 0);
        assert_eq!(offer["cancellable"], false);
        assert_eq!(offer["trigger_space"], "family_growth_with_room");
        assert_eq!(offer["discount"], 1);
        assert_eq!(offer["declinable"], true);
        // The offer opens before the space's own family growth runs.
        assert_eq!(session.game.public.players[0].family, 2);
        let id = offer["decision_id"].as_u64().unwrap();
        let fireplace = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["kind"] == "major"
                    && option["improvement_id"] == Improvement::Fireplace2.id()
            })
            .expect("Fireplace2 must be offered at a discount");
        assert_eq!(
            offer["options"][fireplace]["cost"],
            json!({"clay": 1}),
            "2 clay - 1 in the chosen material"
        );
        let saved_before = session.export_save().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"option":fireplace}))
            .is_err());
        assert!(session
            .resolve_decision(
                &json!({"decision_id":id,"option":offer["options"].as_array().unwrap().len()})
            )
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"option":null,"extra":1}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);
        assert_eq!(session.export_save().unwrap(), saved_before);
        let answer = if accepted {
            json!({"decision_id":id,"option":fireplace})
        } else {
            json!({"decision_id":id,"option":null})
        };
        session.resolve_decision(&answer).unwrap();
        assert!(session.view()["decision"].is_null());
        let owner = &session.game.public.players[0];
        assert_eq!(
            owner.improvements.contains(&Improvement::Fireplace2),
            accepted
        );
        assert_eq!(owner.supply.clay, if accepted { 1 } else { 2 });
        assert_eq!(owner.family, 3, "the space's own growth still runs");
        // The fixture edits are baked into the recorded events' prestate
        // hashes, so an organic save/load replay cannot reconstruct them
        // (E130 per-card / B025 pattern). Assert the canonical save path:
        // the stamped save JSON must deserialize to an identical state.
        let saved = session.game.save_json().expect("E130 web fixture save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(restored.state_hash(), session.game.state_hash());
        assert_eq!(restored.integrity_hash(), session.game.integrity_hash());
        assert_eq!(restored.public, session.game.public);
    }
}

#[test]
fn e130_web_final_worker_offer_stages_before_manual_harvest() {
    use crate::engine::action_grant_tests::draft;
    use crate::model::{Improvement, RoundCard, Tile};
    fn e130_final_session() -> Session {
        let mut game = draft("E130", 2);
        let round_card = RoundCard::FamilyGrowthWithRoom;
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].farm[2].tile = Tile::Room;
        game.public.players[0].supply.clay = 2;
        if !game.public.revealed.contains(&round_card) {
            game.public.revealed.push(round_card);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
        let config = game.config.clone();
        let mut session = Session::new(config).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::Lessons,"detail":Detail::PlayOccupation { card_id:"E130".into() }}))
            .unwrap();
        // Drive the round to its last placement by direct state setup. The
        // staged final-worker contract (shared with C016) only opens the
        // offer when the human's placement is the round's final worker: the
        // active seat (set to 0 below) stays one worker short of its quota
        // while every other seat has completed its quota.
        {
            let game = &mut session.game;
            let mut placed: Vec<u8> = game.public.work_quota.clone();
            placed[0] = placed[0].saturating_sub(1);
            game.public.workers_placed = placed;
            if !crate::model::HARVEST_ROUNDS.contains(&game.public.round) {
                // Reveal up to the first harvest round boundary.
                let target = crate::model::HARVEST_ROUNDS[0];
                while game.public.round < target {
                    if let Some(next) = game.hidden_round_deck.first().cloned() {
                        game.hidden_round_deck.remove(0);
                        game.public.revealed.push(next);
                        game.public.round = game.public.revealed.len() as u8;
                    } else {
                        break;
                    }
                }
            }
            // Make sure the wish-for-children space is still available.
            game.public
                .used
                .retain(|s| *s != Space::FamilyGrowthWithRoom);
            game.public.active_player = 0;
            game.pending = None;
            assert!(
                game.will_harvest_after_work(),
                "the fixture must leave the human one worker short of a full harvest round"
            );
        }
        session
    }
    for accepted in [false, true] {
        let mut session = e130_final_session();
        let before_public = session.game.public.clone();
        session
            .play(&json!({"space":Space::FamilyGrowthWithRoom,"detail":Detail::None}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e130_discounted_improvement");
        assert_eq!(
            offer["cancellable"], true,
            "staged final-worker offer is cancellable"
        );
        assert!(
            session.export_save().is_err(),
            "save stays blocked while staged"
        );
        assert_eq!(
            session.game.public, before_public,
            "staging does not commit the placement"
        );
        let id = offer["decision_id"].as_u64().unwrap();
        let fireplace = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| {
                option["kind"] == "major"
                    && option["improvement_id"] == Improvement::Fireplace2.id()
            })
            .expect("Fireplace2 must be offered at a discount");
        assert!(session
            .resolve_decision(
                &json!({"decision_id":id,"option":offer["options"].as_array().unwrap().len()})
            )
            .is_err());
        assert_eq!(session.view()["decision"], offer);
        let answer = if accepted {
            json!({"decision_id":id,"option":fireplace})
        } else {
            json!({"decision_id":id,"option":null})
        };
        session.resolve_decision(&answer).unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("manual feeding must follow the E130 final-worker answer");
        };
        let preview = work.preview(&session.game, None).unwrap();
        if accepted {
            assert!(preview.players[0]
                .improvements
                .contains(&Improvement::Fireplace2));
            assert_eq!(preview.players[0].supply.clay, 1);
        } else {
            assert!(!preview.players[0]
                .improvements
                .contains(&Improvement::Fireplace2));
            assert_eq!(preview.players[0].supply.clay, 2);
        }
        assert_eq!(
            preview.players[0].family, 3,
            "family growth still runs after the offer"
        );
        assert_eq!(
            session.game.public, before_public,
            "preview projection must not commit"
        );
    }
    // Whole-stage cancel returns to the pre-placement state.
    let mut cancelled = e130_final_session();
    let before_public = cancelled.game.public.clone();
    cancelled
        .play(&json!({"space":Space::FamilyGrowthWithRoom,"detail":Detail::None}))
        .unwrap();
    let id = cancelled.view()["decision"]["decision_id"]
        .as_u64()
        .unwrap();
    cancelled
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .unwrap();
    assert_eq!(cancelled.game.public, before_public);
    assert!(cancelled.pending.is_none());
}

#[test]
fn a167_real_web_room_and_stable_animal_placement() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::House;
    let set = card_set_for_game(4, true);
    let mut hands: Vec<Vec<String>> =
        vec![vec!["A167".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A167");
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
            seed: 167,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("A167 web game setup");
    let p0 = &mut game.public.players[0];
    p0.house = House::Wood;
    p0.supply.wood = 10;
    p0.supply.clay = 10;
    p0.supply.stone = 10;
    p0.supply.reed = 5;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Lessons,"detail":{"PlayOccupation":{"card_id":"A167"}}}))
        .unwrap();
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A167"));
    // CPU seats advance; turn returns to seat 0 for the construction action.
    assert_eq!(session.game.public.active_player, 0);
    let food_before = session.game.public.players[0].supply.food;
    session
        .play(&json!({"space":Space::FarmExpansion,"detail":{"Build":{"rooms":[1],"stables":[2]}}}))
        .unwrap();
    assert_eq!(
        session.game.pending().unwrap().player,
        0,
        "decision seat is the A167 owner"
    );
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "c147_animal_placement");
    assert_eq!(view["source_card"], "A167");
    assert_eq!(view["animal"], json!(Animal::Sheep));
    assert_eq!(view["amount"], 1);
    let options = view["options"].as_array().unwrap();
    assert!(!options.is_empty());
    let players_before = session.game.public.players.clone();
    let id = view["decision_id"].as_u64().unwrap();
    for invalid in [
        json!({"decision_id":id+1,"c147_animal_option":0}),
        json!({"decision_id":id,"c147_animal_option":999}),
        json!({"decision_id":id,"c147_animal_option":0,"extra":true}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.game.public.players, players_before);
    }
    let stable_index = options
        .iter()
        .position(|p| p["to_stables"] == json!([2]))
        .expect("stable 2 plan offered");
    session
        .resolve_decision(&json!({"decision_id":id,"c147_animal_option":stable_index}))
        .unwrap();
    assert_eq!(
        session.game.public.players[0].animal_count(Animal::Sheep),
        1
    );
    assert_eq!(
        session.game.public.players[0].farm[2].stable_animal,
        Some(Animal::Sheep)
    );
    assert_eq!(session.game.public.players[0].supply.food, food_before);
    assert!(session.game.pending().is_none());
    let _ = AnimalPlan::discard_all(Animal::Sheep, 1);
}

#[test]
fn a167_actual_last_worker_stable_or_return_with_d074_paid_refund_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;
    let set = card_set_for_game(4, true);
    let named = ["A167", "D074"];
    let mut hands = vec![
        named.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>(),
        vec![],
        vec![],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 { 6 } else { 7 };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                1,
            )
            .unwrap();
            game.public
                .revealed
                .contains(&RoundCard::MajorImprovement)
                .then_some(game)
        })
        .unwrap();
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [Space::ClayPit, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .enumerate()
        {
            a129_use_space(&mut game, seat + 1, space, Detail::None);
        }
        let (space, detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A167".into(),
                },
            ),
            2 => (
                Space::MajorImprovement,
                Detail::PlayMinor {
                    card_id: "D074".into(),
                },
            ),
            3 => (Space::ResourceMarket, Detail::None),
            _ => (Space::ReedBank, Detail::None),
        };
        a129_use_space(&mut game, 0, space, detail);
        for (seat, space) in [Space::Grove, Space::Hollow, Space::TravelingPlayers]
            .into_iter()
            .enumerate()
        {
            a129_use_space(&mut game, seat + 1, space, Detail::None);
        }
        if round < 4 {
            a129_use_space(&mut game, 0, Space::Forest, Detail::None);
        }
    }
    assert!(game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    assert!(before.wood >= 7 && before.reed >= 2);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "D074"));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::FarmExpansion,"detail":{"Build":{"rooms":[1],"stables":[2]}}}))
        .unwrap();
    let order_offer = session.view()["decision"].clone();
    assert_eq!(order_offer["type"], "a167_trigger_order");
    let order_id = order_offer["decision_id"].as_u64().unwrap();
    let cards = order_offer["cards"].as_array().unwrap();
    let a167 = cards.iter().position(|card| card == "A167").unwrap();
    let d074 = cards.iter().position(|card| card == "D074").unwrap();
    for order in [vec![a167, d074], vec![d074, a167]] {
        let mut ordered = session.clone();
        ordered
            .resolve_decision(&json!({"decision_id":order_id,"order":order}))
            .unwrap();
        let offer = ordered.view()["decision"].clone();
        assert_eq!(offer["type"], "c147_animal_placement");
        assert_eq!(offer["source_card"], "A167");
        assert_eq!(offer["animal"], json!(Animal::Sheep));
        let id = offer["decision_id"].as_u64().unwrap();
        let options = offer["options"].as_array().unwrap();
        let place = options
            .iter()
            .position(|plan| plan["to_stables"] == json!([2]))
            .unwrap();
        let discard = options
            .iter()
            .position(|plan| plan["discard"] == 1)
            .unwrap();
        let before_save = ordered.game.save_json().unwrap();
        assert!(ordered
            .resolve_decision(&json!({"decision_id":id,"c147_animal_option":999}))
            .is_err());
        assert_eq!(ordered.game.save_json().unwrap(), before_save);
        assert_eq!(ordered.view()["decision"], offer);
        for (choice, accepted) in [(place, true), (discard, false)] {
            let mut branch = ordered.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"c147_animal_option":choice}))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("manual feeding follows placement");
            };
            let preview = work.preview(&branch.game, None).unwrap();
            let owner = &preview.players[0];
            assert_eq!(owner.supply.wood, before.wood - 7 + 3);
            assert_eq!(owner.supply.reed, before.reed - 2);
            assert_eq!(owner.animal_count(Animal::Sheep), u32::from(accepted));
            assert_eq!(
                owner.farm[2].stable_animal,
                accepted.then_some(Animal::Sheep)
            );
            branch
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding");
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
}

fn web_b028_game() -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};

    let set = card_set_for_game(2, true);
    let actual = set.definition("B028").unwrap().clone();
    let e145 = set
        .definition("E145")
        .cloned()
        .or_else(|| crate::cards::card_definition("E145"))
        .unwrap();
    let plain = CardDefinition {
        id: "AW_WEB_OCC".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let e125 = crate::cards::per_card_generated::e125::card_definition();
    let mut definitions = vec![actual, plain, e125, e145];
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[0].push("B028".into());
    hands[0].push("AW_WEB_OCC".into());
    hands[0].push("E125".into());
    hands[0].push("E145".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::Occupation) => 4,
                (0, _) => 6,
                _ => 7,
            };
            for index in 0..count {
                let id = format!("AW_WEB_{kind:?}_{seat}_{index}");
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
            seed: 3913,
            additional_action_space_enabled: false,
        },
        crate::cards::CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

fn web_b028_pending_session(round: u8) -> Session {
    use crate::model::Good as WebGood;

    let mut game = web_b028_game();
    for _ in 1..round {
        a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
        a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    }
    assert_eq!(game.public.round, round);
    assert_eq!(game.public.active_player, 0);
    game.public.players[0].supply.set(WebGood::Food, 2);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B028".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.active_player, 1);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    assert_eq!(game.public.active_player, 0);
    game.public.accumulations.insert(Space::Forest, 3);
    game.apply_with_decisions(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let pending = game.pending().expect("B028 offer pending");
    assert_eq!(pending.player, 0);
    assert!(matches!(
        pending.kind,
        PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. }
    ));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
}

#[test]
fn after_worker_occupation_b028_e145_doubles_through_round_seven_only() {
    use crate::model::Good::{Clay, Reed, Wood};

    for round in [6, 7, 8] {
        let session = web_b028_pending_session(round);
        let view = session.view()["decision"].clone();
        assert_eq!(view["type"], "after_worker_occupation");
        assert_eq!(view["source_card"], "B028");
        let options: Vec<_> = view["options"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, option)| option["card_id"] == "E145")
            .collect();
        let expected = if round <= 7 {
            vec![Some(Clay), Some(Reed)]
        } else {
            vec![None]
        };
        assert_eq!(options.len(), expected.len());
        let before = &session.game.public.players[0].supply;
        assert!(before.get(Clay) > 0 && before.get(Reed) > 0);
        for ((index, option), selected) in options.into_iter().zip(expected) {
            if let Some(good) = selected {
                assert_eq!(option["hint"], json!({"double":good}));
            } else {
                assert_eq!(option["hint"], json!({"text":"職業を出す"}));
            }
            let mut played = session.clone();
            played
                .resolve_decision(&json!({
                    "decision_id":view["decision_id"], "choice_index":index
                }))
                .unwrap();
            let owner = &played.game.public.players[0];
            assert!(owner.played_cards.iter().any(|card| card == "E145"));
            assert_eq!(owner.supply.get(Wood), before.get(Wood) - 2);
            for good in [Clay, Reed] {
                let factor = if selected == Some(good) { 2 } else { 1 };
                assert_eq!(owner.supply.get(good), before.get(good) * factor);
            }
        }
    }
}

#[test]
fn after_worker_occupation_real_web_b028_accept_decline_and_invalid_inputs() {
    use crate::model::Good as WebGood;

    let session = web_b028_pending_session(1);
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "after_worker_occupation");
    assert_eq!(view["source_card"], "B028");
    assert_eq!(view["trigger_space"], "forest");
    let options = view["options"].as_array().unwrap();
    assert!(options.iter().any(|o| o["card_id"] == "AW_WEB_OCC"));
    let id = view["decision_id"].as_u64().unwrap();
    let resources = [WebGood::Wood, WebGood::Clay, WebGood::Reed, WebGood::Stone];
    let gains: Vec<_> = options
        .iter()
        .enumerate()
        .filter(|(_, option)| option["card_id"] == "E125")
        .collect();
    assert_eq!(gains.len(), resources.len());
    for ((index, option), selected) in gains.into_iter().zip(resources) {
        assert_eq!(option["hint"], json!({"good":selected,"amount":1}));
        let mut played = session.clone();
        played
            .resolve_decision(&json!({"decision_id":id,"choice_index":index}))
            .unwrap();
        for good in resources {
            let before = session.game.public.players[0].supply.get(good);
            let cost = if good == WebGood::Wood { 2 } else { 0 };
            let gain = u32::from(good == selected);
            assert_eq!(
                played.game.public.players[0].supply.get(good),
                before - cost + gain
            );
        }
    }
    let wood_after_take = session.game.public.players[0]
        .supply
        .get(crate::model::Good::Wood);
    assert_eq!(wood_after_take, 3);
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], view);
    for invalid in [
        json!({"decision_id":id+1,"choice_index":0}),
        json!({"decision_id":id,"choice_index":999}),
        json!({"decision_id":id,"choice_index":0,"card_id":"AW_WEB_OCC"}),
        json!({"decision_id":id,"cancel":true}),
    ] {
        assert!(
            restored.resolve_decision(&invalid).is_err(),
            "invalid must fail: {invalid}"
        );
        assert_eq!(restored.export_save().unwrap(), saved);
    }
    // Decline: nothing changes for the owner (wood kept, occupation stays in hand).
    let mut declined = restored.clone();
    declined
        .resolve_decision(&json!({"decision_id":id,"choice_index":null}))
        .unwrap();
    assert_eq!(
        declined.game.public.players[0]
            .supply
            .get(crate::model::Good::Wood),
        wood_after_take
    );
    assert!(declined.game.cards.hands[0]
        .iter()
        .any(|c| c == "AW_WEB_OCC"));
    assert!(!declined.game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "AW_WEB_OCC"));
    // Accept: synthetic occupation index plays free, 2 wood returned onto Forest
    // (Forest accumulation may subsequently be taken by CPU, so only owner state
    // and hand are asserted here; the engine-level B028 test asserts the stack).
    let index = options
        .iter()
        .position(|o| o["card_id"] == "AW_WEB_OCC")
        .unwrap();
    let mut accepted = restored.clone();
    accepted
        .resolve_decision(&json!({"decision_id":id,"choice_index":index}))
        .unwrap();
    assert_eq!(
        accepted.game.public.players[0]
            .supply
            .get(crate::model::Good::Wood),
        wood_after_take - 2
    );
    assert!(accepted.game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "AW_WEB_OCC"));
    assert!(!accepted.game.cards.hands[0]
        .iter()
        .any(|c| c == "AW_WEB_OCC"));
    let saved2 = accepted.export_save().unwrap();
    let mut replay = Session::new(accepted.game.config.clone()).unwrap();
    replay.import_save(&saved2).unwrap();
    assert_eq!(replay.game.public, accepted.game.public);
}

#[test]
fn after_worker_occupation_b028_actual_last_r4_e145_choice_and_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Good::{Clay, Reed, Wood};

    let mut set = card_set_for_game(2, true);
    if set.definition("E145").is_none() {
        set.definitions
            .push(crate::cards::card_definition("E145").unwrap());
    }
    let named = ["B028", "E145"];
    let mut hands = vec![
        named.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>(),
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 { 6 } else { 7 };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3913,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B028".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::Forest, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    for round in 2..=3 {
        assert_eq!(game.public.round, round);
        a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
        a129_use_space(
            &mut game,
            1,
            if round == 3 {
                Space::MeetingPlace
            } else {
                Space::DayLaborer
            },
            Detail::None,
        );
    }
    assert_eq!(game.public.round, 4);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    assert!(game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    assert!(before.clay > 0 && before.reed > 0);
    let forest = game.public.accumulations[&Space::Forest];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "after_worker_occupation");
    assert_eq!(view["source_card"], "B028");
    let id = view["decision_id"].as_u64().unwrap();
    let options = view["options"].as_array().unwrap();
    for selected in [None, Some(Clay), Some(Reed)] {
        let index = selected.map(|good| {
            options
                .iter()
                .position(|option| {
                    option["card_id"] == "E145" && option["hint"] == json!({"double":good})
                })
                .unwrap()
        });
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"choice_index":index}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        let owner = &preview.players[0];
        assert_eq!(
            owner.supply.get(Wood),
            before.get(Wood) + forest - 2 * u32::from(selected.is_some())
        );
        for good in [Clay, Reed] {
            assert_eq!(
                owner.supply.get(good),
                before.get(good) * if selected == Some(good) { 2 } else { 1 }
            );
        }
        assert_eq!(
            owner.played_cards.iter().any(|card| card == "E145"),
            selected.is_some()
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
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

fn d066_actual_bake_game(last: bool, with_grain: bool) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["D066".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D066");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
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
            game.public
                .revealed
                .contains(&RoundCard::MajorImprovement)
                .then_some(game)
        })
        .unwrap();
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D066".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(
        &mut game,
        0,
        if with_grain {
            Space::GrainSeeds
        } else {
            Space::DayLaborer
        },
        Detail::None,
    );
    a129_use_space(
        &mut game,
        1,
        if last {
            Space::MeetingPlace
        } else {
            Space::Fishing
        },
        Detail::None,
    );
    assert_eq!(game.public.round, 4);
    if last {
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.will_harvest_after_work(), last);
    assert_eq!(game.public.players[0].supply.grain, u32::from(with_grain));
    assert!(game.public.players[0].supply.clay >= 1);
    game
}

#[test]
fn d066_actual_web_before_worker_bake_normal_and_last_harvest() {
    for (last, with_grain) in [(false, true), (true, true), (false, false), (true, false)] {
        let game = d066_actual_bake_game(last, with_grain);
        let before = game.public.players[0].supply.clone();
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session.play(&json!(web_exchange_bake_action())).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "before_bake_bread_optional_exchange");
        assert_eq!(offer["source_card"], "D066");
        let id = offer["decision_id"].as_u64().unwrap();
        let saved = session.game.save_json().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"confirmed":true}))
            .is_err());
        assert_eq!(session.game.save_json().unwrap(), saved);
        for confirmed in [false, true] {
            let mut branch = session.clone();
            let result = branch.resolve_decision(&json!({"decision_id":id,"confirmed":confirmed}));
            if !confirmed && !with_grain {
                assert!(result.is_err());
                assert_eq!(branch.game.save_json().unwrap(), saved);
                assert_eq!(branch.view()["decision"], offer);
                continue;
            }
            result.unwrap();
            let projected = if last {
                let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                    panic!("manual feeding");
                };
                work.final_work_projection(&branch.game).unwrap()
            } else {
                branch.game.clone()
            };
            let owner = &projected.public.players[0];
            assert_eq!(owner.supply.clay, before.clay - u32::from(confirmed));
            assert_eq!(owner.supply.grain, before.grain + u32::from(confirmed) - 1);
            assert_eq!(owner.supply.food, before.food + 2);
            if last {
                branch
                    .harvest(&json!({"feeding":FeedingPlan::default()}))
                    .unwrap();
                let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                    panic!("manual breeding");
                };
                let projected = work.preview(&branch.game, Some(feeding)).unwrap();
                branch
                    .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
                    .unwrap();
                assert_eq!(branch.game.public.round, 5);
            }
            let save = branch.export_save().unwrap();
            let mut replay = Session::new(branch.game.config.clone()).unwrap();
            replay.import_save(&save).unwrap();
            assert_eq!(replay.game.public, branch.game.public);
        }
    }
}

#[test]
fn b015_web_live_offer_can_decline_or_build() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Tile;
    fn b015_web_session() -> Session {
        let set = card_set_for_game(2, true);
        let config = Config {
            players: 2,
            seed: 2853,
            additional_action_space_enabled: false,
        };
        let mut hands = vec![vec!["B015".to_owned()], Vec::new()];
        assert!(set.definition("B015").is_some());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "B015");
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game =
            Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
        // Buy B015 with round one's Forest wood. Meeting Place keeps the
        // owner first for the replenished Forest at the start of round two.
        let work = |game: &mut Game, space, detail| {
            game.apply(Action { space, detail }).unwrap();
        };
        work(&mut game, Space::Forest, Detail::None);
        work(&mut game, Space::ClayPit, Detail::None);
        work(
            &mut game,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B015".into(),
            },
        );
        work(&mut game, Space::ReedBank, Detail::None);
        assert_eq!(game.public.players[0].supply.wood, 2);
        let mut session = Session::new(config).unwrap();
        session.game = game;
        session
    }
    for accepted in [false, true] {
        let mut session = b015_web_session();
        session
            .play(&json!({"space":Space::Forest,"detail":Detail::None}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b015_pasture");
        assert_eq!(offer["source_card"], "B015");
        assert_eq!(offer["cancellable"], false);
        assert_eq!(offer["trigger_space"], "forest");
        assert_eq!(offer["wood_budget"], 3);
        assert_eq!(offer["free_fence_segments"], 1);
        let id = offer["decision_id"].as_u64().unwrap();
        let saved_before = session.export_save().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id+1,"detail":null}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"detail":Detail::None}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"detail":null,"extra":1}))
            .is_err());
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .is_err());
        assert_eq!(session.view()["decision"], offer);
        assert_eq!(session.export_save().unwrap(), saved_before);
        session.import_save(&saved_before).unwrap();
        assert_eq!(session.view()["decision"], offer);
        let wood_at_offer = session.game.public.players[0].supply.wood;
        let detail = if accepted {
            json!(Detail::Fence {
                pastures: vec![vec![4]]
            })
        } else {
            Value::Null
        };
        session
            .resolve_decision(&json!({"decision_id":id,"detail":detail}))
            .unwrap();
        assert!(session.view()["decision"].is_null());
        let owner = &session.game.public.players[0];
        assert_eq!(owner.pastures.len(), usize::from(accepted));
        assert!(matches!(owner.farm[4].tile, Tile::Pasture { .. }) == accepted);
        assert_eq!(
            owner.supply.wood,
            if accepted {
                wood_at_offer - 3
            } else {
                wood_at_offer
            }
        );
        assert_eq!(owner.free_fence_wood, 0);
        let saved = session.export_save().unwrap();
        let mut restored = Session::new(session.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.state_hash(), session.game.state_hash());
        assert_eq!(
            restored.game.integrity_hash(),
            session.game.integrity_hash()
        );
        assert_eq!(restored.game.public, session.game.public);
    }
}

#[test]
fn last_human_c025_bakes_with_registered_oven_before_manual_harvest() {
    // E064 is injected for test coverage only (held from default 2p pool).
    last_human_c025_bakes_before_manual_harvest(true);
}

#[test]
fn last_human_c025_bakes_with_normal_oven_before_manual_harvest() {
    last_human_c025_bakes_before_manual_harvest(false);
}

fn c025_finish_manual_r7_and_verify_replay(session: &mut Session) {
    for _ in 0..3 {
        if matches!(session.pending, Some(PendingHarvest::Feeding(_))) {
            break;
        }
        let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .find(|space| session.game.legal_spaces().contains(space))
            .expect("opponent filler space");
        session
            .play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
    }
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("C025 choice must preserve manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 8);
    let saved = Game::load_json(&session.game.save_json().unwrap()).unwrap();
    assert_eq!(saved.public, session.game.public);
    assert_eq!(saved.state_hash(), session.game.state_hash());
    let replayed = Game::replay_with_setup_and_start_player(
        session.game.config.clone(),
        (*session.game.card_set).clone(),
        session.game.log.initial_hands.clone(),
        session.game.log.initial_start_player_override,
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replayed.state_hash(), session.game.state_hash());
}

/// Issue #3454: the human owner's round-7 last worker on Forest must reach
/// the canonical `registered_bake_grant` decision with explicit per-oven
/// grain allocation, settle only inside the pre-harvest projection, reject
/// stale/empty/over-cap answers, and survive manual harvest plus full replay.
fn last_human_c025_bakes_before_manual_harvest(registered: bool) {
    use crate::baking_capability::tests::final_c025_game;
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = final_c025_game(0, registered);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let grain_before = session.game.public.players[0].supply.grain;
    let food_before = session.game.public.players[0].supply.food;
    assert_eq!(grain_before, 2);
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "registered_bake_grant");
    assert_eq!(decision["source_card"], "C025");
    assert_eq!(decision["can_accept"], true);
    assert_eq!(decision["optional"], true);
    let id = decision["decision_id"].as_u64().unwrap();
    let baking = if registered {
        vec![BakingSourceAllocation {
            source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
            grain: 1,
        }]
    } else {
        vec![BakingSourceAllocation {
            source: BakingSource::Major(Improvement::Fireplace2),
            grain: 2,
        }]
    };
    // Stale decision id and empty allocation must be rejected.
    assert!(session
        .resolve_decision(&json!({"decision_id":id.wrapping_add(1),"baking_sources":baking}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"baking_sources":[]}))
        .is_err());
    if registered {
        let over_cap = vec![BakingSourceAllocation {
            source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
            grain: 2,
        }];
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"baking_sources":over_cap}))
            .is_err());
    }
    assert_eq!(session.view()["decision"], decision);
    let (accepted_grain, accepted_food_gain) = if registered { (1, 3) } else { (0, 4) };
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id": id,
                "baking_sources": if accept { json!(baking) } else { Value::Null }
            }))
            .unwrap();
        for _ in 0..3 {
            if matches!(branch.pending, Some(PendingHarvest::Feeding(_))) {
                break;
            }
            let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
                .into_iter()
                .find(|space| branch.game.legal_spaces().contains(space))
                .expect("opponent filler space");
            branch
                .play(&json!({"space":space,"detail":Detail::None}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("C025 choice must precede feeding");
        };
        assert_eq!(branch.game.public.players[0].supply.grain, grain_before);
        assert_eq!(branch.game.public.players[0].supply.food, food_before);
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.grain,
            if accept { accepted_grain } else { grain_before }
        );
        assert_eq!(
            projected.players[0].supply.food,
            food_before + if accept { accepted_food_gain } else { 0 }
        );
        c025_finish_manual_r7_and_verify_replay(&mut branch);
    }
}

/// Exact P1 reproduction from PR #4373 independent review: real default 2p
/// pool (no E064), ClayOven only, C025 + C061 played through the engine,
/// 2 grain entering round 7, last Forest placement. Baking 1 grain on ClayOven
/// must immediately chain C061 (accept and decline both work), and declining
/// C025 must skip C061.
#[test]
fn c025_last_human_clay_oven_and_c061_chains_before_manual_harvest() {
    use crate::baking_capability::tests::final_c025_clay_oven_exchange_game;
    use crate::baking_capability::{BakingSource, BakingSourceAllocation};
    let game = final_c025_clay_oven_exchange_game(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let grain_before = session.game.public.players[0].supply.grain;
    let food_before = session.game.public.players[0].supply.food;
    let bonus_before = session.game.public.players[0].bonus_points;
    assert_eq!(grain_before, 2);
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "registered_bake_grant");
    assert_eq!(decision["source_card"], "C025");
    assert_eq!(decision["can_accept"], true);
    assert_eq!(decision["optional"], true);
    let id = decision["decision_id"].as_u64().unwrap();
    let clay_bake = vec![BakingSourceAllocation {
        source: BakingSource::Major(Improvement::ClayOven),
        grain: 1,
    }];

    // Branch A: decline C025 -> no C061 offer.
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id":id,"baking_sources":Value::Null}))
        .unwrap();
    assert!(declined.view()["decision"].is_null());
    for _ in 0..3 {
        if matches!(declined.pending, Some(PendingHarvest::Feeding(_))) {
            break;
        }
        let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .find(|space| declined.game.legal_spaces().contains(space))
            .expect("opponent filler space");
        declined
            .play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
    }
    let Some(PendingHarvest::Feeding(work)) = &declined.pending else {
        panic!("declined C025 must reach feeding");
    };
    let projected = work.preview(&declined.game, None).unwrap();
    assert_eq!(projected.players[0].supply.grain, grain_before);
    assert_eq!(projected.players[0].supply.food, food_before);
    assert_eq!(projected.players[0].bonus_points, bonus_before);
    c025_finish_manual_r7_and_verify_replay(&mut declined);

    // Branch B/C: bake 1 grain on ClayOven -> C061 chains -> accept & decline.
    for accept_c061 in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"baking_sources":clay_bake}))
            .unwrap();
        let exchange = branch.view()["decision"].clone();
        assert_eq!(exchange["type"], "after_bake_bread_optional_exchange");
        assert_eq!(exchange["source_card"], "C061");
        let c061_id = exchange["decision_id"].as_u64().unwrap();
        branch
            .resolve_decision(&json!({"decision_id":c061_id,"confirmed":accept_c061}))
            .unwrap();
        for _ in 0..3 {
            if matches!(branch.pending, Some(PendingHarvest::Feeding(_))) {
                break;
            }
            let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
                .into_iter()
                .find(|space| branch.game.legal_spaces().contains(space))
                .expect("opponent filler space");
            branch
                .play(&json!({"space":space,"detail":Detail::None}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("C025 + C061 must precede manual feeding");
        };
        assert_eq!(branch.game.public.players[0].supply.grain, grain_before);
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.grain,
            if accept_c061 { 0 } else { 1 }
        );
        assert_eq!(
            projected.players[0].supply.food,
            food_before + if accept_c061 { 7 } else { 5 }
        );
        assert_eq!(
            projected.players[0].bonus_points,
            bonus_before + i32::from(accept_c061)
        );
        c025_finish_manual_r7_and_verify_replay(&mut branch);
    }
}

/// CPU seats decline optional GrantedAction C025 (matching E115/B016/E015
/// and docs/card-acceptance-policy.md §2.3) and preserve manual feeding.
#[test]
fn last_cpu_c025_declines_optional_grant_before_manual_harvest() {
    use crate::baking_capability::tests::final_c025_game;
    // E064 is injected for test coverage only (held from default 2p pool).
    let game = final_c025_game(1, true);
    let grain = game.public.players[1].supply.grain;
    let food = game.public.players[1].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
    for _ in 0..3 {
        if matches!(session.pending, Some(PendingHarvest::Feeding(_))) {
            break;
        }
        let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .find(|space| session.game.legal_spaces().contains(space))
            .expect("opponent filler space");
        session
            .play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
    }
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU C025 must preserve manual feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[1].supply.grain, grain);
    assert_eq!(projected.players[1].supply.food, food);
    assert_eq!(projected.workers_placed, vec![2, 2]);
    c025_finish_manual_r7_and_verify_replay(&mut session);
}

/// Fireplace2 + C061 + 2 grain: the owner can explicitly bake 1 grain to leave
/// 1 grain for C061 (accept or decline), OR bake all 2 grain without C061.
#[test]
fn last_human_c025_bakes_with_physical_oven_and_exchange_card_before_manual_harvest() {
    use crate::baking_capability::tests::final_c025_exchange_game;
    use crate::baking_capability::{BakingSource, BakingSourceAllocation};
    let game = final_c025_exchange_game(0);
    assert!(
        !crate::baking_capability::can_open_typed_bake_grant(
            game.card_set.card_set(),
            &game.public.players[0],
        ),
        "precondition: C061 must hold the generic typed route closed"
    );
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let grain_before = session.game.public.players[0].supply.grain;
    let food_before = session.game.public.players[0].supply.food;
    let bonus_before = session.game.public.players[0].bonus_points;
    assert_eq!(grain_before, 2);
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "registered_bake_grant");
    assert_eq!(decision["source_card"], "C025");
    assert_eq!(decision["can_accept"], true);
    assert_eq!(decision["optional"], true);
    let id = decision["decision_id"].as_u64().unwrap();

    // Partial bake (1 of 2 grain) must offer C061.
    for accept_c061 in [false, true] {
        let mut branch = session.clone();
        let one = vec![BakingSourceAllocation {
            source: BakingSource::Major(Improvement::Fireplace2),
            grain: 1,
        }];
        branch
            .resolve_decision(&json!({"decision_id":id,"baking_sources":one}))
            .unwrap();
        let exchange = branch.view()["decision"].clone();
        assert_eq!(exchange["type"], "after_bake_bread_optional_exchange");
        assert_eq!(exchange["source_card"], "C061");
        let c061_id = exchange["decision_id"].as_u64().unwrap();
        branch
            .resolve_decision(&json!({"decision_id":c061_id,"confirmed":accept_c061}))
            .unwrap();
        for _ in 0..3 {
            if matches!(branch.pending, Some(PendingHarvest::Feeding(_))) {
                break;
            }
            let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
                .into_iter()
                .find(|space| branch.game.legal_spaces().contains(space))
                .expect("opponent filler space");
            branch
                .play(&json!({"space":space,"detail":Detail::None}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("C025 partial bake + C061 must precede feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.grain,
            if accept_c061 { 0 } else { 1 }
        );
        assert_eq!(
            projected.players[0].supply.food,
            food_before + if accept_c061 { 4 } else { 2 }
        );
        assert_eq!(
            projected.players[0].bonus_points,
            bonus_before + i32::from(accept_c061)
        );
        c025_finish_manual_r7_and_verify_replay(&mut branch);
    }

    // Full bake (2 of 2 grain) leaves 0 grain -> no C061 offer.
    let mut full = session;
    let two = vec![BakingSourceAllocation {
        source: BakingSource::Major(Improvement::Fireplace2),
        grain: 2,
    }];
    full.resolve_decision(&json!({"decision_id":id,"baking_sources":two}))
        .unwrap();
    assert!(full.view()["decision"].is_null());
    for _ in 0..3 {
        if matches!(full.pending, Some(PendingHarvest::Feeding(_))) {
            break;
        }
        let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .find(|space| full.game.legal_spaces().contains(space))
            .expect("opponent filler space");
        full.play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
    }
    let Some(PendingHarvest::Feeding(work)) = &full.pending else {
        panic!("C025 full bake must precede feeding");
    };
    let projected = work.preview(&full.game, None).unwrap();
    assert_eq!(projected.players[0].supply.grain, 0);
    assert_eq!(projected.players[0].supply.food, food_before + 4);
    assert_eq!(projected.players[0].bonus_points, bonus_before);
    c025_finish_manual_r7_and_verify_replay(&mut full);
}

/// E064 (injected for test coverage only; held from default 2p pool) + C061:
/// baking 1 grain on SimpleOven (+3 food) leaves 1 grain and chains C061.
#[test]
fn c025_last_human_minor_oven_and_c061_chains_before_manual_harvest() {
    use crate::baking_capability::tests::final_c025_minor_oven_exchange_game;
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let game = final_c025_minor_oven_exchange_game(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let food_before = session.game.public.players[0].supply.food;
    let bonus_before = session.game.public.players[0].bonus_points;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "registered_bake_grant");
    assert_eq!(decision["source_card"], "C025");
    let id = decision["decision_id"].as_u64().unwrap();
    let bake = vec![BakingSourceAllocation {
        source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
        grain: 1,
    }];
    session
        .resolve_decision(&json!({"decision_id":id,"baking_sources":bake}))
        .unwrap();
    let exchange = session.view()["decision"].clone();
    assert_eq!(exchange["type"], "after_bake_bread_optional_exchange");
    assert_eq!(exchange["source_card"], "C061");
    let c061_id = exchange["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id":c061_id,"confirmed":true}))
        .unwrap();
    for _ in 0..3 {
        if matches!(session.pending, Some(PendingHarvest::Feeding(_))) {
            break;
        }
        let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .find(|space| session.game.legal_spaces().contains(space))
            .expect("opponent filler space");
        session
            .play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
    }
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("C025 + E064 + C061 must precede feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[0].supply.grain, 0);
    assert_eq!(projected.players[0].supply.food, food_before + 5);
    assert_eq!(projected.players[0].bonus_points, bonus_before + 1);
    c025_finish_manual_r7_and_verify_replay(&mut session);
}

/// CPU counterpart with C061 played: CPU declines optional C025 and preserves
/// manual feeding and replay integrity.
#[test]
fn last_cpu_c025_with_exchange_card_declines_optional_grant_before_manual_harvest() {
    use crate::baking_capability::tests::final_c025_exchange_game;
    let game = final_c025_exchange_game(1);
    assert!(
        !crate::baking_capability::can_open_typed_bake_grant(
            game.card_set.card_set(),
            &game.public.players[1],
        ),
        "precondition: C061 must hold the generic typed route closed"
    );
    let grain = game.public.players[1].supply.grain;
    let food = game.public.players[1].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
    for _ in 0..3 {
        if matches!(session.pending, Some(PendingHarvest::Feeding(_))) {
            break;
        }
        let space = [Space::ReedBank, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .find(|space| session.game.legal_spaces().contains(space))
            .expect("opponent filler space");
        session
            .play(&json!({"space":space,"detail":Detail::None}))
            .unwrap();
    }
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU C025 must preserve manual feeding");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[1].supply.grain, grain);
    assert_eq!(projected.players[1].supply.food, food);
    assert_eq!(projected.workers_placed, vec![2, 2]);
    c025_finish_manual_r7_and_verify_replay(&mut session);
}

fn e148_web_session(seed: u64) -> Session {
    use crate::cards::card_set_for_game;

    let config = Config {
        players: 4,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards(config.clone(), card_set_for_game(4, true)).expect("E148 web game setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E148");
    }
    game.cards.undealt.retain(|id| id != "E148");
    game.cards.hands[0].push("E148".to_owned());
    game.public.active_player = 0;
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.pending = None;
    session
}

// CPU play can stop at a human placement before control returns to seat 0.
// Complete the work event before checking inventory or replaying the full log.
fn e148_finish_cpu_triggers(session: &mut Session) {
    for _ in 0..2 {
        if !session.game.has_pending() {
            break;
        }
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e148_place_triggered_reserved_stable");
        session
            .resolve_decision(&json!({"decision_id": offer["decision_id"], "site_index": 0}))
            .unwrap();
    }
    assert!(!session.game.has_pending());
}

#[test]
fn e148_web_offer_reserves_spaces_and_declines() {
    let mut session = e148_web_session(1481);
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "E148".into() },
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e148_reserve_stables");
    assert_eq!(offer["source_card"], "E148");
    assert_eq!(offer["player"], 0);
    assert_eq!(offer["max_stables"], 4);
    let candidates = offer["candidate_spaces"].as_array().unwrap().clone();
    assert_eq!(candidates.len(), 4);
    assert_eq!(candidates[0], json!(Space::GrainSeeds));
    assert_eq!(candidates[1], json!(Space::Farmland));
    assert_eq!(candidates[2], json!(Space::DayLaborer));
    assert_eq!(candidates[3], json!(Space::FarmExpansion));
    let id = offer["decision_id"].as_u64().unwrap();
    assert_eq!(session.game.public.players[0].available_stables(), 4);

    // Out-of-range indices, duplicates and non-arrays are rejected unchanged.
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": [4]}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": [0, 0]}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": "grain_seeds"}))
        .is_err());
    let owner = &session.game.public.players[0];
    assert!(owner.e148_reserved_spaces.is_empty());

    let mut reserve = session.clone();
    reserve
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": [0, 2]}))
        .unwrap();
    e148_finish_cpu_triggers(&mut reserve);
    let owner = &reserve.game.public.players[0];
    // CPU turns may already consume a reservation into the free stable from
    // E148's other-player trigger, which keeps the reserved+built total fixed.
    assert_eq!(
        owner.e148_reserved_spaces.len() + owner.occupied_stables(),
        2
    );
    assert_eq!(owner.available_stables(), 2);
    assert!(!reserve.game.has_pending());

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": []}))
        .unwrap();
    let owner = &decline.game.public.players[0];
    assert!(owner.e148_reserved_spaces.is_empty());
    assert_eq!(owner.available_stables(), 4);
    assert!(!decline.game.has_pending());
}

#[test]
fn e148_web_offer_accepts_reservations_up_to_max_stables() {
    let mut session = e148_web_session(1482);
    // Two built stables leave two unbuilt stables, so at most two spaces fit.
    for cell in [2usize, 3] {
        session.game.public.players[0].farm[cell].stable = true;
    }
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "E148".into() },
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e148_reserve_stables");
    assert_eq!(offer["max_stables"], 2);
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": [0, 1, 2]}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id": id, "e148_reserve_stables": [1, 3]}))
        .unwrap();
    let owner = &session.game.public.players[0];
    assert_eq!(owner.e148_reserved_spaces.len(), 2);
    assert!(owner.e148_reserved_spaces.contains(&Space::Farmland));
    assert!(owner.e148_reserved_spaces.contains(&Space::FarmExpansion));
    assert_eq!(owner.occupied_stables(), 2);
    assert_eq!(owner.available_stables(), 0);
}

// E138 家畜の専門家 (Livestock Expert): the printed effect forces the owner
// to pick one species and gain that many again, so the Web offer has no
// decline path, and the final worker's choice has to be replayed before the
// manual feeding editor opens (Issue #3915).
fn e138_before_play(last_harvest_worker: bool) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::RoundCard;

    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["E138".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E138");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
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
            .unwrap();
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            (opening[..2].contains(&RoundCard::Fencing)
                && opening.contains(&RoundCard::SheepMarket))
            .then_some(game)
        })
        .expect("Fencing by R2 and Sheep Market by R3");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for (round, second, detail) in [
        (1, Space::DayLaborer, Detail::None),
        (
            2,
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![6]],
            },
        ),
    ] {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, detail);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.round, 3);
    let amount = game.public.animal_accumulations[&Space::SheepMarket];
    let pasture = game.public.players[0].pastures[0].id;
    let mut take = AnimalPlan::discard_all(Animal::Sheep, amount - 1);
    take.to_pastures = vec![(pasture, 1)];
    work(&mut game, 0, Space::SheepMarket, Detail::Animals(take));
    work(&mut game, 1, Space::Fishing, Detail::None);
    if last_harvest_worker {
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::MeetingPlace, Detail::None);
        assert_eq!(game.public.round, 4);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(game.will_harvest_after_work(), last_harvest_worker);
    game
}

#[test]
fn e138_web_mandatory_species_choice_before_harvest_and_replay() {
    for last in [false, true] {
        let game = e138_before_play(last);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::Lessons, "detail":Detail::PlayOccupation {card_id:"E138".into()}}))
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "e138_animal_double");
        assert_eq!(decision["source_card"], "E138");
        assert_eq!(decision["options"], json!([[Animal::Sheep, 1]]));
        let id = decision["decision_id"].as_u64().unwrap();
        for bad in [
            json!({"decision_id":id + 1,"e138_option":0}),
            json!({"decision_id":id,"e138_option":1}),
            json!({"decision_id":id,"cancel":true}),
            json!({"decision_id":id,"e138_option":0,"amount":99}),
        ] {
            assert!(session.resolve_decision(&bad).is_err());
            assert_eq!(session.view()["decision"], decision);
        }
        if !last {
            // The non-final play keeps the choice on the game itself, so the
            // canonical save round-trips it before the answer.
            let saved = session.export_save().unwrap();
            let mut restored = Session::new(session.game.config.clone()).unwrap();
            restored.import_save(&saved).unwrap();
            assert_eq!(restored.view()["decision"], decision);
            assert_eq!(restored.export_save().unwrap(), saved);
        }
        let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
        session
            .resolve_decision(&json!({"decision_id":id,"e138_option":0}))
            .unwrap();
        if last {
            let Some(PendingHarvest::Feeding(work)) = &session.pending else {
                panic!("E138 must precede manual feeding");
            };
            let HarvestWork::PostWorkSequence { answers, .. } = work else {
                panic!("the E138 choice must be staged before the harvest");
            };
            // The mandatory species choice is answered, not declined.
            assert!(answers.iter().any(|answer| matches!(
                answer,
                PendingResolution::ChooseAnimalDouble {
                    animal: Animal::Sheep,
                    ..
                }
            )));
            // E138's receipt is the only sheep gain before the harvest
            // preview: the chosen species gains its amount again (1→2).
            let preview = work.preview(&session.game, None).unwrap();
            assert_eq!(preview.players[0].animal_count(Animal::Sheep), 2);
            e132_finish_web_harvest(&mut session, false);
            // The same R4 breeding then adds one more sheep (2→3).
            assert_eq!(
                session.game.public.players[0].animal_count(Animal::Sheep),
                3
            );
        } else {
            // The non-final play commits the gain on the game itself.
            assert_eq!(
                session.game.public.players[0].animal_count(Animal::Sheep),
                2
            );
            assert_eq!(session.view()["decision"], Value::Null);
        }
        replay::assert_session_replay(&mut session);
    }
}

#[test]
fn a115_web_sow_one_field_quotes_each_option_and_replays() {
    use crate::cards::per_card_generated::a115::tests::game_with_a115;
    use crate::engine::Action;

    let config = crate::web::Config::default();
    let mut game = game_with_a115(config.clone());
    let seat = game.public.active_player;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("using Forest must be legal");
    assert!(
        matches!(tr, crate::pending::Transition::Paused(_)),
        "Forest must grant the sow"
    );

    let mut session = crate::web::Session::new(config.clone()).unwrap();
    session.game = game;

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "sow_one_field");
    assert_eq!(decision["player"], 0);
    let id = decision["decision_id"].as_u64().unwrap();
    assert_eq!(decision["options"].as_array().unwrap().len(), 1);

    let option = decision["options"][0].clone();
    assert_eq!(option["cell"], 1);
    assert_eq!(option["crop"], "grain");

    let mut session = session.clone();
    session
        .resolve_decision(&json!({
            "decision_id": id,
            "sow_one_field_option": 0
        }))
        .unwrap();
    assert_eq!(
        session.game.public.players[seat].farm[1].tile,
        crate::model::Tile::Field {
            crop: Some(crate::model::Crop::Grain),
            remaining: 3,
        }
    );
    assert!(!session.game.has_pending());

    // game_with_a115 は A115 を手作業で配置するフィクスチャのため、deal 時点
    // からの有機 replay では再現できず、Session::import_save は
    // "replay prestate hash mismatch" で拒否する（E023/E130 の前例）。
    // 代わりに正規の保存経路が状態とハッシュを保存することを確認する。
    let saved = session.export_save().unwrap();
    let game_text = serde_json::to_string(&saved["game"]).unwrap();
    let restored: crate::model::Game = serde_json::from_str(&game_text).unwrap();
    assert_eq!(restored.state_hash(), session.game.state_hash());
    assert_eq!(restored.integrity_hash(), session.game.integrity_hash());
    assert_eq!(restored.pending(), session.game.pending());
    assert_eq!(restored.public, session.game.public);
}

fn a115_real_web_before_forest(final_worker: bool) -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};
    let actual = card_set_for_game(2, true)
        .definition("A115")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![vec!["A115".into()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..count {
                let id = format!("A115_WEB_{kind:?}_{seat}_{index}");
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
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 115,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A115".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 0, Space::Farmland, Detail::Plow { cell: 3 });
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    assert_eq!(game.public.round, 3);
    if final_worker {
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
        a129_use_space(&mut game, 1, Space::MeetingPlace, Detail::None);
        assert_eq!(game.public.round, 4);
        a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.will_harvest_after_work(), final_worker);
    game
}

// 実ゲーム流（R3/R4）での A115 必須種まき回帰。main のジェネリック
// `sow_one_field` 仕様（view/answer と最終ワーカー staging）に適合させて
// ある。非最終ワーカー: Forest 使用の直後に汎用 pending として提示。
// 最終ワーカー: 手動収穫の前に PostWorkSequence へ staging される。
#[test]
fn a115_real_web_mandatory_two_field_choice_native_save_and_final_harvest() {
    use crate::model::{Crop, Tile};
    for final_worker in [false, true] {
        let game = a115_real_web_before_forest(final_worker);
        let before = game.public.players[0].supply.grain;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::Forest,"detail":Detail::None}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "sow_one_field");
        assert_eq!(
            offer["options"],
            json!([
                {"cell":2,"crop":"grain","extra":false},{"cell":3,"crop":"grain","extra":false}
            ])
        );
        if !final_worker {
            let saved = session.export_save().unwrap();
            let mut restored = Session::new(session.game.config.clone()).unwrap();
            restored.import_save(&saved).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            session = restored;
        }
        let id = offer["decision_id"].as_u64().unwrap();
        for invalid in [
            json!({"decision_id":id+1,"sow_one_field_option":0}),
            json!({"decision_id":id,"sow_one_field_option":null}),
            json!({"decision_id":id,"sow_one_field_option":2}),
            json!({"decision_id":id}),
        ] {
            assert!(session.resolve_decision(&invalid).is_err());
            assert_eq!(session.view()["decision"], offer);
        }
        if !final_worker {
            // 直接 pending には cancel 経路がなく、必須の種まきは取り消せない。
            // staged（最終ワーカー）経路は staging 全体の取り消しを許す設計
            // （E130 の staged offer が cancellable なのと同じ）ため、この
            // 分岐でのみ主張する。
            assert!(session
                .resolve_decision(&json!({"decision_id":id,"cancel":true}))
                .is_err());
            assert_eq!(session.view()["decision"], offer);
        }
        for option in [0usize, 1] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"sow_one_field_option":option}))
                .unwrap();
            let chosen = 2 + option;
            let other = 3 - option;
            if final_worker {
                let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                    panic!("manual feeding expected");
                };
                let projected = work.final_work_projection(&branch.game).unwrap();
                assert_eq!(projected.public.players[0].supply.grain, before - 1);
                assert!(matches!(
                    projected.public.players[0].farm[chosen].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 3
                    }
                ));
                assert!(matches!(
                    projected.public.players[0].farm[other].tile,
                    Tile::Field {
                        crop: None,
                        remaining: 0
                    }
                ));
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
                assert!(matches!(
                    branch.game.public.players[0].farm[chosen].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 2
                    }
                ));
            } else {
                assert_eq!(branch.game.public.players[0].supply.grain, before - 1);
                assert!(matches!(
                    branch.game.public.players[0].farm[chosen].tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 3
                    }
                ));
            }
            assert!(matches!(
                branch.game.public.players[0].farm[other].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            ));
            let saved = branch.export_save().unwrap();
            let mut replay = Session::new(branch.game.config.clone()).unwrap();
            replay.import_save(&saved).unwrap();
            assert_eq!(replay.game.public, branch.game.public);
        }
    }
}

#[test]
fn a015_build_stable_web_offer_and_resolution() {
    use crate::model::{Config, Game, Good};

    let config = Config {
        seed: 42,
        ..Config::default()
    };
    let set = crate::cards::card_set_for_game(2, true);
    let mut game = Game::with_cards(config.clone(), set).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A015");
    }
    game.cards.undealt.retain(|id| id != "A015");
    game.public.players[0].played_cards.push("A015".into());
    game.public.players[0].supply.set(Good::Wood, 4);
    game.public.active_player = 0;
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "build_stable");
    assert_eq!(decision["source_card"], "A015");
    assert_eq!(decision["wood_cost"], 1);
    let id = decision["decision_id"].as_u64().unwrap();
    let sites = decision["valid_sites"].as_array().unwrap();
    let index = sites.len() - 1;
    let site = sites[index].as_u64().unwrap() as usize;
    for bad in [
        json!({"decision_id":id + 1,"build_stable_site":0}),
        json!({"decision_id":id,"build_stable_site":sites.len()}),
    ] {
        assert!(session.resolve_decision(&bad).is_err());
        assert_eq!(session.view()["decision"], decision);
    }

    let mut accept = session.clone();
    accept
        .resolve_decision(&json!({"decision_id":id,"build_stable_site":index}))
        .unwrap();
    assert_eq!(accept.game.public.players[0].supply.wood, 6);
    assert!(accept.game.public.players[0].farm[site].stable);

    session
        .resolve_decision(&json!({"decision_id":id,"build_stable_site":null}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.wood, 7);
    assert_eq!(session.game.public.players[0].occupied_stables(), 0);
}

#[test]
fn a015_final_forest_choice_precedes_manual_harvest_and_replays() {
    use crate::cards::{card_set_for_game, CardKind};

    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "A015");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        seed: 42,
        ..Config::default()
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A015".into(),
            },
        ),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "build_stable");
    assert!(session.view()["save_blocker"].is_string());
    assert!(session.export_save().is_err());
    for site in [Some(0), None] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],"build_stable_site":site
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow the stable decision");
        };
        assert!(branch.view()["save_blocker"].is_string());
        let preview = work.preview(&branch.game, None).unwrap();
        let expected = usize::from(site.is_some());
        assert_eq!(preview.players[0].occupied_stables(), expected);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding must follow feeding");
        };
        assert!(branch.view()["save_blocker"].is_string());
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(branch.game.public.players[0].occupied_stables(), expected);
        assert!(branch.view()["save_blocker"].is_null());
        let mut restored = session.clone();
        restored
            .import_save(&branch.export_save().unwrap())
            .unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
}

fn assert_worker_stable_replay(session: &mut Session) {
    let saved = session.export_save().unwrap();
    session.import_save(&saved).unwrap();
    let replay = Game::replay_with_setup_and_start_player(
        session.game.config.clone(),
        (*session.game.card_set).clone(),
        session.game.log.initial_hands.clone(),
        session.game.log.initial_start_player_override,
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, session.game.public);
}

fn worker_stable_fixture(source: &str, last: bool) -> (Game, Action, u32) {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let cards = card_set_for_game(2, true);
    let featured_kind = if source == "A015" {
        CardKind::MinorImprovement
    } else {
        CardKind::Occupation
    };
    let mut hands = vec![vec![source.to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != source);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == featured_kind);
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
            .unwrap();
            let mut opening = game.public.revealed.clone();
            opening.extend(game.hidden_round_deck.iter().rev().take(1).copied());
            opening.contains(&RoundCard::Fencing).then_some(game)
        })
        .expect("Fencing by R2");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    if source == "A015" {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: source.into(),
            },
        );
    } else {
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: source.into(),
            },
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
    }
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    if source == "D089" {
        assert_eq!(game.public.round, 2);
        return (
            game,
            Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![6]],
                },
            },
            4,
        );
    }
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 3);
    if last {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::MeetingPlace, Detail::None);
        assert_eq!(game.public.round, 4);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    (
        game,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        0,
    )
}

#[test]
fn a015_and_d089_web_use_native_stable_sites_cost_decline_and_replay() {
    for (source, last) in [("A015", false), ("A015", true), ("D089", false)] {
        let (game, action, fence_cost) = worker_stable_fixture(source, last);
        assert_eq!(game.will_harvest_after_work(), last);
        let starting_wood = game.public.players[0].supply.wood;
        let starting_stock = game.public.players[0].available_stables();
        let gained_wood = if source == "A015" {
            game.public.accumulations[&Space::Forest]
        } else {
            0
        };
        let cost = u32::from(source == "A015");
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space":action.space,"detail":action.detail}))
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "build_stable");
        assert_eq!(decision["source_card"], source);
        assert_eq!(decision["wood_cost"], cost);
        let sites = decision["valid_sites"].as_array().unwrap();
        let index = sites.len() - 1;
        let cell = sites[index].as_u64().unwrap() as usize;
        let id = decision["decision_id"].as_u64().unwrap();
        for bad in [
            json!({"decision_id":id+1,"build_stable_site":index}),
            json!({"decision_id":id,"build_stable_site":sites.len()}),
            json!({"decision_id":id,"build_stable_site":index,"wood_cost":cost+1}),
        ] {
            assert!(session.resolve_decision(&bad).is_err());
            assert_eq!(session.view()["decision"], decision);
        }
        // The Web session stages the entire action until the stable choice is committed.
        assert!(session.view()["save_blocker"].is_string());
        assert!(session.export_save().is_err());
        assert_eq!(session.view()["decision"], decision);
        for accept in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({
                    "decision_id":id,"build_stable_site":accept.then_some(index)
                }))
                .unwrap();
            if last {
                let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                    panic!("A015 must precede manual feeding");
                };
                let preview = work.preview(&branch.game, None).unwrap();
                let owner = &preview.players[0];
                assert_eq!(owner.farm[cell].stable, accept);
                assert_eq!(
                    owner.supply.wood,
                    starting_wood + gained_wood - fence_cost - cost * u32::from(accept)
                );
                e132_finish_web_harvest(&mut branch, false);
            }
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.farm[cell].stable, accept);
            assert_eq!(
                owner.available_stables(),
                starting_stock - usize::from(accept)
            );
            assert_eq!(
                owner.supply.wood,
                starting_wood + gained_wood - fence_cost - cost * u32::from(accept)
            );
            assert!(branch.view()["save_blocker"].is_null());
            assert_worker_stable_replay(&mut branch);
        }
    }
}

/// Issue #3917: a card-triggered optional renovation (`PendingKind::Renovate`)
/// reaches the human through the Web layer. A013 改築事業所 grants a free
/// renovation at play time, so seat 0's MeetingPlace play pauses on the plain
/// offer; the Web view must name it and both answers must resolve it.
fn a013_web_renovation_offer_game(start: usize) -> (Config, Game) {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 2,
        seed: 13,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    assert!(
        set.definition("A013").is_some(),
        "A013 must be in the 2-player pool"
    );
    let named = ["A013"];
    let mut hands = vec![vec!["A013".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(cards.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let game = Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, start)
        .expect("A013 Web fixture");
    (config, game)
}

#[test]
fn a013_web_card_renovation_offer_confirms_and_declines() {
    use crate::engine::Detail;
    use crate::model::House;

    let (config, mut game) = a013_web_renovation_offer_game(0);
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(config).expect("web session");
    session.game = game;
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "A013".to_owned() },
        }))
        .expect("A013 is playable at the MeetingPlace");
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "renovate_offer");
    assert_eq!(decision["source_card"], "A013");
    assert_eq!(decision["player"], 0);
    assert_eq!(
        decision["cost"],
        serde_json::json!("free_building_resources")
    );
    assert_eq!(decision["target_house"], "clay");
    assert_eq!(decision["payment"], json!([]));
    assert_eq!(decision["pile_payment"], json!([]));
    let id = decision["decision_id"].as_u64().expect("decision id");
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    let saved = session.export_save().unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], decision);
    let before = session.game.public.players[0].supply.clone();

    for bad in [
        json!({"decision_id": id, "renovate_confirmed": true, "extra": 1}),
        json!({"decision_id": id + 1, "renovate_confirmed": true}),
        json!({"decision_id": id, "renovate_confirmed": "yes"}),
    ] {
        let mut rejected = session.clone();
        assert!(rejected.resolve_decision(&bad).is_err());
        assert_eq!(rejected.game.public.players[0].supply, before);
        assert_eq!(rejected.game.public.players[0].house, House::Wood);
    }

    let mut accept = session.clone();
    accept
        .resolve_decision(&json!({"decision_id": id, "renovate_confirmed": true}))
        .expect("confirming the card renovation resolves");
    assert_eq!(accept.game.public.players[0].house, House::Clay);
    // A013 pays no building resources and no reed for this renovation.
    assert_eq!(accept.game.public.players[0].supply, before);

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id": id, "renovate_confirmed": false}))
        .expect("declining the card renovation resolves");
    assert_eq!(decline.game.public.players[0].house, House::Wood);
    assert_eq!(decline.game.public.players[0].supply, before);
    assert!(decline.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "A013"));
}

#[test]
fn a013_web_final_worker_renovation_precedes_feeding() {
    use crate::model::House;

    let (config, mut game) = a013_web_renovation_offer_game(1);
    for round in 1..=4 {
        for space in [Space::ClayPit, Space::Forest, Space::Fishing] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        if round < 4 {
            game.apply(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "A013".to_owned() },
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "renovate_offer");
    for confirmed in [true, false] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({
                "decision_id": offer["decision_id"], "renovate_confirmed": confirmed,
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("expected manual feeding")
        };
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            preview.players[0].house,
            if confirmed { House::Clay } else { House::Wood }
        );
    }
}

#[test]
fn b128_web_quotes_discounted_material_and_reed_before_confirmation() {
    use crate::model::{House, Improvement, RoundCard, Tile};

    let config = Config {
        players: 3,
        seed: 128,
        additional_action_space_enabled: false,
    };
    let mut set = crate::cards::card_set_for_game(3, true);
    if set.definition("B128").is_none() {
        set.definitions
            .push(crate::cards::card_definition("B128").unwrap());
    }
    let mut game = Game::with_cards(config.clone(), set).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "B128");
    }
    game.cards.undealt.retain(|id| id != "B128");
    game.public.active_player = 0;
    game.public.round = 2;
    game.public.revealed = vec![RoundCard::MajorImprovement];
    let owner = &mut game.public.players[0];
    owner.played_cards.push("B128".into());
    owner.farm[1].tile = Tile::Room;
    owner.supply.clay = 3;
    owner.supply.reed = 1;

    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::MajorImprovement,
            "detail": Detail::Buy { improvement: Improvement::Fireplace2, instant_bake: 0 },
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "renovate_offer");
    assert_eq!(offer["source_card"], "B128");
    assert_eq!(offer["target_house"], "clay");
    assert_eq!(
        offer["payment"],
        json!([{"good":"clay","amount":1},{"good":"reed","amount":1}])
    );
    assert_eq!(offer["pile_payment"], json!([]));
    let before = &session.game.public.players[0].supply;
    assert_eq!((before.clay, before.reed), (1, 1));
    session
        .resolve_decision(&json!({
            "decision_id": offer["decision_id"], "renovate_confirmed": true,
        }))
        .unwrap();
    let owner = &session.game.public.players[0];
    assert_eq!(owner.house, House::Clay);
    assert_eq!((owner.supply.clay, owner.supply.reed), (0, 0));
}

/// Issue #3921 fixture: three seats, cards enabled, `held` in seat 0's hand
/// and `played` in seat 0's played area. The named cards never enter another
/// hand or the undealt deck, so a played copy is the only copy in the game.
fn renovation_payment_web_game(held: &str, played: &[&str]) -> (Config, Game) {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 3,
        seed: 3921,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(3, true);
    let named: Vec<&str> = std::iter::once(held)
        .chain(played.iter().copied())
        .collect();
    for id in &named {
        assert!(
            set.definition(id).is_some(),
            "{id} must be in the 3-player pool"
        );
    }
    let mut hands = vec![vec![held.to_owned()], Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(cards.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0)
        .expect("renovation payment fixture");
    for hand in &mut game.cards.hands {
        hand.retain(|id| !named.contains(&id.as_str()));
    }
    game.cards
        .undealt
        .retain(|id| !named.contains(&id.as_str()));
    game.cards.hands[0].push(held.to_owned());
    for id in played {
        game.public.players[0].played_cards.push((*id).to_owned());
    }
    game.public.active_player = 0;
    (config, game)
}

/// Goods a Web renovation quote spends, sorted so the assertion never depends
/// on the `ALL_GOODS` emission order.
fn renovation_quote_spend(quote: &Value) -> Vec<(String, u64)> {
    let mut goods: Vec<(String, u64)> = quote["payment"]
        .as_array()
        .expect("a renovation quote exposes a payment array")
        .iter()
        .map(|part| {
            (
                part["good"].as_str().expect("good name").to_owned(),
                part["amount"].as_u64().expect("good amount"),
            )
        })
        .collect();
    goods.sort();
    goods
}

/// Move the round track forward without replaying every placement of the
/// skipped rounds. `Game::validate` requires `revealed.len() == round` and a
/// 14-card round deck, so the skipped rounds' cards come off the hidden deck,
/// and the Major Improvement space is kept on the revealed track so the
/// printed action stays legal.
fn reveal_rounds_to(game: &mut Game, round: u8) {
    use crate::model::RoundCard;

    while game.public.round < round {
        let card = game
            .hidden_round_deck
            .pop()
            .expect("the round deck holds the unrevealed rounds");
        game.public.revealed.push(card);
        game.public.round += 1;
    }
    if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
        // Swap the last revealed card with the Major Improvement card still in
        // the hidden deck, so the round deck stays a 14-card permutation.
        let last = game.public.revealed.len() - 1;
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::MajorImprovement)
        {
            game.hidden_round_deck[pos] = game.public.revealed[last];
            game.public.revealed[last] = RoundCard::MajorImprovement;
        }
    }
}

/// Issue #3921 P1: `PendingKind::RenovationPayment` is the owner's payment
/// choice, and B145 薪木集め makes the wood-for-reed substitution legal next
/// to the printed charge. A normal Web turn must hold that wait and pay the
/// payment the owner picked, not a headless default.
#[test]
fn b128_b145_web_payment_choice_pays_wood_and_resumes_the_turn() {
    use crate::model::{House, Improvement, Tile};

    let (config, mut game) = renovation_payment_web_game("A014", &["B128", "B145"]);
    reveal_rounds_to(&mut game, 2);
    {
        let owner = &mut game.public.players[0];
        // Three rooms print a 3-clay renovation, so B128's 2-clay discount
        // leaves 1 clay + 1 reed (or 1 clay + 1 wood through B145).
        owner.farm[1].tile = Tile::Room;
        owner.supply.clay = 3;
        owner.supply.reed = 1;
        owner.supply.wood = 2;
    }
    let mut session = Session::new(config).expect("web session");
    session.game = game;
    session
        .play(&json!({
            "space": Space::MajorImprovement,
            "detail": Detail::Buy { improvement: Improvement::Fireplace2, instant_bake: 0 },
        }))
        .expect("the Major Improvement use is legal");

    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "renovate_offer", "decision: {offer}");
    assert_eq!(offer["source_card"], "B128", "decision: {offer}");
    assert_eq!(offer["target_house"], "clay", "decision: {offer}");
    assert_eq!(offer["payment_choice"], true, "decision: {offer}");
    assert_eq!(offer["ordinary"], true, "decision: {offer}");
    assert_eq!(
        renovation_quote_spend(&offer),
        vec![("clay".to_owned(), 1), ("reed".to_owned(), 1)],
        "the printed charge is quoted as the ordinary payment"
    );
    assert_eq!(
        renovation_quote_spend(&offer["wood"]),
        vec![("clay".to_owned(), 1), ("wood".to_owned(), 1)],
        "B145 replaces the reed with one wood: {offer}"
    );
    let id = offer["decision_id"].as_u64().expect("decision id");

    // Fake or unusable answers never spend anything.
    let before = session.game.public.players[0].supply.clone();
    for bad in [
        json!({"decision_id": id + 1, "renovation_payment": "wood"}),
        json!({"decision_id": id, "renovation_payment": "wood", "extra": 1}),
        json!({"decision_id": id, "renovation_payment": "free"}),
        json!({"decision_id": id, "renovation_payment": true}),
        json!({"decision_id": id, "renovate_confirmed": "yes"}),
    ] {
        let mut rejected = session.clone();
        assert!(
            rejected.resolve_decision(&bad).is_err(),
            "accepted an unoffered answer {bad}"
        );
        assert_eq!(rejected.game.public.players[0].supply, before);
        assert_eq!(rejected.game.public.players[0].house, House::Wood);
    }

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "renovation_payment": "decline"}))
        .expect("declining the optional renovation resolves");
    let owner = &declined.game.public.players[0];
    assert_eq!(owner.house, House::Wood);
    assert_eq!(owner.supply, before);

    session
        .resolve_decision(&json!({"decision_id": id, "renovation_payment": "wood"}))
        .expect("the wood substitution pays the renovation");
    let owner = &session.game.public.players[0];
    assert_eq!(owner.house, House::Clay, "the wood payment renovates");
    assert_eq!(
        (owner.supply.clay, owner.supply.reed, owner.supply.wood),
        (0, 1, 1),
        "one clay and one wood were paid; the reed is untouched"
    );
    assert!(session.game.pending().is_none());
    assert!(
        session.view()["decision"].is_null(),
        "no decision is left after the payment"
    );
    assert_eq!(
        session.game.public.workers_placed[0], 1,
        "the work turn completed and play resumed"
    );
}

/// Issue #3921 P1 (loss of a legal renovation): with B145 薪木集め and no
/// reed the printed charge is unaffordable while the wood payment is legal,
/// so `renovation_offer` hands out `RenovationPayment { ordinary: false }`.
/// The Web turn must offer exactly that wood payment plus the decline.
#[test]
fn b145_web_renovation_payment_without_a_reed_offers_the_wood_payment() {
    use crate::model::House;

    let (config, mut game) = renovation_payment_web_game("B001", &["B145"]);
    {
        let owner = &mut game.public.players[0];
        // B001 costs 3 wood and then gains 5 clay; two rooms print a 2-clay
        // renovation that also needs one reed the owner does not have.
        owner.supply.wood = 4;
        owner.supply.clay = 0;
        owner.supply.reed = 0;
        owner.supply.food = 2;
    }
    let mut session = Session::new(config).expect("web session");
    session.game = game;
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "B001".to_owned() },
        }))
        .expect("B001 is playable at the MeetingPlace");

    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "renovate_offer", "decision: {offer}");
    assert_eq!(offer["source_card"], "B001", "decision: {offer}");
    assert_eq!(offer["payment_choice"], true, "decision: {offer}");
    assert_eq!(
        offer["ordinary"], false,
        "the printed charge is unaffordable without a reed: {offer}"
    );
    assert_eq!(offer["payment"], json!([]), "decision: {offer}");
    assert_eq!(
        renovation_quote_spend(&offer["wood"]),
        vec![("clay".to_owned(), 2), ("wood".to_owned(), 1)],
        "the wood payment is quoted from the settled charge: {offer}"
    );
    let id = offer["decision_id"].as_u64().expect("decision id");

    let before = session.game.public.players[0].supply.clone();
    assert_eq!((before.clay, before.reed, before.wood), (5, 0, 1));
    for bad in [
        json!({"decision_id": id, "renovation_payment": "ordinary"}),
        json!({"decision_id": id, "renovate_confirmed": true}),
        json!({"decision_id": id + 1, "renovation_payment": "wood"}),
        json!({"decision_id": id, "renovation_payment": "wood", "extra": 1}),
    ] {
        let mut rejected = session.clone();
        assert!(
            rejected.resolve_decision(&bad).is_err(),
            "accepted an impossible payment {bad}"
        );
        assert_eq!(rejected.game.public.players[0].supply, before);
        assert_eq!(rejected.game.public.players[0].house, House::Wood);
    }

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "renovation_payment": "decline"}))
        .expect("declining the optional renovation resolves");
    assert_eq!(declined.game.public.players[0].house, House::Wood);
    assert_eq!(declined.game.public.players[0].supply, before);

    session
        .resolve_decision(&json!({"decision_id": id, "renovation_payment": "wood"}))
        .expect("the wood payment resolves without a reed");
    let owner = &session.game.public.players[0];
    assert_eq!(owner.house, House::Clay);
    assert_eq!(
        (owner.supply.clay, owner.supply.reed, owner.supply.wood),
        (3, 0, 0),
        "two clay and one wood were paid"
    );
    assert!(session.game.pending().is_none());
    assert!(session.view()["decision"].is_null());
    assert_eq!(session.game.public.workers_placed[0], 1);
    assert!(
        session.game.cards.hands[1].iter().any(|id| id == "B001"),
        "the traveling card still passes left after the payment"
    );
    assert!(!session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B001"));
}

/// Issue #3921: the same payment wait must be held when the card-triggered
/// renovation is the last work of a harvest round, where the Web layer stages
/// the post-work sequence before feeding.
#[test]
fn b128_b145_web_payment_choice_is_held_before_the_harvest() {
    use crate::model::{House, Improvement, Tile};

    let (config, mut game) = renovation_payment_web_game("A014", &["B128", "B145"]);
    reveal_rounds_to(&mut game, 4);
    {
        let owner = &mut game.public.players[0];
        owner.farm[1].tile = Tile::Room;
        owner.supply.clay = 4;
        owner.supply.reed = 1;
        owner.supply.wood = 2;
        owner.supply.food = 8;
    }
    // The fixture places every worker but seat 0's last one, so this action
    // closes the work phase and the Web layer stages the pre-harvest sequence.
    let quota = game.public.work_quota.clone();
    game.public.workers_placed = vec![
        quota[0].saturating_sub(1),
        quota.get(1).copied().unwrap_or(0),
        quota.get(2).copied().unwrap_or(0),
    ];
    game.public.players[1].supply.food = 8;
    game.public.players[2].supply.food = 8;
    assert!(
        game.will_harvest_after_work(),
        "the fixture must place the last worker of a harvest round"
    );

    let mut session = Session::new(config).expect("web session");
    session.game = game;
    session
        .play(&json!({
            "space": Space::MajorImprovement,
            "detail": Detail::Buy { improvement: Improvement::Fireplace2, instant_bake: 0 },
        }))
        .expect("the final-worker Major Improvement use is legal");

    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "renovate_offer", "decision: {offer}");
    assert_eq!(offer["source_card"], "B128", "decision: {offer}");
    assert_eq!(offer["payment_choice"], true, "decision: {offer}");
    assert_eq!(
        renovation_quote_spend(&offer["wood"]),
        vec![("clay".to_owned(), 1), ("wood".to_owned(), 1)],
        "decision: {offer}"
    );
    let id = offer["decision_id"].as_u64().expect("decision id");
    // The staged post-work sequence deliberately refuses to save while the
    // card choice and the harvest are still open (the C015 precedent), so the
    // held payment is proven by the answer itself, not by a save round-trip.
    assert!(
        session.export_save().is_err(),
        "a held payment before the harvest is not a save point"
    );

    // The pre-harvest staging answers the payment through the queued post-work
    // replay, so the charge is applied when the harvest runs; what this test
    // pins is that the answered wait is consumed and the harvest starts.
    session
        .resolve_decision(&json!({"decision_id": id, "renovation_payment": "wood"}))
        .expect("the staged wood payment resolves before feeding");
    assert!(
        matches!(&session.pending, Some(PendingHarvest::Feeding(_))),
        "the held payment continues into the harvest feed"
    );
    assert!(
        session.view()["decision"].is_null(),
        "the answered payment wait is gone before the harvest"
    );
    assert_eq!(
        session.game.public.players[0].house,
        House::Wood,
        "the staged charge is applied by the queued harvest replay, not here"
    );
}

#[test]
fn c015_write_browser_fixtures() {
    if let Some(dir) = std::env::var_os("AGRICOLA_C015_FIXTURE_DIR") {
        let dir = std::path::PathBuf::from(dir);
        for (name, final_worker) in [("normal", false), ("final", true)] {
            let game = crate::cards::per_card_generated::c015::real_game_for_test(final_worker);
            let mut session = Session::new(game.config.clone()).unwrap();
            session.game = game;
            let save = session.export_save().unwrap();
            std::fs::write(
                dir.join(format!("{name}.json")),
                serde_json::to_vec(&save).unwrap(),
            )
            .unwrap();
            let mut restored = Session::new(session.game.config.clone()).unwrap();
            restored.import_save(&save).unwrap();
            assert_eq!(restored.game.public, session.game.public);
        }
    }
}

#[test]
fn c015_last_pig_market_fences_before_manual_harvest_and_replays() {
    use crate::engine::AnimalPlan;
    use crate::model::Animal;
    let game = crate::cards::per_card_generated::c015::real_game_for_test(true);
    let count = game.public.animal_accumulations[&Space::PigMarket];
    let wood = game.public.players[0].supply.wood;
    let mut plan = AnimalPlan::discard_all(Animal::Boar, count - 1);
    plan.pet = true;
    let action = json!({
        "space": Space::PigMarket,
        "detail": Detail::Animals(plan),
    });
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.save_json().unwrap();
    session.play(&action).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c015_fences");
    assert_eq!(offer["source_card"], "C015");
    assert_eq!(offer["cancellable"], true);
    assert!(session.export_save().is_err());
    let stale_id = offer["decision_id"].clone();
    session
        .resolve_decision(&json!({"decision_id":stale_id,"cancel":true}))
        .unwrap();
    assert_eq!(session.game.save_json().unwrap(), before);
    session.play(&action).unwrap();
    let offer = session.view()["decision"].clone();
    assert_ne!(offer["decision_id"], stale_id);
    let mut rejected = session.clone();
    assert!(rejected
        .resolve_decision(&json!({"decision_id":stale_id,"detail":null}))
        .is_err());
    assert_eq!(rejected.view()["decision"], offer);
    for confirmed in [false, true] {
        let mut branch = session.clone();
        let detail = confirmed.then(|| Detail::Fence {
            pastures: vec![vec![1]],
        });
        branch
            .resolve_decision(&json!({
                "decision_id": offer["decision_id"], "detail": detail,
            }))
            .unwrap();
        if confirmed {
            let placement = branch.view()["decision"].clone();
            assert_eq!(placement["type"], "c015_market_placement");
            assert_eq!(placement["amount"], count);
            assert_eq!(
                placement["player_projection"]["pastures"][0]["cells"],
                json!([1])
            );
            assert_ne!(placement["decision_id"], offer["decision_id"]);
            assert_eq!(branch.game.save_json().unwrap(), before);
            let mut plan = AnimalPlan::discard_all(Animal::Boar, count - 1);
            plan.to_pastures = vec![(0, 1)];
            assert!(branch
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"plan":plan}))
                .is_err());
            assert_eq!(branch.view()["decision"], placement);
            branch
                .resolve_decision(&json!({"decision_id":placement["decision_id"],"plan":plan}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("C015 must finish the original final worker before manual feeding");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            preview.players[0].supply.wood,
            wood - if confirmed { 4 } else { 0 }
        );
        assert_eq!(preview.players[0].pastures.len(), usize::from(confirmed));
        assert_eq!(preview.players[0].animal_count(Animal::Boar), 1);
        assert_eq!(branch.game.save_json().unwrap(), before);
        assert!(branch.export_save().is_err());
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding must follow feeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 10);
        assert_eq!(
            branch.game.public.players[0].pastures.len(),
            usize::from(confirmed)
        );
        let save = branch.export_save().unwrap();
        let mut restored = Session::new(branch.game.config.clone()).unwrap();
        restored.import_save(&save).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
}

fn d115_real_r7_before_last_worker(owner: usize) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let opponent = 1 - owner;
    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D115");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for seat in [owner, opponent] {
            hands[seat].extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3254,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    let mut sheep_taken = false;
    let mut grain_taken = 0usize;
    let mut fields_plowed = 0usize;
    let mut stables_built = false;
    let mut d115_played = false;
    while !(game.public.round == 7 && game.public.workers_placed.iter().sum::<u8>() == 3) {
        let active = game.public.active_player;
        let used = &game.public.used;
        let action = if active == owner {
            let sheep_stock = game
                .public
                .animal_accumulations
                .get(&Space::SheepMarket)
                .copied()
                .unwrap_or(0);
            if !d115_played && !used.contains(&Space::Lessons) {
                d115_played = true;
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "D115".into(),
                    },
                }
            } else if game.public.players[owner].supply.food < 5
                && !used.contains(&Space::DayLaborer)
            {
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                }
            } else if !stables_built
                && game.public.players[owner].supply.wood >= 6
                && !used.contains(&Space::FarmExpansion)
            {
                stables_built = true;
                Action {
                    space: Space::FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![],
                        stables: vec![12, 13, 14],
                    },
                }
            } else if !sheep_taken
                && stables_built
                && game.public.round >= 5
                && sheep_stock >= 2
                && !used.contains(&Space::SheepMarket)
            {
                sheep_taken = true;
                let mut take = AnimalPlan::discard_all(Animal::Sheep, sheep_stock - 2);
                take.to_stables = vec![12, 13];
                Action {
                    space: Space::SheepMarket,
                    detail: Detail::Animals(take),
                }
            } else if fields_plowed < 2 && !used.contains(&Space::Farmland) {
                let cell =
                    crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[owner])[0];
                fields_plowed += 1;
                Action {
                    space: Space::Farmland,
                    detail: Detail::Plow { cell },
                }
            } else if grain_taken < 2 && !used.contains(&Space::GrainSeeds) {
                grain_taken += 1;
                Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                }
            } else if !stables_built && !used.contains(&Space::Forest) {
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                }
            } else if !used.contains(&Space::Fishing) {
                Action {
                    space: Space::Fishing,
                    detail: Detail::None,
                }
            } else if !used.contains(&Space::DayLaborer) {
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                }
            } else {
                Action {
                    space: Space::ReedBank,
                    detail: Detail::None,
                }
            }
        } else if !used.contains(&Space::Fishing) {
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            }
        } else if !used.contains(&Space::ClayPit) {
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            }
        } else if !used.contains(&Space::ReedBank) {
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            }
        } else {
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            }
        };
        game.apply_with_harvest_policy(action, &SimpleHarvestDetails)
            .expect("setup turn must succeed");
    }
    assert!(d115_played && stables_built && sheep_taken && fields_plowed == 2 && grain_taken >= 2);
    assert!(game.public.players[owner].supply.food >= 4);
    assert_eq!(game.public.players[owner].animal_count(Animal::Sheep), 2);
    game
}

#[test]
fn d115_real_web_r7_breeding_sow_enforces_cap_and_cpu_decline() {
    use crate::model::{Crop, Tile};
    let game = d115_real_r7_before_last_worker(0);
    let last_space = [
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::Forest,
    ]
    .into_iter()
    .find(|s| !game.public.used.contains(s))
    .expect("free last space");
    let mut forged = game.clone();
    forged.enqueue_harvest_offer(crate::harvest_window_and_adjacency::QueuedHarvestOffer {
        offer: crate::harvest_window_and_adjacency::HarvestDecisionOffer {
            offer_id: "external-d115".into(),
            card_id: "D115".into(),
            player: 0,
            stage: HarvestSubStage::BreedingPhase,
            discard_down_to: vec![],
            follow_up: Some(HarvestFollowUpAction::Sow),
            optional: true,
        },
        follow_up_choices: vec![],
    });
    let forged_before = forged.save_json().unwrap();
    assert!(Game::load_json(&forged_before).is_err());
    assert!(forged
        .apply_with_plans(
            Action {
                space: last_space,
                detail: Detail::None
            },
            None,
            None,
            &SimpleHarvestDetails
        )
        .is_err());
    assert_eq!(forged.save_json().unwrap(), forged_before);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: last_space,
        detail: Detail::None
    }));
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding expected")
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    let plan = BreedingPlan::simple(&fed.players[0]);
    assert_eq!(
        crate::cards::per_card_generated::d115::kept_newborns(&plan),
        1
    );
    session.harvest(&json!({"breeding": plan})).unwrap();

    // This harvest came through the logged Web action path, so the pending
    // D115 offer and its frozen continuation must survive save/replay.
    let pending_save = session.game.save_json().unwrap();
    let restored = Game::load_json(&pending_save).unwrap();
    assert_eq!(restored.pending(), session.game.pending());

    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d115_breeding_sow");
    assert_eq!(offer["source_card"], "D115");
    assert_eq!(offer["max_fields"], 1);
    let id = offer["decision_id"].as_u64().unwrap();
    let options: Vec<Plant> = serde_json::from_value(offer["options"].clone()).unwrap();
    let grain_opts: Vec<Plant> = options
        .iter()
        .filter(|p| p.crop == Crop::Grain && !p.extra)
        .cloned()
        .collect();
    assert!(grain_opts.len() >= 2, "two empty plowed fields expected");
    let grain0 = grain_opts[0].clone();
    let grain1 = grain_opts[1].clone();

    let before = session.game.public.clone();
    let mut forged = session.game.clone();
    let pending = forged.pending_mut().unwrap();
    let PendingKind::HarvestDecisionWindow(payload) = &pending.kind else {
        panic!("actual D115 offer")
    };
    let duplicate = crate::harvest_window_and_adjacency::QueuedHarvestOffer {
        offer: payload.offer.clone(),
        follow_up_choices: vec![],
    };
    let crate::pending::Continuation::HarvestWindow(window) = &mut pending.continuation else {
        panic!("actual harvest continuation")
    };
    window.remaining_offers.push(duplicate);
    assert!(Game::load_json(&forged.save_json().unwrap()).is_err());

    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "plantings": [grain0.clone()]}))
        .is_err());
    assert!(session
        .resolve_decision(
            &json!({"decision_id": id, "plantings": [grain0.clone(), grain1.clone()]})
        )
        .is_err());
    assert_eq!(session.game.public, before);

    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"decision_id": id, "plantings": accept.then_some(vec![grain0.clone()])}),
            )
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        let owner = &branch.game.public.players[0];
        assert_eq!(
            owner.supply.grain,
            before.players[0].supply.grain - u32::from(accept)
        );
        assert_eq!(
            owner.farm[grain0.cell].tile,
            Tile::Field {
                crop: accept.then_some(Crop::Grain),
                remaining: if accept { 3 } else { 0 }
            }
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }

    let mut cpu = d115_real_r7_before_last_worker(1);
    let cpu_last_space = [
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::Forest,
    ]
    .into_iter()
    .find(|s| !cpu.public.used.contains(s))
    .expect("free last space");
    let transition = cpu
        .apply_with_plans(
            Action {
                space: cpu_last_space,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(
        matches!(transition, Transition::Paused(ref p) if p.player == 1 && p.d115_sow_options().is_some())
    );
    let before_cpu = cpu.public.players[1].supply.clone();
    finish_cpu_final_bonus(&mut cpu).unwrap();
    assert_eq!(cpu.public.round, 8);
    assert!(!cpu.has_pending());
    assert_eq!(cpu.public.players[1].supply.grain, before_cpu.grain);
    assert_eq!(
        Game::load_json(&cpu.save_json().unwrap()).unwrap().public,
        cpu.public
    );
}

#[test]
fn e010_real_web_r3_owner_builds_room_with_native_detail_after_other_last_worker() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    assert!(set.definition("E010").is_some());
    let mut hands = vec![vec!["E010".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E010");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 10003,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E010".to_owned(),
        },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::Forest, Detail::None);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
    assert_eq!(game.public.active_player, 1);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
    assert!(
        matches!(transition, Transition::Paused(ref p) if p.player == 0 && crate::returning_home::is_straw_hat_offer(p))
    );
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.wood, 6);
    assert_eq!(game.public.players[0].supply.reed, 2);
    assert_eq!(game.public.players[0].rooms(), 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let view = session.view();
    let decision = &view["decision"];
    assert_eq!(decision["source_card"], "E010");
    assert!(decision["options"]
        .as_array()
        .unwrap()
        .contains(&json!(Space::FarmExpansion)));
    assert!(view["detail_hints"]["farm_expansion"]["room_cells"]
        .as_array()
        .unwrap()
        .contains(&json!(1)));
    let id = decision["decision_id"].as_u64().unwrap();
    let before = session.game.state_hash();
    assert!(session.resolve_decision(&json!({
        "decision_id":id, "returning_home_response":{"space":Space::FarmExpansion,"detail":Detail::None}
    })).is_err());
    assert_eq!(session.game.state_hash(), before);
    assert_eq!(session.view()["decision"], *decision);
    let save = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).unwrap();
    assert_eq!(restored.view()["decision"], *decision);
    restored
        .resolve_decision(&json!({
            "decision_id":id,"returning_home_response":{"space":Space::FarmExpansion,
                "detail":Detail::Build {rooms:vec![1],stables:vec![]}}
        }))
        .unwrap();
    assert_eq!(restored.game.public.players[0].rooms(), 3);
    assert_eq!(restored.game.public.players[0].supply.wood, 1);
    assert_eq!(restored.game.public.players[0].supply.reed, 0);
    assert_eq!(restored.game.public.round, 4);
    replay::assert_session_replay(&mut restored);
}

#[test]
fn b015_web_offers_and_builds_a_pasture_from_the_gained_forest_wood() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Pasture, Tile};

    let config = Config {
        players: 2,
        seed: 15,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    assert!(set.definition("B015").is_some());
    let mut hands = vec![vec!["B015".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B015");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    let owner = &mut game.public.players[0];
    owner.played_cards.push("B015".into());
    owner.farm[2].tile = Tile::Pasture { id: 0 };
    owner.farm[3].tile = Tile::Pasture { id: 1 };
    owner.pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: None,
        quantity: 0,
    });
    owner.pastures.push(Pasture {
        id: 1,
        cells: vec![3],
        animal: None,
        quantity: 0,
    });
    for cell in [2usize, 3usize] {
        owner.fences.extend(crate::model::cell_edges(cell));
    }
    game.public.accumulations.insert(Space::Forest, 3);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Forest, "detail": "None"}))
        .unwrap();

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "b015_pasture");
    assert_eq!(decision["source_card"], "B015");
    let proposals = decision["hints"]["proposals"].as_array().unwrap();
    assert!(
        proposals
            .iter()
            .any(|proposal| proposal["pastures"] == json!([[4]])),
        "cell 4 is the affordable single-cell pasture: {proposals:?}"
    );
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(
            &json!({"decision_id": id, "detail": Detail::Fence { pastures: vec![vec![99]] }})
        )
        .is_err());

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "detail": null}))
        .unwrap();
    assert!(!declined.game.has_pending());
    assert!(!matches!(
        declined.game.public.players[0].farm[4].tile,
        Tile::Pasture { .. }
    ));

    session
        .resolve_decision(
            &json!({"decision_id": id, "detail": Detail::Fence { pastures: vec![vec![4]] }}),
        )
        .unwrap();
    assert!(!session.game.has_pending());
    assert!(matches!(
        session.game.public.players[0].farm[4].tile,
        Tile::Pasture { .. }
    ));
}

fn d107_before_round_end(target: u8, limited_grain: bool, extra: Option<(usize, &str)>) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let cards = card_set_for_game(2, true);
    assert!(cards.definition("E132").is_some());
    let mut hands = vec![vec!["E132".to_owned()], Vec::new()];
    if let Some((seat, id)) = extra {
        hands[seat].push(id.to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|d| {
            let reserved = d.id == "E132" || extra.is_some_and(|(_, id)| d.id == id);
            !reserved && d.kind == kind
        });
        for hand in &mut hands {
            let count = if kind == CardKind::Occupation {
                7 - hand.len()
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|d| d.id.clone()));
        }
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
            2 if matches!(extra, Some((0, _))) => Space::Lessons,
            3 if extra == Some((0, "D099")) => Space::ClayPit,
            _ if round == target && extra == Some((0, "D107")) => Space::ClayPit,
            2..=7 if matches!(extra, Some((_, "D107"))) && limited_grain => Space::ReedBank,
            5..=7 if limited_grain => Space::ReedBank,
            2..=7 => Space::GrainSeeds,
            _ => Space::VegetableSeeds,
        };
        let detail = if round == 1 {
            Detail::PlayOccupation {
                card_id: "E132".into(),
            }
        } else if let (2, Some((0, id))) = (round, extra) {
            Detail::PlayOccupation { card_id: id.into() }
        } else {
            Detail::None
        };
        work(&mut game, 0, first, detail);
        if let (2, Some((1, id))) = (round, extra) {
            work(
                &mut game,
                1,
                Space::Lessons,
                Detail::PlayOccupation { card_id: id.into() },
            );
        } else if round == target && extra == Some((1, "D107")) {
            work(&mut game, 1, Space::ClayPit, Detail::None);
        } else {
            work(&mut game, 1, Space::Forest, Detail::None);
        }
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
    if target != 3 {
        assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
    }
    session
}

// Issue #3908: a real round-end `ReturningHomeOp::Choice` (D107 釣鐘鋳造師)
// must reach the client through the generic `returning_home_decision`
// channel, the same channel that carries the D102 return-stable offer next to
// its dedicated `return_stable_for_minor` view. The frozen options keep their
// labels, cost and payout so `web/index.html` can render one button per
// option, and an index answer is validated against the frozen option count
// before any state changes.
#[test]
fn d107_web_choice_presents_labelled_options_and_answers_by_index() {
    use crate::model::Good;

    let mut session = d107_before_round_end(3, false, Some((0, "D107")));
    let food_before = session.game.public.players[0].supply.get(Good::Food);
    let saved = session.export_save().unwrap();
    session.import_save(&saved).unwrap();
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "returning_home_decision");
    assert_eq!(view["source_card"], "D107");
    assert_eq!(view["op"]["op"], "choice");
    assert_eq!(view["op"]["allow_decline"], true, "decline stays open");
    let options = view["options"].as_array().expect("frozen options");
    assert_eq!(options.len(), 2);
    assert_eq!(options[0]["label"], "discard_all_clay_for_food");
    assert_eq!(options[0]["cost"]["clay"], 3);
    assert_eq!(options[0]["gain_goods"]["food"], 3);
    assert_eq!(options[1]["label"], "discard_all_clay_for_points");
    assert_eq!(options[1]["cost"]["clay"], 3);
    assert_eq!(options[1]["gain_points"], 1);
    let id = view["decision_id"].as_u64().expect("decision id");

    let mut out_of_range = session.clone();
    let bad = json!({"decision_id": id, "returning_home_response": 2});
    assert!(out_of_range.resolve_decision(&bad).is_err());
    assert_eq!(
        out_of_range.game.public.players[0].supply.get(Good::Clay),
        3,
        "a rejected answer keeps every clay"
    );

    let mut declined = session.clone();
    let decline = json!({"decision_id": id, "returning_home_response": null});
    let declined_ok = declined.resolve_decision(&decline);
    assert!(declined_ok.is_ok(), "the owner may decline");
    let owner = &declined.game.public.players[0];
    assert_eq!(owner.supply.get(Good::Clay), 3);
    assert_eq!(owner.supply.get(Good::Food), food_before);
    assert_eq!(owner.bonus_points, 0);
    assert_eq!(declined.game.public.round, 4);

    let mut accepted = session;
    let take_food = json!({"decision_id": id, "returning_home_response": 0});
    let accepted_ok = accepted.resolve_decision(&take_food);
    assert!(accepted_ok.is_ok(), "the food choice answers the pause");
    let owner = &accepted.game.public.players[0];
    assert_eq!(owner.supply.get(Good::Clay), 0, "all clay is discarded");
    assert_eq!(owner.supply.get(Good::Food), food_before + 3);
    assert_eq!(owner.bonus_points, 0);
    assert_eq!(accepted.game.public.round, 4);
}

#[test]
fn d107_final_harvest_keeps_choice_with_or_without_an_affordable_e132_bonus() {
    for no_grain in [true, false] {
        let mut session = d107_before_round_end(14, no_grain, Some((0, "D107")));
        e132_finish_web_harvest(&mut session, false);
        if !no_grain {
            let bonus = session.view()["decision"].clone();
            assert_eq!(bonus["source_card"], "E132");
            session
                .resolve_decision(&json!({"decision_id": bonus["decision_id"], "count": 0}))
                .unwrap();
        }
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["source_card"], "D107");
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        assert_eq!(session.view()["decision"], offer);
        let before = &session.game.public.players[0];
        assert!(before.supply.clay > 0);
        for response in [json!(null), json!(1)] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({
                    "decision_id": offer["decision_id"],
                    "returning_home_response": response
                }))
                .unwrap();
            assert!(branch.game.public.finished);
            let owner = &branch.game.public.players[0];
            if response.is_null() {
                assert_eq!(owner.supply.clay, before.supply.clay);
                assert_eq!(owner.bonus_points, before.bonus_points);
            } else {
                assert_eq!(owner.supply.clay, 0);
                assert_eq!(owner.bonus_points, before.bonus_points + 1);
            }
        }
    }
}

#[test]
fn cpu_d107_declines_after_human_final_bonus_and_finishes_the_game() {
    for no_grain in [true, false] {
        let mut session = d107_before_round_end(14, no_grain, Some((1, "D107")));
        let clay = session.game.public.players[1].supply.clay;
        assert!(clay > 0);
        e132_finish_web_harvest(&mut session, false);
        if !no_grain {
            let bonus = session.view()["decision"].clone();
            assert_eq!(bonus["source_card"], "E132");
            session
                .resolve_decision(&json!({"decision_id": bonus["decision_id"], "count": 0}))
                .unwrap();
        }
        assert!(session.game.public.finished);
        assert!(!session.decision_pending());
        assert_eq!(session.game.public.players[1].supply.clay, clay);
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        assert!(session.game.public.finished);
    }
}

// Real four-player deal; no supply, hand, round or occupancy injection.
#[test]
fn e148_actual_last_r4_reservation_precedes_manual_harvest_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(4, true);
    let mut hands = vec![vec!["E148".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E148");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 148,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [
            (1, Space::Forest),
            (2, Space::ClayPit),
            (3, Space::ReedBank),
            (0, Space::DayLaborer),
            (1, Space::Fishing),
            (2, Space::GrainSeeds),
            (3, Space::TravelingPlayers),
        ] {
            a129_use_space(&mut game, seat, space, Detail::None);
        }
        if round < 4 {
            a129_use_space(&mut game, 0, Space::Hollow, Detail::None);
        }
    }
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.active_player, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Lessons,
        "detail": Detail::PlayOccupation { card_id: "E148".into() }}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e148_reserve_stables");
    assert_eq!(offer["source_card"], "E148");
    assert_eq!(offer["max_stables"], 4);
    let id = offer["decision_id"].as_u64().unwrap();
    let saved = session.game.save_json().unwrap();
    for invalid in [
        json!({"decision_id": id+1, "e148_reserve_stables":[0]}),
        json!({"decision_id": id, "e148_reserve_stables":[0,0]}),
        json!({"decision_id": id, "e148_reserve_stables":[4]}),
        json!({"decision_id": id, "e148_reserve_stables":[], "extra":true}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.game.save_json().unwrap(), saved);
        assert_eq!(session.view()["decision"], offer);
    }
    for take in [false, true] {
        let mut branch = session.clone();
        let selected = if take { vec![0, 2] } else { vec![] };
        branch
            .resolve_decision(&json!({"decision_id":id, "e148_reserve_stables":selected}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow reservation");
        };
        let projected = work.final_work_projection(&branch.game).unwrap();
        let owner = &projected.public.players[0];
        assert_eq!(owner.e148_reserved_spaces.len(), if take { 2 } else { 0 });
        assert_eq!(owner.available_stables(), if take { 2 } else { 4 });
        assert!(owner.played_cards.iter().any(|c| c == "E148"));
        branch
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let projected = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding": BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        if branch.game.has_pending() {
            let offer = branch.view()["decision"].clone();
            let save = branch.export_save().unwrap();
            branch.import_save(&save).unwrap();
            assert_eq!(branch.view()["decision"], offer);
        }
        e148_finish_cpu_triggers(&mut branch);
        replay::assert_session_replay(&mut branch);
    }
}

// Real deal and two legal B015 offers: the first builds an existing pasture,
// the second has stored wood beyond the new Forest payout.
#[test]
fn b015_real_web_hints_are_only_payable_new_pastures() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Tile;
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B015".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B015");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2853,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    a129_use_space(&mut game, 0, Space::Forest, Detail::None);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B015".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::ReedBank, Detail::None);
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(PendingResolution::AfterWorkerBuildPastureFromGainedWood {
        detail: Some(Detail::Fence {
            pastures: vec![vec![4]],
        }),
    })
    .unwrap();
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::ReedBank, Detail::None);
    assert_eq!(game.public.round, 3);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Forest,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b015_pasture");
    assert_eq!(offer["wood_budget"], 3);
    let id = offer["decision_id"].as_u64().unwrap();
    let owner = &session.game.public.players[0];
    let old_wood = owner.supply.wood;
    assert!(old_wood > 3);
    assert_eq!(owner.pastures.len(), 1);
    let hints = &offer["hints"];
    assert_eq!(hints["available_wood"], 3);
    assert_eq!(hints["available_clay"], 0);
    assert_eq!(hints["extendable_cells"], json!([]));
    let proposals = hints["proposals"].as_array().unwrap();
    assert!(!proposals.is_empty());
    // No split, existing region, substitute or over-budget candidate; each
    // displayed quote must actually settle through the real Web endpoint.
    for proposal in proposals {
        assert_eq!(proposal["kind"], "new");
        let regions: Vec<Vec<usize>> =
            serde_json::from_value(proposal["pastures"].clone()).unwrap();
        assert_eq!(regions.len(), 1);
        assert!(regions[0]
            .iter()
            .all(|&cell| matches!(owner.farm[cell].tile, Tile::Empty)));
        let cost = proposal["cost_wood"].as_u64().unwrap() as u32;
        assert!(cost <= 3);
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"detail":Detail::Fence{pastures:regions}}))
            .unwrap();
        assert_eq!(branch.game.public.players[0].supply.wood, old_wood - cost);
        assert_eq!(branch.game.public.players[0].pastures.len(), 2);
        assert_eq!(branch.game.public.players[0].free_fence_wood, 0);
        replay::assert_session_replay(&mut branch);
    }
    let saved = session.export_save().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"detail":Detail::Fence{pastures:vec![vec![4]]}}))
        .is_err());
    assert_eq!(session.export_save().unwrap(), saved);
}

fn e087_real_before_last(target: u8, with_d130: bool) -> Session {
    e087_real_before_last_with_conservator(target, with_d130, false, false)
}

fn e087_real_before_last_with_conservator(
    target: u8,
    with_d130: bool,
    conservator: bool,
    stone: bool,
) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(3, true);
    let mut hands = vec![vec!["E087".to_owned()], vec![], vec![]];
    if with_d130 {
        hands[0].push("D130".to_owned());
    }
    if conservator {
        hands[0].push("A087".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "E087"
                && (!with_d130 || card.id != "D130")
                && (!conservator || card.id != "A087")
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6 - usize::from(with_d130) - usize::from(conservator)
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 8709,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    for round in 1..=target {
        assert_eq!(game.public.round, round);
        a129_use_space(&mut game, 1, Space::Grove, Detail::None);
        a129_use_space(&mut game, 2, Space::Hollow, Detail::None);
        a129_use_space(
            &mut game,
            0,
            if (conservator && round == 2) || (with_d130 && round == 6) {
                Space::DayLaborer
            } else if stone && round == target {
                Space::WesternQuarry
            } else if matches!(round, 3 | 4) {
                Space::Forest
            } else {
                Space::ClayPit
            },
            Detail::None,
        );
        a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
        a129_use_space(&mut game, 2, Space::GrainSeeds, Detail::None);
        if round == target {
            break;
        }
        if round == 1 {
            a129_use_space(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E087".into(),
                },
            );
        } else if conservator && round == 2 {
            a129_use_space(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A087".into(),
                },
            );
        } else {
            a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
        }
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
}

fn e087_finish_manual_harvest(session: &mut Session, round: u8) {
    assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("E087 must preserve manual breeding");
    };
    let projected = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, round + 1);
    replay::assert_session_replay(session);
}

#[test]
fn e087_real_r7_r9_web_material_or_reed_discount_and_decline() {
    use crate::model::House;
    for round in [7, 9] {
        let mut session = e087_real_before_last(round, false);
        session
            .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "work_phase_end_renovate");
        assert_eq!(offer["source_card"], "E087");
        let id = offer["decision_id"].as_u64().unwrap();
        let choices = offer["options"].as_array().unwrap();
        assert!(choices.iter().any(|v| v["choice"] == "material"));
        assert!(choices.iter().any(|v| v["choice"] == "reed"));
        let old = session.game.public.players[0].clone();
        let used = session.game.public.workers_placed.clone();
        let saved = session.export_save().unwrap();
        for invalid in [
            json!({"decision_id":id+1,"e087_choice":"material","target_house":"clay"}),
            json!({"decision_id":id,"e087_choice":"no_resource_cost","target_house":"clay"}),
            json!({"decision_id":id,"e087_choice":"reed","target_house":"clay","extra":true}),
            json!({"decision_id":id,"e087_choice":"reed"}),
            json!({"decision_id":id,"e087_choice":"reed","target_house":"stone"}),
            json!({"decision_id":id,"e087_choice":"decline","target_house":"clay"}),
        ] {
            assert!(session.resolve_decision(&invalid).is_err());
            assert_eq!(session.export_save().unwrap(), saved);
        }
        session.import_save(&saved).unwrap();
        assert_eq!(session.view()["decision"], offer);
        for choice in ["decline", "material", "reed"] {
            let mut branch = session.clone();
            let answer = if choice == "decline" {
                json!({"decision_id":id,"e087_choice":choice})
            } else {
                json!({"decision_id":id,"e087_choice":choice,"target_house":"clay"})
            };
            branch.resolve_decision(&answer).unwrap();
            let owner = &branch.game.public.players[0];
            assert_eq!(branch.game.public.workers_placed, used);
            match choice {
                "material" => {
                    assert_eq!(owner.house, House::Clay);
                    assert_eq!(owner.supply.clay, old.supply.clay - 1);
                    assert_eq!(owner.supply.reed, old.supply.reed - 1);
                }
                "reed" => {
                    assert_eq!(owner.house, House::Clay);
                    assert_eq!(owner.supply.clay, old.supply.clay - 2);
                    assert_eq!(owner.supply.reed, old.supply.reed);
                }
                _ => {
                    assert_eq!(owner.house, House::Wood);
                    assert_eq!(owner.supply, old.supply);
                }
            }
            e087_finish_manual_harvest(&mut branch, round);
        }
    }
}

#[test]
fn e087_d130_real_same_owner_can_order_both_without_losing_manual_harvest() {
    use crate::model::House;
    let mut session = e087_real_before_last(7, true);
    // R6 Day Laborer genuinely earns the second occupation fee after R4 harvest.
    let food = session.game.public.players[0].supply.food;
    assert!(food >= 1);
    session
        .play(
            &json!({"space":Space::Lessons,"detail":Detail::PlayOccupation{card_id:"D130".into()}}),
        )
        .unwrap();
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.food, food - 1);
    assert!(owner.played_cards.iter().any(|card| card == "D130"));
    let before = owner.clone();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "e087_d130_order");
    let order_id = order["decision_id"].as_u64().unwrap();
    let order_save = session.export_save().unwrap();
    session.import_save(&order_save).unwrap();
    assert_eq!(session.view()["decision"], order);
    for first in ["D130", "E087"] {
        for build in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":order_id,"e087_first":first}))
                .unwrap();
            for expected in [first, if first == "D130" { "E087" } else { "D130" }] {
                let offer = branch.view()["decision"].clone();
                assert_eq!(offer["source_card"], expected);
                let id = offer["decision_id"].as_u64().unwrap();
                if expected == "D130" {
                    let sites = if build {
                        let site = offer["default_sites"][0].as_u64().expect("affordable room");
                        json!([site])
                    } else {
                        json!([])
                    };
                    branch
                        .resolve_decision(&json!({"decision_id":id,"sites":sites}))
                        .unwrap();
                } else {
                    branch
                        .resolve_decision(
                            &json!({"decision_id":id,"e087_choice":"reed","target_house":"clay"}),
                        )
                        .unwrap();
                }
            }
            // Both accept orders must settle the current room/renovation price,
            // not the quote before the preceding optional effect.
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.house, House::Clay);
            assert_eq!(owner.rooms(), before.rooms() + usize::from(build));
            let (wood_cost, clay_cost, reed_cost) = match (first, build) {
                ("D130", true) => (5, 3, 2),
                ("E087", true) => (0, 7, 2),
                _ => (0, 2, 0),
            };
            assert_eq!(owner.supply.wood, before.supply.wood - wood_cost);
            assert_eq!(owner.supply.clay, before.supply.clay - clay_cost);
            assert_eq!(owner.supply.reed, before.supply.reed - reed_cost);
            assert!(branch.view()["decision"].is_null());
            e087_finish_manual_harvest(&mut branch, 7);
        }
    }
}

#[test]
fn e087_conservator_can_choose_clay_or_direct_stone_without_losing_harvest() {
    use crate::model::House;
    for with_stone in [false, true] {
        let mut session = e087_real_before_last_with_conservator(9, false, true, with_stone);
        session
            .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
            .unwrap();
        let owner = &session.game.public.players[0];
        assert!(owner.has_conservator);
        assert_eq!(owner.house, House::Wood);
        assert!(owner.supply.clay >= 2);
        if with_stone {
            assert!(owner.supply.stone >= 2);
        } else {
            assert_eq!(owner.supply.stone, 0);
        }
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "work_phase_end_renovate");
        let id = offer["decision_id"].as_u64().unwrap();
        let options = offer["options"].as_array().unwrap();
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        assert_eq!(session.view()["decision"], offer);
        for (target, house, available) in [
            ("clay", House::Clay, true),
            ("stone", House::Stone, with_stone),
        ] {
            for choice in ["material", "reed"] {
                let shown = options
                    .iter()
                    .any(|option| option["target_house"] == target && option["choice"] == choice);
                assert_eq!(shown, available);
                let mut branch = session.clone();
                let result = branch.resolve_decision(
                    &json!({"decision_id":id,"e087_choice":choice,"target_house":target}),
                );
                if !available {
                    assert!(result.is_err());
                    assert_eq!(branch.export_save().unwrap(), saved);
                    continue;
                }
                result.unwrap();
                assert_eq!(branch.game.public.players[0].house, house);
                e087_finish_manual_harvest(&mut branch, 9);
            }
        }
    }
}

fn e015_before_forest(last: bool) -> Game {
    e015_before_forest_for_owner(last, 0)
}

fn e015_before_forest_for_owner(last: bool, owner: usize) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let cards = card_set_for_game(2, true);
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[owner].push("E015".to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E015");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == owner && kind == CardKind::MinorImprovement);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 4015,
            additional_action_space_enabled: true,
        },
        cards,
        hands,
        owner,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        let seat = if seat == 0 { owner } else { 1 - owner };
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E015".into(),
        },
    );
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::ResourceMarket, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    if last {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::MeetingPlace, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 4);
    } else {
        assert_eq!(game.public.round, 2);
    }
    assert_eq!(game.public.players[owner].supply.stone, 1);
    assert!(game.public.players[owner].pastures.is_empty());
    assert_eq!(game.will_harvest_after_work(), last);
    game
}

#[test]
fn e015_web_native_fences_return_stone_decline_and_replay() {
    for last in [false, true] {
        let game = e015_before_forest(last);
        let before_wood = game.public.players[0].supply.wood;
        let gained = game.public.accumulations[&Space::Forest];
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space":Space::Forest,"detail":Detail::None}))
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "e015_fences");
        assert!(!decision["hints"]["proposals"]
            .as_array()
            .unwrap()
            .is_empty());
        let id = decision["decision_id"].as_u64().unwrap();
        for bad in [
            json!({"decision_id":id+1,"detail":Detail::Fence {pastures:vec![vec![6]]}}),
            json!({"decision_id":id,"detail":Detail::Fence {pastures:vec![vec![0]]}}),
            json!({"decision_id":id,"detail":Detail::None}),
            json!({"decision_id":id,"detail":null,"stone":0}),
        ] {
            assert!(session.resolve_decision(&bad).is_err());
            assert_eq!(session.view()["decision"], decision);
        }
        if !last {
            // The live (non-final) game is paused at the unresolved E015
            // decision, so a full event replay is not available yet.
            // Verify the save/import path instead; the resolved branches
            // below are replayed with assert_session_replay.
            let saved = session.export_save().unwrap();
            session.import_save(&saved).unwrap();
            assert_eq!(session.view()["decision"], decision);
        }
        let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
        for accept in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"detail":
                accept.then_some(Detail::Fence {pastures:vec![vec![6]]})}))
                .unwrap();
            if last {
                let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                    panic!("E015 must precede manual feeding");
                };
                let preview = work.preview(&branch.game, None).unwrap();
                assert_eq!(preview.players[0].pastures.len(), usize::from(accept));
                assert_eq!(preview.players[0].supply.stone, 1 - u32::from(accept));
                assert_eq!(
                    preview
                        .space_extra_goods
                        .get(&Space::Forest)
                        .and_then(|goods| goods.get(&Good::Stone))
                        .copied()
                        .unwrap_or(0),
                    u32::from(accept)
                );
                e132_finish_web_harvest(&mut branch, false);
            }
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.pastures.len(), usize::from(accept));
            assert_eq!(
                owner.supply.wood,
                before_wood + gained - 4 * u32::from(accept)
            );
            assert_eq!(owner.supply.stone, 1 - u32::from(accept));
            let deposited = branch
                .game
                .public
                .space_extra_goods
                .get(&Space::Forest)
                .and_then(|goods| goods.get(&Good::Stone))
                .copied()
                .unwrap_or(0);
            if !last {
                assert_eq!(deposited, u32::from(accept));
            }
            replay::assert_session_replay(&mut branch);
        }
    }
}

#[test]
fn e015_real_cpu_native_decline_and_final_worker_harvest() {
    for last in [false, true] {
        let game = e015_before_forest_for_owner(last, 1);
        assert_eq!(game.public.active_player, 1);
        let before = game.public.players[1].clone();
        let gained = game.public.accumulations[&Space::Forest];
        let action = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        let (transition, _) = game.probe_action(&action).unwrap();
        let Transition::Paused(offer) = transition else {
            panic!("legal CPU turn must reach the native E015 choice");
        };
        assert!(nail_basket_fences(&offer, 1));
        assert_eq!(
            cpu_nail_basket_default(&offer),
            Some(PendingResolution::AfterWorkerPlaceStoneBuildFences { detail: None })
        );
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        if last {
            assert!(session.try_cpu_candidate(&action));
            let Some(PendingHarvest::Feeding(work)) = &session.pending else {
                panic!("CPU E015 decline must preserve human feeding");
            };
            let preview = work.preview(&session.game, None).unwrap();
            assert_eq!(preview.players[1].supply.stone, before.supply.stone);
            assert_eq!(preview.players[1].supply.wood, before.supply.wood + gained);
            assert_eq!(preview.players[1].pastures, before.pastures);
            e132_finish_web_harvest(&mut session, false);
        } else {
            // Exercise the real native pause and the Web CPU answer dispatch.
            assert!(matches!(
                session.game.apply_with_decisions(action).unwrap(),
                Transition::Paused(_)
            ));
            session.advance_cpu().unwrap();
            assert!(!session.game.has_pending());
            assert_eq!(session.game.public.active_player, 0);
        }
        let owner = &session.game.public.players[1];
        assert_eq!(owner.supply.stone, before.supply.stone);
        assert_eq!(owner.supply.wood, before.supply.wood + gained);
        assert_eq!(owner.pastures, before.pastures);
        replay::assert_session_replay(&mut session);
    }
}

#[test]
fn b069_web_free_action_hints_expose_anytime_placement() {
    use crate::cards::verified_basic_card_set;

    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions
        .push(crate::cards::per_card_generated::b069::card_definition());
    let config = Config {
        players: 2,
        seed: 69,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config.clone(), set).expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B069");
    }
    game.cards.undealt.retain(|id| id != "B069");
    game.public.start_player = 0;
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("B069".into());
    game.public.players[0].card_points += 1;
    while game.public.round < 5 {
        game.start_round().expect("round start must succeed");
    }
    game.public.active_player = 0;
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.food = 2;
    let mut session = Session::new(config).unwrap();
    session.game = game;
    let placements = session.view()["free_action_hints"]["future_round_placements"].clone();
    assert!(
        placements.as_array().is_some_and(|list| !list.is_empty()),
        "B069 must be exposed in the Web anytime picker: {placements}"
    );
    let action = placements[0].clone();
    assert_eq!(
        session
            .preview_action(&json!({"kind": "free", "action": action.clone()}))
            .unwrap()["legal"],
        true
    );
    session.free(&json!({"action": action})).unwrap();
    assert_eq!(session.game.public.players[0].supply.clay, 0);
    assert_eq!(session.game.public.players[0].supply.food, 0);
}

#[test]
fn b024_web_free_action_hint_declares_lasso() {
    let mut set = crate::cards::verified_basic_card_set(2).expect("two-player base set");
    if set.definition("B024").is_none() {
        set.definitions.push(
            crate::cards::verified_band_b_cards()
                .into_iter()
                .find(|card| card.id == "B024")
                .expect("B024 in band B"),
        );
    }
    let config = Config {
        players: 2,
        seed: 24,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config.clone(), set).expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B024");
    }
    game.cards.undealt.retain(|id| id != "B024");
    while !game
        .public
        .revealed
        .contains(&crate::model::RoundCard::SheepMarket)
    {
        game.start_round().expect("round start must succeed");
    }
    game.public.start_player = 0;
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("B024".to_owned());
    game.grant_b024_consecutive_bonus(0);
    let mut session = Session::new(config).unwrap();
    session.game = game;
    let action = session.view()["free_action_hints"]["b024_lasso"].clone();
    assert!(
        !action.is_null(),
        "B024 lasso declaration must be exposed: {action}"
    );
    session.free(&json!({"action": action})).unwrap();
    assert_eq!(session.game.public.consecutive_bonus_remaining[0], 2);
}

fn c125_real_web_game() -> Game {
    c125_real_web_game_for_owner(0)
}

fn c125_real_web_game_for_owner(owner: usize) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    assert!(set.definition("C125").is_some());
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[owner].push("C125".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C125");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == owner {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 125,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap()
}

fn c125_real_web_r1_three_workers(game: &mut Game) {
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C125".into(),
        },
    );
    a129_use_space(game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(game, 0, Space::GrainSeeds, Detail::None);
}

#[test]
fn c125_real_web_round_opening_owner_choice_with_either_start_player_and_save() {
    for starter in [0, 1] {
        let mut game = c125_real_web_game();
        c125_real_web_r1_three_workers(&mut game);
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space: if starter == 1 {
                Space::MeetingPlace
            } else {
                Space::Fishing
            },
            detail: Detail::None,
        }));
        session.advance_cpu().unwrap();
        assert_eq!(session.game.public.round, 2);
        assert_eq!(session.game.public.active_player, starter);
        assert_eq!(session.game.pending().unwrap().player, 0);
        let view = session.view()["decision"].clone();
        assert_eq!(view["type"], "c125_night_placement");
        assert!(view["options"]
            .as_array()
            .unwrap()
            .contains(&json!(Space::Forest)));
        assert!(!view["options"]
            .as_array()
            .unwrap()
            .contains(&json!(Space::Fishing)));
        let amount = session.game.public.accumulations[&Space::Forest];
        assert!(amount > 0);
        assert_eq!(session.game.public.workers_placed[0], 0);
        let saved = session.export_save().unwrap();
        let mut restored = Session::new(session.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], view);
        let id = view["decision_id"].as_u64().unwrap();
        for invalid in [
            json!({"decision_id":id+1,"space":Space::Forest}),
            json!({"decision_id":id,"space":Space::Fishing}),
            json!({"decision_id":id,"space":Space::Forest,"amount":100}),
        ] {
            assert!(restored.resolve_decision(&invalid).is_err());
            assert_eq!(restored.export_save().unwrap(), saved);
        }
        for accept in [false, true] {
            let space = accept.then_some(Space::Forest);
            let mut native = restored.game.clone();
            native
                .resolve_pending_and_resume(PendingResolution::BeforeWorkPhaseWorkerPlacement {
                    space,
                })
                .unwrap();
            assert_eq!(native.public.active_player, starter);
            let mut branch = restored.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"space":space}))
                .unwrap();
            assert_eq!(
                branch.game.public.players[0].supply.wood,
                if accept { amount } else { 0 }
            );
            assert_eq!(branch.game.public.workers_placed[0], u8::from(accept));
            if accept {
                assert_eq!(
                    branch.game.public.space_occupant_owner.get(&Space::Forest),
                    Some(&0)
                );
            }
            let saved = branch.export_save().unwrap();
            let mut replay = Session::new(branch.game.config.clone()).unwrap();
            replay.import_save(&saved).unwrap();
            assert_eq!(replay.game.public, branch.game.public);
        }
    }
}

#[test]
fn c125_real_web_manual_harvest_preserves_next_round_night_offer() {
    let mut game = c125_real_web_game();
    c125_real_web_r1_three_workers(&mut game);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    for round in 2..=4 {
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::Fishing, Detail::None);
        if round != 4 {
            a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        }
    }
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding expected");
    };
    let projected = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c125_night_placement");
    let saved = session.export_save().unwrap();
    let mut replay = Session::new(session.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.view()["decision"], offer);
    replay
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"space":null}))
        .unwrap();
    assert_eq!(replay.game.public.workers_placed[0], 0);
}

#[test]
fn c125_real_web_cpu_owner_declines_native_round_opening() {
    let mut game = c125_real_web_game_for_owner(1);
    a129_use_space(
        &mut game,
        1,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C125".into(),
        },
    );
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    // Human takes starting player. The CPU still owns the round-opening offer.
    session
        .play(&json!({"space":Space::MeetingPlace,"detail":Detail::None}))
        .unwrap();
    session.advance_cpu().unwrap();
    assert_eq!(session.game.public.round, 2);
    assert_eq!(session.game.public.active_player, 0);
    assert!(!session.game.has_pending());
    assert_eq!(session.game.public.workers_placed[1], 0);
    assert_eq!(session.game.public.players[1].supply.wood, 0);
    assert!(!session
        .game
        .public
        .space_occupant_owner
        .contains_key(&Space::Forest));
    replay::assert_session_replay(&mut session);
}

fn c124_real_web_game() -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    assert!(set.definition("C124").is_some());
    let mut hands = vec![vec!["C124".into()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C124");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 124,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn c124_web_breeding_optional_buy_applies_the_recorded_answer() {
    let mut game = c124_real_web_game();
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C124".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    for round in 2..=4 {
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::Fishing, Detail::None);
        if round != 4 {
            a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        }
    }
    assert!(game.will_harvest_after_work());
    let mut base = Session::new(game.config.clone()).unwrap();
    base.game = game;
    assert!(base.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    assert_eq!(base.view()["harvest"]["phase"], "feeding");
    base.harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let decision = base.view()["decision"].clone();
    assert_eq!(decision["type"], "breeding_optional_buy");
    assert_eq!(decision["source_card"], "C124");
    let decision_id = decision["decision_id"].as_u64().unwrap();
    let mut supplies = Vec::new();
    for accept in [true, false] {
        let mut session = base.clone();
        session
            .resolve_decision(&json!({"decision_id": decision_id, "confirmed": accept}))
            .unwrap();
        assert_eq!(session.view()["decision"], Value::Null);
        let preview = match &session.pending {
            Some(PendingHarvest::BreedingBuy { work, feeding, .. }) => {
                work.preview(&session.game, Some(feeding)).unwrap()
            }
            _ => panic!("C124 breeding buy stage expected"),
        };
        session
            .harvest(&json!({"breeding": BreedingPlan::simple(&preview.players[0])}))
            .unwrap();
        assert!(!session.game.has_pending());
        replay::assert_session_replay(&mut session);
        let saved = session.export_save().unwrap();
        let mut restored = Session::new(session.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, session.game.public);
        supplies.push(session.game.public.players[0].supply.clone());
    }
    let accepted = &supplies[0];
    let declined = &supplies[1];
    assert_eq!(accepted.food + 2, declined.food, "accepting pays 2 food");
    assert_eq!(accepted.stone, declined.stone + 2, "accepting buys 2 stone");
}

fn d027_real_web_before_renovation(source: crate::model::Improvement, final_worker: bool) -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::model::Improvement;
    let actual = card_set_for_game(2, true)
        .definition("D027")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![Vec::new(); 2];
    hands[0].push("D027".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::MinorImprovement && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..count {
                let id = format!("D027_WEB_{kind:?}_{seat}_{index}");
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
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3046,
            additional_action_space_enabled: true,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    let card = game.cards.hands[0]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|c| c.kind == CardKind::Occupation)
        })
        .unwrap()
        .clone();
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation { card_id: card },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D027".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(
        &mut game,
        0,
        if source == Improvement::Joinery {
            Space::Forest
        } else {
            Space::ClayPit
        },
        Detail::None,
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::ResourceMarket, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 0, Space::ResourceMarket, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: source,
            instant_bake: 0,
        },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    assert_eq!(game.public.round, 5);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(&mut game, 0, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(&mut game, 0, Space::Fishing, Detail::None);
    a129_use_space(
        &mut game,
        1,
        if final_worker {
            Space::MeetingPlace
        } else {
            Space::ClayPit
        },
        Detail::None,
    );
    assert_eq!(game.public.round, 7);
    if final_worker {
        a129_use_space(&mut game, 1, Space::Forest, Detail::None);
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.will_harvest_after_work(), final_worker);
    assert!(game.public.players[0].improvements.contains(&source));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D027"));
    game
}

#[test]
fn d027_real_web_both_swaps_native_save_and_last_harvest() {
    use crate::model::Improvement;
    for (source, target) in [
        (Improvement::Joinery, Improvement::Pottery),
        (Improvement::Pottery, Improvement::Basketry),
    ] {
        for final_worker in [false, true] {
            let game = d027_real_web_before_renovation(source, final_worker);
            let mut session = Session::new(game.config.clone()).unwrap();
            session.game = game;
            session
                .play(
                    &json!({"space":Space::HouseRedevelopment,"detail":Detail::Renovate {
                        bonus_improvement:None,instant_bake:0,pastures:vec![],
                    }}),
                )
                .unwrap();
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "d027_retraining_swap");
            assert_eq!(
                offer["options"],
                json!([{"index": 0, "source": source, "target": target}])
            );
            if !final_worker {
                let saved = session.export_save().unwrap();
                let mut restored = Session::new(session.game.config.clone()).unwrap();
                restored.import_save(&saved).unwrap();
                assert_eq!(restored.view()["decision"], offer);
                session = restored;
            }
            let id = offer["decision_id"].as_u64().unwrap();
            for invalid in [
                json!({"decision_id":id+1,"option":0}),
                json!({"decision_id":id,"option":1}),
                json!({"decision_id":id,"option":0,"swap":"bad"}),
            ] {
                assert!(session.resolve_decision(&invalid).is_err());
                assert_eq!(session.view()["decision"], offer);
            }
            for accept in [false, true] {
                let mut branch = session.clone();
                branch
                    .resolve_decision(&json!({"decision_id":id,"option":accept.then_some(0)}))
                    .unwrap();
                if final_worker {
                    let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                        panic!("manual feeding expected");
                    };
                    let projected = work.preview(&branch.game, None).unwrap();
                    assert_eq!(projected.players[0].improvements.contains(&source), !accept);
                    assert_eq!(projected.players[0].improvements.contains(&target), accept);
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
                    assert_eq!(branch.game.public.round, 8);
                }
                assert_eq!(
                    branch.game.public.players[0].improvements.contains(&source),
                    !accept
                );
                assert_eq!(
                    branch.game.public.players[0].improvements.contains(&target),
                    accept
                );
                assert_eq!(
                    branch.game.public.improvement_market.contains(&source),
                    accept
                );
                assert_eq!(
                    branch.game.public.improvement_market.contains(&target),
                    !accept
                );
                let saved = branch.export_save().unwrap();
                let mut replay = Session::new(branch.game.config.clone()).unwrap();
                replay.import_save(&saved).unwrap();
                assert_eq!(replay.game.public, branch.game.public);
            }
        }
    }
}

#[test]
fn d027_web_offers_the_optional_retraining_swap_after_renovation() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::Detail;
    use crate::model::{House, Improvement, RoundCard};

    let config = Config {
        players: 2,
        seed: 27,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    assert!(set.definition("D027").is_some());
    let mut hands = vec![vec!["D027".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D027");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    let owner = &mut game.public.players[0];
    owner.played_cards.push("D027".into());
    owner.played_cards.push("TEST_OCC".into());
    owner.supply.reed = 1;
    owner.supply.clay = 2;
    let joinery = game
        .public
        .improvement_market
        .iter()
        .position(|item| *item == Improvement::Joinery)
        .expect("joinery starts in the market");
    game.public.improvement_market.remove(joinery);
    game.public.players[0]
        .improvements
        .push(Improvement::Joinery);
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Pottery));
    if !game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        let index = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::HouseRedevelopment)
            .expect("House Redevelopment is still hidden");
        let swap = game.public.revealed.len() - 1;
        let displaced = game.public.revealed[swap];
        game.public.revealed[swap] = RoundCard::HouseRedevelopment;
        game.hidden_round_deck[index] = displaced;
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::HouseRedevelopment,
            "detail": Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            }
        }))
        .unwrap();
    assert_eq!(session.game.public.players[0].house, House::Clay);

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "d027_retraining_swap");
    assert_eq!(decision["source_card"], "D027");
    assert_eq!(
        decision["options"],
        json!([{"index": 0, "source": "joinery", "target": "pottery"}])
    );
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "option": 0}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "option": 5}))
        .is_err());

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "option": null}))
        .unwrap();
    let owner = &declined.game.public.players[0];
    assert!(owner.improvements.contains(&Improvement::Joinery));
    assert!(!owner.improvements.contains(&Improvement::Pottery));
    assert!(!declined.game.has_pending());

    session
        .resolve_decision(&json!({"decision_id": id, "option": 0}))
        .unwrap();
    let owner = &session.game.public.players[0];
    assert!(owner.improvements.contains(&Improvement::Pottery));
    assert!(!owner.improvements.contains(&Improvement::Joinery));
    assert!(session
        .game
        .public
        .improvement_market
        .contains(&Improvement::Joinery));
    assert!(!session
        .game
        .public
        .improvement_market
        .contains(&Improvement::Pottery));
    assert!(!session.game.has_pending());
}

#[test]
fn b014_web_offers_the_free_stone_house_room_reservation() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{House, RoundSpaceAction, RoundSpacePayload, Tile};

    let config = Config {
        players: 2,
        seed: 14,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    let mut hands = vec![Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in hands.iter_mut() {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    game.public.players[0].house = House::Stone;
    game.public.players[0]
        .reserve_round_space_action(
            1,
            2,
            "B014",
            RoundSpacePayload::Room,
            RoundSpaceAction::BuildRoom {
                required_house: Some(House::Stone),
            },
        )
        .unwrap();
    game.start_round().unwrap();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "b014_room");
    let cells = decision["cells"].as_array().unwrap().clone();
    assert!(!cells.is_empty());
    let cell = cells[0].as_u64().unwrap() as usize;
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "b014_build": true, "b014_cell": cell}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "b014_build": true, "b014_cell": 99}))
        .is_err());

    let rooms_before = session.game.public.players[0].rooms();
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "b014_build": false}))
        .unwrap();
    assert_eq!(declined.game.public.players[0].rooms(), rooms_before);
    assert!(!declined.game.has_pending());

    session
        .resolve_decision(&json!({"decision_id": id, "b014_build": true, "b014_cell": cell}))
        .unwrap();
    assert_eq!(session.game.public.players[0].rooms(), rooms_before + 1);
    assert!(matches!(
        session.game.public.players[0].farm[cell].tile,
        Tile::Room
    ));
    assert!(!session.game.has_pending());
}

fn a159_web_actual_game() -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(4, true);
    assert!(set.definition("A159").is_some());
    let mut hands = vec![vec!["A159".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A159");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 3302,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn a159_web_first_five(game: &mut Game) {
    a129_use_space(game, 0, Space::Forest, Detail::None);
    a129_use_space(game, 1, Space::ClayPit, Detail::None);
    a129_use_space(game, 2, Space::Hollow, Detail::None);
    a129_use_space(game, 3, Space::DayLaborer, Detail::None);
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A159".into(),
        },
    );
    assert!(game.public.players[0].supply.wood >= 1);
}

#[test]
fn a159_web_real_rival_owner_choice_and_native_save() {
    for (space, reward) in [(Space::Fishing, 2), (Space::ReedBank, 3)] {
        let mut game = a159_web_actual_game();
        a159_web_first_five(&mut game);
        let before = game.public.players[0].supply.clone();
        let actor_wood = game.public.players[1].supply.wood;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space,
            detail: Detail::None
        }));
        session.advance_cpu().unwrap();
        assert_eq!(session.game.public.active_player, 1);
        assert_eq!(session.game.pending().unwrap().player, 0);
        let view = session.view()["decision"].clone();
        assert_eq!(view["type"], "a159_joiner_of_the_sea");
        assert_eq!(view["actor"], 1);
        assert_eq!(view["food"], reward);
        let saved = session.export_save().unwrap();
        let mut restored = Session::new(session.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], view);
        let id = view["decision_id"].as_u64().unwrap();
        assert!(restored
            .resolve_decision(&json!({"decision_id":id+1,"accept":true}))
            .is_err());
        assert!(restored
            .resolve_decision(&json!({"decision_id":id,"accept":true,"actor":2}))
            .is_err());
        assert!(restored
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .is_err());
        assert_eq!(restored.export_save().unwrap(), saved);
        for accept in [false, true] {
            let mut branch = restored.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"accept":accept}))
                .unwrap();
            assert_eq!(
                branch.game.public.players[0].supply.wood,
                before.wood - u32::from(accept)
            );
            assert_eq!(
                branch.game.public.players[0].supply.food,
                before.food + if accept { reward } else { 0 }
            );
            assert_eq!(
                branch.game.public.players[1].supply.wood,
                actor_wood + u32::from(accept)
            );
            let saved = branch.export_save().unwrap();
            let mut replay = Session::new(branch.game.config.clone()).unwrap();
            replay.import_save(&saved).unwrap();
            assert_eq!(replay.game.public, branch.game.public);
        }
    }
}

#[test]
fn a159_web_real_final_rival_choice_before_manual_harvest() {
    for (space, reward, other) in [
        (Space::Fishing, 2, Space::ReedBank),
        (Space::ReedBank, 3, Space::Fishing),
    ] {
        let mut game = a159_web_actual_game();
        a159_web_first_five(&mut game);
        a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
        a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
        a129_use_space(&mut game, 3, Space::Fishing, Detail::None);
        for round in 2..=4 {
            a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
            a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
            a129_use_space(&mut game, 2, other, Detail::None);
            a129_use_space(&mut game, 3, Space::Hollow, Detail::None);
            a129_use_space(&mut game, 0, Space::Forest, Detail::None);
            a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
            a129_use_space(&mut game, 2, Space::Farmland, Detail::Plow { cell: round });
            if round != 4 {
                a129_use_space(&mut game, 3, space, Detail::None);
            }
        }
        assert_eq!(game.public.round, 4);
        assert!(game.will_harvest_after_work());
        let before = game.public.players[0].supply.clone();
        let actor_wood = game.public.players[3].supply.wood;
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space,
            detail: Detail::None
        }));
        let view = session.view()["decision"].clone();
        assert_eq!(view["type"], "a159_joiner_of_the_sea");
        assert_eq!(view["actor"], 3);
        let id = view["decision_id"].as_u64().unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .is_err());
        for accept in [false, true] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"accept":accept}))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                panic!("manual feeding expected");
            };
            let projected = work.preview(&branch.game, None).unwrap();
            assert_eq!(
                projected.players[0].supply.wood,
                before.wood - u32::from(accept)
            );
            assert_eq!(
                projected.players[0].supply.food,
                before.food + if accept { reward } else { 0 }
            );
            assert_eq!(
                projected.players[3].supply.wood,
                actor_wood + u32::from(accept)
            );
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
}

fn a132_web_actual_game() -> Game {
    a132_web_game_with_drill_harrow(false)
}

fn a132_web_game_with_drill_harrow(drill_harrow: bool) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(4, true);
    assert!(
        set.definition("A132").is_none(),
        "A132 stays held out of the dealt pool"
    );
    let a132 = crate::cards::verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A132")
        .expect("A132 must be a verified band A card");
    set.definitions.push(a132);
    let mut hands = vec![vec!["A132".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    if drill_harrow {
        assert!(set.definition("D017").is_some());
        hands[3].push("D017".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && card.id != "A132" && (!drill_harrow || card.id != "D017")
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if (kind == CardKind::Occupation && seat == 0)
                || (drill_harrow && kind == CardKind::MinorImprovement && seat == 3)
            {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 132,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn a132_web_sow_action() -> Action {
    use crate::engine::Plant;
    use crate::model::Crop;
    Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    }
}

fn a132_web_driver_to_round4(game: &mut Game) {
    use crate::model::{RoundCard, Tile};
    // Round 1: p0 takes Grain Seeds and plays A132 at Lessons; p3 plows
    // cell 2. Nobody sows yet, so A132 stays silent.
    a129_use_space(game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(game, 1, Space::Forest, Detail::None);
    a129_use_space(game, 2, Space::ClayPit, Detail::None);
    a129_use_space(game, 3, Space::Farmland, Detail::Plow { cell: 2 });
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A132".into(),
        },
    );
    a129_use_space(game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(game, 2, Space::ReedBank, Detail::None);
    a129_use_space(game, 3, Space::Hollow, Detail::None);
    assert_eq!(game.public.round, 2);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A132"));

    // Round 2: p3 collects one grain; Grain Seeds is not a Sow so A132
    // never opens here.
    a129_use_space(game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(game, 1, Space::Grove, Detail::None);
    a129_use_space(game, 2, Space::Fishing, Detail::None);
    a129_use_space(game, 3, Space::GrainSeeds, Detail::None);
    a129_use_space(game, 0, Space::ClayPit, Detail::None);
    a129_use_space(game, 1, Space::Hollow, Detail::None);
    a129_use_space(game, 2, Space::Copse, Detail::None);
    a129_use_space(game, 3, Space::ReedBank, Detail::None);
    assert_eq!(game.public.round, 3);

    // Round 3: ordinary placements only.
    a129_use_space(game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(game, 1, Space::Forest, Detail::None);
    a129_use_space(game, 2, Space::ClayPit, Detail::None);
    a129_use_space(game, 3, Space::Hollow, Detail::None);
    a129_use_space(game, 0, Space::Copse, Detail::None);
    a129_use_space(game, 1, Space::Grove, Detail::None);
    a129_use_space(game, 2, Space::Fishing, Detail::None);
    a129_use_space(game, 3, Space::ReedBank, Detail::None);

    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.revealed.contains(&RoundCard::GrainUtilization));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A132"));
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[3].supply.get(Good::Grain), 1);
    assert_eq!(
        game.public.players[3].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
}

#[test]
fn a132_web_real_rival_owner_choice_and_native_save() {
    use crate::model::{Crop, Good, Tile};

    let mut game = a132_web_actual_game();
    a132_web_driver_to_round4(&mut game);
    // Round 4: three ordinary placements before the rival's non-final Sow.
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(&mut game, 2, Space::Grove, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 3);
    assert!(!game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    let actor_grain = game.public.players[3].supply.get(Good::Grain);
    assert_eq!(actor_grain, 1);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&a132_web_sow_action()));
    session.advance_cpu().unwrap();
    assert_eq!(session.game.public.active_player, 3);
    assert_eq!(session.game.pending().unwrap().player, 0);
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "a132_publican");
    assert_eq!(view["actor"], 3);
    assert_eq!(view["grain"], 1);
    assert_eq!(view["bonus_points"], 1);
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], view);
    let id = view["decision_id"].as_u64().unwrap();
    assert!(restored
        .resolve_decision(&json!({"decision_id":id+1,"accept":true}))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({"decision_id":id,"accept":true,"actor":2}))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .is_err());
    assert_eq!(restored.export_save().unwrap(), saved);
    for accept in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"accept":accept}))
            .unwrap();
        assert_eq!(
            branch.game.public.players[0].supply.get(Good::Grain),
            before.get(Good::Grain) - u32::from(accept)
        );
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            if accept { 1 } else { 0 }
        );
        assert_eq!(
            branch.game.public.players[3].supply.get(Good::Grain),
            u32::from(accept),
            "actor starts with 1, gains the gift, then spends one seed"
        );
        assert_eq!(
            branch.game.public.players[3].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(branch.game.public.active_player, 0);
        let saved = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&saved).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}

#[test]
fn a132_web_real_drill_harrow_cpu_prefix_keeps_owner_offer_and_replay() {
    use crate::model::{Crop, Good, RoundCard, Tile};

    let mut game = a132_web_game_with_drill_harrow(true);
    // Genuine R1 grain and occupation for the human, field and wood for p3.
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(&mut game, 2, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 3, Space::Farmland, Detail::Plow { cell: 2 });
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A132".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 3, Space::Grove, Detail::None);
    assert_eq!(game.public.round, 2);

    // Real paid D017 and grain seed. Meeting Place makes p3 start R3/4.
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Grove, Detail::None);
    a129_use_space(&mut game, 2, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 3, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 1, Space::Hollow, Detail::None);
    a129_use_space(&mut game, 2, Space::Copse, Detail::None);
    a129_use_space(
        &mut game,
        3,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D017".into(),
        },
    );
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 3);
    assert!(game.public.players[3]
        .played_cards
        .iter()
        .any(|id| id == "D017"));

    a129_use_space(&mut game, 3, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 0, Space::Forest, Detail::None);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 2, Space::Hollow, Detail::None);
    a129_use_space(&mut game, 3, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 0, Space::Copse, Detail::None);
    a129_use_space(&mut game, 1, Space::Grove, Detail::None);
    a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 3);
    assert!(!game.will_harvest_after_work());
    assert!(game.public.revealed.contains(&RoundCard::GrainUtilization));
    let action = a132_web_sow_action();
    let (step, _) = game.probe_action(&action).unwrap();
    assert!(matches!(
        step,
        Transition::Paused(ref offer) if offer.player == 3
            && matches!(&offer.kind, PendingKind::PlowFields { source_card, .. } if source_card == "D017")
    ));
    let actor_food = game.public.players[3].supply.food;
    let actor_fields = game.public.players[3].farm_fields();
    let human_grain = game.public.players[0].supply.grain;
    assert!(actor_food >= 3);
    assert_eq!(human_grain, 1);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&action));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a132_publican");
    assert_eq!(offer["actor"], 3);
    assert_eq!(session.game.public.players[3].supply.food, actor_food - 3);
    assert_eq!(
        session.game.public.players[3].farm_fields(),
        actor_fields + 1
    );
    assert_eq!(session.game.public.workers_placed[3], 0);
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], offer);
    let id = offer["decision_id"].as_u64().unwrap();
    for accept in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"accept":accept}))
            .unwrap();
        assert_eq!(
            branch.game.public.players[0].supply.grain,
            human_grain - u32::from(accept)
        );
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            i32::from(accept)
        );
        assert_eq!(
            branch.game.public.players[3].supply.grain,
            u32::from(accept)
        );
        assert_eq!(
            branch.game.public.players[3].supply.get(Good::Food),
            actor_food - 3
        );
        assert_eq!(
            branch.game.public.players[3].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(branch.game.public.workers_placed[3], 1);
        replay::assert_session_replay(&mut branch);
    }
}

#[test]
fn a132_web_real_owner_choice_before_manual_harvest() {
    use crate::model::{Crop, Good, Tile};

    let mut game = a132_web_actual_game();
    a132_web_driver_to_round4(&mut game);
    // Round 4: seven placements leave the rival's Sow as the final worker.
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::Forest, Detail::None);
    a129_use_space(&mut game, 2, Space::Grove, Detail::None);
    a129_use_space(&mut game, 3, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 0, Space::Copse, Detail::None);
    a129_use_space(&mut game, 1, Space::Hollow, Detail::None);
    a129_use_space(&mut game, 2, Space::Fishing, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 3);
    assert!(game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    let actor_grain = game.public.players[3].supply.get(Good::Grain);
    assert_eq!(actor_grain, 1);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&a132_web_sow_action()));
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "a132_publican");
    assert_eq!(view["actor"], 3);
    assert_eq!(view["grain"], 1);
    assert_eq!(view["bonus_points"], 1);
    let id = view["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"accept":true}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"accept":true,"actor":2}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .is_err());
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"accept":accept}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding expected");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.get(Good::Grain),
            before.get(Good::Grain) - u32::from(accept)
        );
        assert_eq!(
            projected.players[0].bonus_points,
            if accept { 1 } else { 0 }
        );
        assert_eq!(
            projected.players[3].supply.get(Good::Grain),
            actor_grain + u32::from(accept),
            "the actor spends one seed and the projection harvests one grain from the sown field"
        );
        assert_eq!(
            projected.players[3].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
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

fn a150_web_actual_game() -> Game {
    a150_web_game_with_c152(false)
}

fn a150_web_game_with_c152(puppeteer: bool) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(4, true);
    assert!(set.definition("A150").is_none());
    set.definitions.push(
        crate::cards::verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A150")
            .unwrap(),
    );
    let mut hands = vec![vec!["A150".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    if puppeteer {
        if set.definition("C152").is_none() {
            set.definitions
                .push(crate::cards::card_definition("C152").unwrap());
        }
        hands[2].push("C152".to_owned());
        set.definitions.push(crate::cards::CardDefinition {
            id: "A150_TEST_C152_OCC".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        hands[2].push("A150_TEST_C152_OCC".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "A150"
                && (!puppeteer || (card.id != "C152" && card.id != "A150_TEST_C152_OCC"))
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat == 0 {
                6
            } else if kind == CardKind::Occupation && puppeteer && seat == 2 {
                5
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 3302,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn a150_web_first_five(game: &mut Game) {
    a129_use_space(game, 0, Space::Forest, Detail::None);
    a129_use_space(game, 1, Space::ClayPit, Detail::None);
    if game.cards.hands[2].iter().any(|id| id == "C152") {
        a129_use_space(
            game,
            2,
            Space::ExtraLessons,
            Detail::PlayOccupation {
                card_id: "C152".into(),
            },
        );
    } else {
        a129_use_space(game, 2, Space::Hollow, Detail::None);
    }
    a129_use_space(game, 3, Space::DayLaborer, Detail::None);
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A150".into(),
        },
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A150"));
}

/// Legal (fully organic) setup for the A150 offer test: player 0 plays A150
/// and legitimately accumulates at least 5 wood and 2 reed through normal
/// turns, so the resulting game can be replayed from the deal state by
/// `load_json`. (Direct supply edits would break the prestate-hash replay
/// check with "replay prestate hash mismatch".)
fn a150_web_legal_setup(game: &mut Game) {
    // Round 1: player 0 takes wood (Forest) and reed (ReedBank).
    a129_use_space(game, 0, Space::Forest, Detail::None);
    a129_use_space(game, 1, Space::ClayPit, Detail::None);
    a129_use_space(game, 2, Space::Hollow, Detail::None);
    a129_use_space(game, 3, Space::DayLaborer, Detail::None);
    a129_use_space(game, 0, Space::ReedBank, Detail::None);
    a129_use_space(game, 1, Space::Fishing, Detail::None);
    a129_use_space(game, 2, Space::GrainSeeds, Detail::None);
    a129_use_space(game, 3, Space::Grove, Detail::None);
    // Round 2: player 0 plays A150 via Lessons, then takes Forest again.
    // (Accumulations refill at round start: Forest 3, ReedBank 1.)
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A150".into(),
        },
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A150"));
    a129_use_space(game, 1, Space::ClayPit, Detail::None);
    a129_use_space(game, 2, Space::Hollow, Detail::None);
    a129_use_space(game, 3, Space::DayLaborer, Detail::None);
    a129_use_space(game, 0, Space::Forest, Detail::None);
    a129_use_space(game, 1, Space::Fishing, Detail::None);
    a129_use_space(game, 2, Space::ReedBank, Detail::None);
    a129_use_space(game, 3, Space::GrainSeeds, Detail::None);
    // Round 3: player 0 tops reed up to 2. Active player is now 1.
    a129_use_space(game, 0, Space::ReedBank, Detail::None);
    assert!(
        game.public.players[0].supply.wood >= 5,
        "legal setup must afford the ordinary room price in wood"
    );
    assert!(
        game.public.players[0].supply.reed >= 2,
        "legal setup must afford the ordinary room price in reed"
    );
    assert_eq!(game.public.active_player, 1);
}

#[test]
fn a150_web_real_rival_owner_choice_and_native_save() {
    let mut game = a150_web_actual_game();
    a150_web_legal_setup(&mut game);
    let before = game.public.players[0].supply.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::TravelingPlayers,
        detail: Detail::None
    }));
    session.advance_cpu().unwrap();
    assert_eq!(session.game.public.active_player, 1);
    assert_eq!(session.game.pending().unwrap().player, 0);
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "a150_stagehand");
    assert_eq!(view["actor"], 1);
    for branch in ["fencing", "build_stables", "build_rooms"] {
        assert!(
            view["options"]
                .as_array()
                .unwrap()
                .iter()
                .any(|option| option == branch),
            "the {branch} branch is offered"
        );
    }
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], view);
    let id = view["decision_id"].as_u64().unwrap();
    assert!(restored
        .resolve_decision(&json!({"decision_id":id + 1,"choice":"decline"}))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({"decision_id":id,"choice":"decline","actor":2}))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .is_err());
    assert_eq!(restored.export_save().unwrap(), saved);

    // Decline: the printed optional changes nothing for the owner.
    let mut branch = restored.clone();
    branch
        .resolve_decision(&json!({"decision_id":id,"choice":"decline"}))
        .unwrap();
    assert_eq!(branch.game.public.players[0].supply.wood, before.wood);
    assert_eq!(branch.game.public.players[0].supply.reed, before.reed);
    assert_eq!(
        branch.game.public.players[0]
            .farm
            .iter()
            .filter(|cell| cell.stable)
            .count(),
        0
    );
    let saved = branch.export_save().unwrap();
    let mut replay = Session::new(branch.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.game.public, branch.game.public);

    // Build Stables branch through its own ordinary decision.
    let mut branch = restored.clone();
    branch
        .resolve_decision(&json!({"decision_id":id,"choice":"build_stables"}))
        .unwrap();
    let view = branch.view()["decision"].clone();
    assert_eq!(view["type"], "build_stable");
    assert_eq!(view["source_card"], "A150");
    let target = view["valid_sites"][0].as_u64().unwrap() as usize;
    let child_id = view["decision_id"].as_u64().unwrap();
    branch
        .resolve_decision(&json!({"decision_id":child_id,"build_stable_site":0}))
        .unwrap();
    assert!(branch.game.public.players[0].farm[target].stable);
    assert_eq!(branch.game.public.players[0].supply.wood, before.wood - 2);
    let saved = branch.export_save().unwrap();
    let mut replay = Session::new(branch.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.game.public, branch.game.public);

    // Build Rooms branch through its own ordinary decision at the normal price.
    let mut branch = restored.clone();
    branch
        .resolve_decision(&json!({"decision_id":id,"choice":"build_rooms"}))
        .unwrap();
    let view = branch.view()["decision"].clone();
    assert_eq!(view["type"], "a150_build_rooms");
    assert_eq!(view["source_card"], "A150");
    let target = view["valid_sites"][0].as_u64().unwrap() as usize;
    let child_id = view["decision_id"].as_u64().unwrap();
    branch
        .resolve_decision(&json!({"decision_id":child_id,"sites":[target]}))
        .unwrap();
    assert!(matches!(
        branch.game.public.players[0].farm[target].tile,
        crate::model::Tile::Room
    ));
    // Default wooden room at the ordinary price: 5 wood + 2 reed.
    // (`room_quote` only prices the B145 reed-for-wood alternative.)
    assert_eq!(branch.game.public.players[0].supply.wood, before.wood - 5);
    assert_eq!(branch.game.public.players[0].supply.reed, before.reed - 2);
    let saved = branch.export_save().unwrap();
    let mut replay = Session::new(branch.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.game.public, branch.game.public);

    // Fencing branch through the granted Build Fences decision.
    let hints = Game::fence_hints_for_payer(&restored.game.public.players[0]);
    let proposal = hints
        .proposals
        .iter()
        .find(|proposal| proposal.occupancy.is_none())
        .expect("a plain new-pasture proposal exists")
        .clone();
    let mut branch = restored.clone();
    branch
        .resolve_decision(&json!({"decision_id":id,"choice":"fencing"}))
        .unwrap();
    let view = branch.view()["decision"].clone();
    assert_eq!(view["type"], "a150_fences");
    assert_eq!(view["source_card"], "A150");
    let child_id = view["decision_id"].as_u64().unwrap();
    branch
        .resolve_decision(
            &json!({"decision_id":child_id,"detail":{"Fence":{"pastures":proposal.pastures}}}),
        )
        .unwrap();
    assert!(!branch.game.public.players[0].fences.is_empty());
    assert_eq!(
        branch.game.public.players[0].supply.wood,
        before.wood - proposal.cost_wood
    );
    let saved = branch.export_save().unwrap();
    let mut replay = Session::new(branch.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.game.public, branch.game.public);
}

#[test]
fn a150_web_real_final_rival_choice_before_manual_harvest() {
    a150_web_final_with_prefix(false);
}

#[test]
fn a150_web_real_final_cpu_c152_before_stagehand_then_harvest() {
    a150_web_final_with_prefix(true);
}

fn a150_web_final_with_prefix(puppeteer: bool) {
    let mut game = a150_web_game_with_c152(puppeteer);
    a150_web_first_five(&mut game);
    a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    a129_use_space(&mut game, 3, Space::Fishing, Detail::None);
    for round in 2..=4 {
        a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        a129_use_space(&mut game, 2, Space::Fishing, Detail::None);
        a129_use_space(&mut game, 3, Space::Hollow, Detail::None);
        a129_use_space(&mut game, 0, Space::Forest, Detail::None);
        a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
        a129_use_space(&mut game, 2, Space::Farmland, Detail::Plow { cell: round });
        if round != 4 {
            a129_use_space(&mut game, 3, Space::ReedBank, Detail::None);
        }
    }
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    if puppeteer {
        let action = Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        };
        let mut trial = game.clone();
        let Transition::Paused(first) = trial.apply_with_decisions(action.clone()).unwrap() else {
            panic!("actual C152 precursor missing");
        };
        assert_eq!(first.player, 2);
        assert!(matches!(
            &first.kind,
            PendingKind::C152PuppeteerInterrupt { .. }
        ));
        for accept in [false, true] {
            let mut candidate = trial.clone();
            let answer = PendingResolution::C152PuppeteerInterrupt {
                detail: accept.then(|| Detail::PlayOccupation {
                    card_id: "A150_TEST_C152_OCC".into(),
                }),
            };
            let Transition::Paused(next) = candidate.resolve_pending_and_resume(answer).unwrap()
            else {
                panic!("A150 must follow C152");
            };
            assert_eq!(next.player, 0);
            assert!(next.a150_stagehand_offer().is_some());
            assert_eq!(
                candidate.public.players[2].supply.food,
                trial.public.players[2].supply.food - u32::from(accept)
            );
            assert_eq!(
                candidate.public.players[3].supply.food,
                trial.public.players[3].supply.food + u32::from(accept)
            );
            assert_eq!(
                candidate.public.players[2]
                    .played_cards
                    .iter()
                    .any(|id| id == "A150_TEST_C152_OCC"),
                accept
            );
            let owner_before = candidate.public.players[0].supply.wood;
            for build in [false, true] {
                let mut branch = candidate.clone();
                let choice = if build { "build_stables" } else { "decline" };
                let next = branch
                    .resolve_pending_and_resume(PendingResolution::Custom {
                        payload: json!({"choice":choice}),
                    })
                    .unwrap();
                if build {
                    assert!(
                        matches!(&next, Transition::Paused(child) if child.is_a150_stagehand_child() && child.player == 0)
                    );
                    branch
                        .resolve_pending_and_resume(PendingResolution::BuildStable {
                            site_index: Some(0),
                        })
                        .unwrap();
                }
                assert_eq!(
                    branch.public.players[0].supply.wood,
                    owner_before - 2 * u32::from(build)
                );
                assert_eq!(branch.public.round, 5);
                assert!(branch.pending().is_none());
                let replay = Game::replay_with_setup_and_start_player(
                    branch.config.clone(),
                    (*branch.card_set).clone(),
                    branch.log.initial_hands.clone(),
                    branch.log.initial_start_player_override,
                    &branch.log.events,
                )
                .unwrap();
                assert_eq!(replay.public, branch.public);
            }
        }
    }
    let before = game.public.players[0].supply.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::TravelingPlayers,
        detail: Detail::None
    }));
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "a150_stagehand");
    assert_eq!(view["actor"], 3);
    let id = view["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"cancel":true}))
        .is_err());
    let choices = ["decline", "build_stables"];
    for choice in choices {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"choice":choice}))
            .unwrap();
        if choice == "build_stables" {
            let view = branch.view()["decision"].clone();
            assert_eq!(view["type"], "build_stable");
            assert_eq!(view["source_card"], "A150");
            let child_id = view["decision_id"].as_u64().unwrap();
            branch
                .resolve_decision(&json!({"decision_id":child_id,"build_stable_site":0}))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding expected");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.wood,
            before.wood - if choice == "build_stables" { 2 } else { 0 },
            "the {choice} branch settles before the manual harvest"
        );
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

#[test]
fn c112_web_offers_the_optional_grain_purchase_before_farmland() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::Detail;
    use crate::model::{Good, Tile};

    let config = Config {
        players: 2,
        seed: 112,
        additional_action_space_enabled: false,
    };
    let mut set = card_set_for_game(2, true);
    if set.definition("C112").is_none() {
        let c112 = crate::cards::verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C112")
            .expect("C112 must be a verified band C card");
        set.definitions.push(c112);
    }
    let mut hands = vec![vec!["C112".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C112");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    game.public.players[0].supply.set(Good::Food, 2);
    game.public.players[0].supply.set(Good::Grain, 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "C112".into() }
        }))
        .unwrap();
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C112"));
    assert_eq!(session.game.public.active_player, 0);
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: 1 }}))
        .unwrap();

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c112_exchange");
    assert_eq!(decision["source_card"], "C112");
    assert_eq!(decision["give"], "food");
    assert_eq!(decision["give_amount"], 1);
    assert_eq!(decision["receive"], "grain");
    assert_eq!(decision["receive_amount"], 1);
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "confirmed": true}))
        .is_err());

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    let after_decline = &declined.game.public.players[0];
    assert_eq!(after_decline.supply.get(Good::Food), 2);
    assert_eq!(after_decline.supply.get(Good::Grain), 1);
    assert!(matches!(after_decline.farm[1].tile, Tile::Field { .. }));
    assert!(!declined.game.has_pending());

    let round = session.game.public.round;
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    let after = &session.game.public.players[0];
    assert_eq!(after.supply.get(Good::Food), 1);
    assert_eq!(after.supply.get(Good::Grain), 2);
    assert!(matches!(after.farm[1].tile, Tile::Field { .. }));
    assert_eq!(
        session.game.public.round,
        round + 1,
        "resolving the last placement ends the round"
    );
    assert_eq!(session.game.public.workers_placed[0], 0);
    assert!(!session.game.has_pending());
}

#[test]
fn d096_web_offers_the_discounted_improvement_after_building_a_room() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::Detail;

    let config = Config {
        players: 2,
        seed: 96,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    assert!(set.definition("D096").is_some());
    let mut hands = vec![vec!["D096".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D096");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    game.cards.hands[0].retain(|id| id != "D096");
    game.cards.hands[0].retain(|id| id != "A003");
    game.public.players[0].played_cards.push("D096".into());
    game.public.players[0].supply.wood = 10;
    game.public.players[0].supply.reed = 4;
    game.public.active_player = 0;
    let cell = game.detail_hints(Space::FarmExpansion).room_cells[0];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::FarmExpansion,
            "detail": Detail::Build { rooms: vec![cell], stables: vec![] }
        }))
        .unwrap();

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "major_or_minor_improvement");
    assert_eq!(decision["source_card"], "D096");
    assert_eq!(decision["declinable"], true);
    let options = decision["options"].as_array().unwrap().clone();
    assert!(!options.is_empty());
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "option": null}))
        .is_err());

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "option": null}))
        .unwrap();
    assert!(!declined.game.has_pending());

    session
        .resolve_decision(&json!({"decision_id": id, "option": 0}))
        .unwrap();
    assert!(!session.game.has_pending());
    let owner = &session.game.public.players[0];
    match options[0]["kind"].as_str().unwrap() {
        "major" => {
            let id = options[0]["improvement_id"].as_str().unwrap();
            assert!(owner.improvements.iter().any(|item| item.id() == id));
        }
        "minor" => {
            let id = options[0]["card_id"].as_str().unwrap();
            assert!(!session.game.cards.hands[0].iter().any(|card| card == id));
        }
        other => panic!("unexpected option kind {other}"),
    }
}

#[test]
fn c064_web_records_the_round_start_pay_plan_and_schedules_food() {
    use crate::cards::{card_set_for_game, verified_round_start_cards};
    use crate::model::Good;

    let set = card_set_for_game(2, true);
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 64,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    let mut cards = game.card_set.card_set().clone();
    if cards.definition("C064").is_none() {
        let c064 = verified_round_start_cards()
            .into_iter()
            .find(|card| card.id == "C064")
            .expect("C064 must be a verified round-start card");
        cards.definitions.push(c064);
        game.replace_card_set(cards);
    }
    game.public.players[0].played_cards.push("C064".into());
    game.public.players[0].supply.set(Good::Grain, 2);
    game.public.active_player = 0;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.pending = None;

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c064_plan");
    assert_eq!(decision["can_pay"], true);
    let round = decision["decision_id"].as_u64().unwrap();
    assert_eq!(round, u64::from(session.game.public.round) + 1);
    assert!(session
        .resolve_decision(&json!({"decision_id": round, "c064_pay": true}))
        .is_ok());
    assert!(session.view()["decision"]
        .as_object()
        .is_none_or(|object| object.get("type").and_then(Value::as_str) != Some("c064_plan")));

    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    session.game.start_round().unwrap();
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before - 1
    );
    for target in round + 1..=round + 4 {
        let deliveries = session.game.public.players[0]
            .round_space_deliveries
            .get(&(target as u8))
            .unwrap_or_else(|| panic!("round {target} keeps the scheduled food"));
        assert!(deliveries.iter().any(|delivery| {
            delivery.card_id == "C064"
                && delivery.payload
                    == crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }
        }));
    }
}

#[test]
fn c151_granted_sow_action_is_offered_and_spent_through_the_web_free_action() {
    use crate::cards::card_set_for_game;
    use crate::engine::Plant;
    use crate::model::{Crop, Good, Tile};

    let mut set = card_set_for_game(4, true);
    if set.definition("C151").is_none() {
        let c151 = crate::cards::verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C151")
            .expect("C151 definition");
        set.definitions.push(c151);
    }
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed: 151,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.players[0].played_cards.push("C151".into());
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.set(Good::Grain, 1);
    game.public.players[0].granted_sow_actions = 1;
    game.public.players[0]
        .granted_actions
        .push(crate::model::GrantedAction {
            kind: "sow".into(),
            source_card: "C151".into(),
        });
    game.public.active_player = 0;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.pending = None;
    assert_eq!(session.view()["free_action_hints"]["granted_sow"], true);
    session
        .free(&json!({
            "action": {
                "Sow": {
                    "plantings": [Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }]
                }
            }
        }))
        .unwrap();
    assert_eq!(session.game.public.players[0].granted_sow_actions, 0);
    assert!(matches!(
        session.game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            ..
        }
    ));
    assert_eq!(session.view()["free_action_hints"]["granted_sow"], false);
}

fn c_deck_real_harvest_session(minor_card: &str) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Config, Crop, Tile};

    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["C098".to_owned(), minor_card.to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.id != "C098" && card.id != minor_card && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take = if seat == 0 { 6 } else { 7 };
            hand.extend(pool.by_ref().take(take).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .ok()
        })
        .expect("legal two-player card deal");
    {
        let owner = &mut game.public.players[0];
        owner.supply.food = 50;
        owner.supply.wood = 10;
        owner.supply.clay = 10;
        owner.supply.reed = 10;
        owner.supply.stone = 10;
        owner.supply.grain = 2;
        if minor_card == "C063" {
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
        }
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "C098".into() }
        }))
        .unwrap();
    session.advance_cpu().unwrap();
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: minor_card.into() }
        }))
        .unwrap();
    session.advance_cpu().unwrap();
    for _ in 0..240 {
        if session.pending.is_some() || session.game.public.finished {
            break;
        }
        if session.game.public.active_player == 0 {
            let legal = session.game.legal_spaces();
            let space = [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("a quiet work space before the round-4 harvest");
            session
                .play(&json!({"space": space, "detail": Detail::None}))
                .unwrap();
        } else {
            session.advance_cpu().unwrap();
        }
    }
    assert!(session.pending.is_some(), "harvest must be staged");
    session.bind_stage_id();
    session
}

fn staged_breeding_plan(session: &Session) -> BreedingPlan {
    let owner = match &session.pending {
        Some(PendingHarvest::CubeCutter(stage)) => &stage.staged.public.players[0],
        other => panic!("expected cube cutter stage, got {}", other.is_some()),
    };
    BreedingPlan::simple(owner)
}

fn staged_public_supply(session: &Session) -> crate::model::Supply {
    match &session.pending {
        Some(PendingHarvest::CubeCutter(stage)) => stage.staged.public.players[0].supply.clone(),
        _ => panic!("expected cube cutter stage"),
    }
}

fn confirm_c098_offer(session: &mut Session, confirmed: bool) {
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "cube_cutter");
    let offer_id = offer["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({
            "cube_cutter": true,
            "decision_id": offer_id,
            "confirmed": confirmed
        }))
        .unwrap();
}

fn finish_staged_breeding(session: &mut Session) {
    let breeding_id = session.view()["harvest"]["decision_id"].as_u64().unwrap();
    let breeding = staged_breeding_plan(session);
    session
        .harvest(&json!({
            "cube_cutter": true,
            "decision_id": breeding_id,
            "breeding": breeding
        }))
        .unwrap();
}

#[test]
fn c041_staged_harvest_offers_after_feeding_and_applies_choice() {
    for confirmed in [true, false] {
        let mut session = c_deck_real_harvest_session("C041");
        confirm_c098_offer(&mut session, confirmed);
        assert_eq!(session.view()["harvest"]["phase"], "feeding");
        let feeding_id = session.view()["harvest"]["decision_id"].as_u64().unwrap();
        session
            .harvest(&json!({
                "cube_cutter": true,
                "decision_id": feeding_id,
                "feeding": FeedingPlan::default()
            }))
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "spend_resource");
        assert_eq!(decision["source_card"], "C041");
        let decision_id = decision["decision_id"].as_u64().unwrap();
        let before = staged_public_supply(&session);
        session
            .resolve_decision(&json!({"decision_id": decision_id, "option_index": 0}))
            .unwrap();
        finish_staged_breeding(&mut session);
        let after = &session.game.public.players[0].supply;
        assert_eq!(after.food, before.food - 1);
        assert_eq!(after.wood, before.wood + 1);
        assert_eq!(after.clay, before.clay + 1);
    }
}

#[test]
fn c054_pre_stage_choice_survives_real_c098_offer_and_feeds() {
    for confirmed in [true, false] {
        let mut accepted = c_deck_real_harvest_session("C054");
        let mut declined = accepted.clone();
        assert!(matches!(
            &accepted.pending,
            Some(PendingHarvest::Feeding(_))
        ));
        let decision = accepted.view()["decision"].clone();
        assert_eq!(decision["type"], "spend_resource");
        assert_eq!(decision["source_card"], "C054");
        let decision_id = decision["decision_id"].as_u64().unwrap();
        accepted
            .resolve_decision(&json!({"decision_id": decision_id, "option_index": 0}))
            .unwrap();
        declined
            .resolve_decision(&json!({"decision_id": decision_id, "option_index": null}))
            .unwrap();
        for session in [&mut accepted, &mut declined] {
            session
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .unwrap();
        }
        confirm_c098_offer(&mut accepted, confirmed);
        confirm_c098_offer(&mut declined, confirmed);
        assert_eq!(accepted.view()["harvest"]["phase"], "breeding");
        assert_eq!(declined.view()["harvest"]["phase"], "breeding");
        finish_staged_breeding(&mut accepted);
        finish_staged_breeding(&mut declined);
        let paid = &accepted.game.public.players[0].supply;
        let skipped = &declined.game.public.players[0].supply;
        assert_eq!(paid.food, skipped.food + 5);
        assert_eq!(paid.grain, skipped.grain - 1);
    }
}

#[test]
fn c063_pre_stage_brew_survives_real_c098_offer_and_scores() {
    for confirmed in [true, false] {
        let mut brewed = c_deck_real_harvest_session("C063");
        let mut declined = brewed.clone();
        assert!(matches!(&brewed.pending, Some(PendingHarvest::Feeding(_))));
        assert_eq!(brewed.view()["feeding_hints"]["c063_brew_available"], true);
        brewed
            .harvest(&json!({
                "feeding": FeedingPlan { c063_brew: true, ..FeedingPlan::default() }
            }))
            .unwrap();
        declined
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        confirm_c098_offer(&mut brewed, confirmed);
        confirm_c098_offer(&mut declined, confirmed);
        assert_eq!(brewed.view()["harvest"]["phase"], "breeding");
        assert_eq!(declined.view()["harvest"]["phase"], "breeding");
        finish_staged_breeding(&mut brewed);
        finish_staged_breeding(&mut declined);
        let paid = &brewed.game.public.players[0];
        let skipped = &declined.game.public.players[0];
        assert_eq!(paid.supply.food, skipped.supply.food + 4);
        assert_eq!(paid.bonus_points, skipped.bonus_points + 2);
    }
}

fn c_deck_final_minor_harvest_session(minor_card: &str) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::Config;

    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["C098".to_owned(), minor_card.to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.id != "C098" && card.id != minor_card && card.kind == kind);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take = if seat == 0 { 6 } else { 7 };
            hand.extend(pool.by_ref().take(take).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                1,
            )
            .ok()
        })
        .expect("legal two-player card deal");
    {
        let owner = &mut game.public.players[0];
        owner.supply.food = 50;
        owner.supply.wood = 10;
        owner.supply.clay = 10;
        owner.supply.reed = 10;
        owner.supply.stone = 10;
        owner.supply.grain = 2;
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.advance_cpu().unwrap();
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "C098".into() }
        }))
        .unwrap();
    session.advance_cpu().unwrap();
    for _ in 0..300 {
        if session.game.public.finished {
            panic!("the game ended before the final harvest worker");
        }
        if session.game.public.active_player == 0
            && session.game.public.round == 4
            && session.game.will_harvest_after_work()
        {
            session
                .play(&json!({
                    "space": Space::MeetingPlace,
                    "detail": Detail::PlayMinor { card_id: minor_card.into() }
                }))
                .unwrap();
            break;
        }
        if session.game.public.active_player == 0 {
            let legal = session.game.legal_spaces();
            let space = [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("a quiet work space before the final harvest worker");
            session
                .play(&json!({"space": space, "detail": Detail::None}))
                .unwrap();
        } else {
            session.advance_cpu().unwrap();
        }
    }
    assert!(
        session.pending.is_some(),
        "final-work harvest must be staged"
    );
    session.bind_stage_id();
    session
}

#[test]
fn c041_final_work_play_offers_after_feeding() {
    let mut session = c_deck_final_minor_harvest_session("C041");
    confirm_c098_offer(&mut session, true);
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    let feeding_id = session.view()["harvest"]["decision_id"].as_u64().unwrap();
    session
        .harvest(&json!({
            "cube_cutter": true,
            "decision_id": feeding_id,
            "feeding": FeedingPlan::default()
        }))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "spend_resource");
    assert_eq!(decision["source_card"], "C041");
}

#[test]
fn c054_final_work_play_offers_field_exchange() {
    let session = c_deck_final_minor_harvest_session("C054");
    assert!(matches!(&session.pending, Some(PendingHarvest::Feeding(_))));
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "spend_resource");
    assert_eq!(decision["source_card"], "C054");
}

fn c124_cpu_purchase_after_real_c071_game() -> Game {
    let owner = 0;
    use crate::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::AnimalPlan;
    let opponent = 1 - owner;
    let mut set = card_set_for_game(2, true);
    // A named supplemental occupation supplies only food to the opponent,
    // so CPU C124 is genuinely affordable when it is played in round 11.
    // Both printed cards are normally dealt and played; no state injection.
    let setup = "E2E_C124_CPU_FOOD";
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: setup.into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 30,
        }],
        post_play: PostPlayDestination::PlayedArea,
    });
    let mut hands = vec![
        vec!["C071".to_owned()],
        vec!["C124".to_owned(), setup.to_owned()],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !matches!(card.id.as_str(), "C071" | "C124" | "E2E_C124_CPU_FOOD")
        });
        for seat in [owner, opponent] {
            let count = hands[seat]
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hands[seat].extend(pool.by_ref().take(7 - count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3365,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C071".into(),
            },
        ),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: setup.into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10],
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![12, 13, 14]],
            },
        ),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 5);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let pasture = game.public.players[owner].pastures[0].id;
    let mut take = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    take.to_pastures = vec![(pasture, 2)];
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[owner])[0];
    for (space, detail) in [
        (Space::SheepMarket, Detail::Animals(take)),
        (Space::Forest, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::VegetableSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 10);
    let boars = game.public.animal_accumulations[&Space::PigMarket];
    assert!(boars >= 2);
    let mut take = AnimalPlan::discard_all(Animal::Boar, boars - 2);
    take.to_stables = vec![9, 10];
    for (space, detail) in [
        (Space::PigMarket, Detail::Animals(take)),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        ),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 11);
    assert_eq!(game.public.active_player, opponent);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[owner].supply.food >= 4);
    assert!(game.public.players[owner].supply.grain >= 1);
    assert!(game.public.players[owner].supply.vegetable >= 1);
    game
}

#[test]
fn c124_cpu_purchase_does_not_strand_human_c071_breeding_choice() {
    let game = c124_cpu_purchase_after_real_c071_game();
    assert!(game.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == "C124"));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("actual manual breeding stage");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    let plan = BreedingPlan::simple(&fed.players[0]);
    assert_eq!(
        crate::cards::per_card_generated::c071::kept_newborn_types(&plan),
        2
    );
    session.harvest(&json!({"breeding":plan})).unwrap();
    let human = session.view()["decision"].clone();
    assert_eq!(human["type"], "c071_breeding_sow");

    // Independently prove the actual next engine offer is the CPU's buy:
    // do not accept disappearance of the offer as sufficient evidence.
    let mut engine = session.game.clone();
    engine
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"plantings":null}),
        })
        .unwrap();
    let cpu = engine.pending().expect("actual CPU C124 after C071");
    assert_eq!(cpu.player, 1);
    assert!(crate::round_boundary::is_breeding_optional_buy_offer(cpu));
    let before = engine.public.players[1].supply.clone();

    session
        .resolve_decision(&json!({
            "decision_id":human["decision_id"], "plantings":null
        }))
        .unwrap();
    assert!(!session.game.has_pending());
    assert!(session.view()["decision"].is_null());
    assert_eq!(session.game.public.round, 12);
    assert_eq!(session.game.public.players[1].supply.food, before.food);
    assert_eq!(session.game.public.players[1].supply.stone, before.stone);
    replay::assert_session_replay(&mut session);
    let restored = Game::load_json(&session.game.save_json().unwrap()).unwrap();
    assert_eq!(restored.integrity_hash(), session.game.integrity_hash());
}

#[test]
fn e053_pig_market_last_worker_preserves_owner_conversion_through_harvest_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 4,
        seed: 53,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(4, true);
    let mut occupations = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation);
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "E053");
    let mut hands = vec![vec!["E053".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(occupations.by_ref().take(7).map(|card| card.id.clone()));
        hand.extend(
            minors
                .by_ref()
                .take(if seat == 0 { 6 } else { 7 })
                .map(|card| card.id.clone()),
        );
    }
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    let plain = |space| Action {
        space,
        detail: Detail::None,
    };
    // All spaces and the supply are acquired through logged real actions.
    // Seat 1 takes starting player, seat 0 gathers the printed wood/stone.
    for space in [
        Space::Forest,
        Space::MeetingPlace,
        Space::ClayPit,
        Space::ReedBank,
        Space::ResourceMarket,
        Space::Fishing,
        Space::Copse,
        Space::Grove,
    ] {
        assert!(matches!(
            game.apply_with_decisions(plain(space)).unwrap(),
            Transition::Completed
        ));
    }
    assert_eq!(game.public.round, 2);
    for space in [
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::MeetingPlace,
        Space::Hollow,
        Space::TravelingPlayers,
        Space::Copse,
        Space::DayLaborer,
    ] {
        let action = if space == Space::MeetingPlace {
            assert_eq!(game.public.active_player, 0);
            Action {
                space,
                detail: Detail::PlayMinor {
                    card_id: "E053".into(),
                },
            }
        } else {
            plain(space)
        };
        assert!(matches!(
            game.apply_with_decisions(action).unwrap(),
            Transition::Completed
        ));
    }
    assert_eq!(game.public.round, 3);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E053"));
    // Seat 1 regains starting player; E053's owner uses ordinary food actions
    // and never acquires an animal before the target market placement.
    for space in [
        Space::DayLaborer,
        Space::MeetingPlace,
        Space::ReedBank,
        Space::ClayPit,
        Space::Fishing,
        Space::Hollow,
        Space::Grove,
        Space::Copse,
    ] {
        assert!(matches!(
            game.apply_with_decisions(plain(space)).unwrap(),
            Transition::Completed
        ));
    }
    for round in 4..=9 {
        assert_eq!(game.public.round, round);
        let spaces = [
            Space::ClayPit,
            Space::ReedBank,
            Space::Copse,
            Space::DayLaborer,
            Space::Hollow,
            Space::TravelingPlayers,
            Space::Grove,
            Space::Fishing,
        ];
        for space in spaces.into_iter().take(if round == 9 { 7 } else { 8 }) {
            assert!(matches!(
                game.apply_with_decisions(plain(space)).unwrap(),
                Transition::Completed
            ));
        }
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let pile = game.public.animal_accumulations[&Space::PigMarket];
    assert!(pile > 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
    let food = game.public.players[0].supply.food;
    assert!(food >= 4);
    let mut initial = Session::new(config).unwrap();
    initial.game = game;
    let before_save = initial.export_save().unwrap();

    for count in [0, 1] {
        let mut session = initial.clone();
        session.import_save(&before_save).unwrap();
        session
            .play(&json!({
                "space":"pig_market",
                "detail":{"Animals":{
                    "animal":"boar","to_pastures":[],"to_stables":[],
                    "pet":true,"cook":0,"discard":pile - 1,"to_cards":[]
                }}
            }))
            .unwrap();
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "boar_spear_convert");
        assert_eq!(decision["source_card"], "E053");
        assert_eq!(decision["max_boars"], 1);
        let id = decision["decision_id"].as_u64().unwrap();
        let waiting = session.view();
        assert!(session
            .resolve_decision(&json!({"decision_id":id,"count":2}))
            .is_err());
        assert_eq!(session.view(), waiting);
        session
            .resolve_decision(&json!({"decision_id":id,"count":count}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("the accepted or declined E053 must reach manual feeding");
        };
        let preview = work.preview(&session.game, None).unwrap();
        assert_eq!(preview.players[0].supply.food, food + 4 * count);
        assert_eq!(preview.players[0].animal_count(Animal::Boar), 1 - count);
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding follows feeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 10);
        assert_eq!(
            session.game.public.players[0].supply.food,
            food + 4 * count - 4
        );
        assert_eq!(
            session.game.public.players[0].animal_count(Animal::Boar),
            1 - count
        );
        let save = session.export_save().unwrap();
        let mut restored = initial.clone();
        restored.import_save(&save).unwrap();
        assert_eq!(restored.game.state_hash(), session.game.state_hash());
        assert_eq!(restored.game.public, session.game.public);
    }
}

#[test]
fn e162_real_other_seat_owner_cannot_be_answered_by_human() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    assert!(set.definition("E162").is_some());
    let mut hands = vec![Vec::new(), vec!["E162".to_owned()]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E162");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 1 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 162,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    work(&mut game, 0, Space::Forest, Detail::None);
    work(
        &mut game,
        1,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E162".into(),
        },
    );
    work(&mut game, 0, Space::ReedBank, Detail::None);
    assert_eq!(game.public.active_player, 1);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    assert_eq!(game.public.round, 2);
    let pending = game.pending().unwrap();
    let offer = crate::round_boundary::opening_offer(pending).unwrap();
    assert_eq!(offer.card_id, "E162");
    assert_eq!(offer.player, 1);
    let id = pending.id;
    let missing = crate::round_boundary::entrepreneur_missing_goods(&game.public.players[1]);
    assert!(!missing.is_empty());
    let good = missing[0];
    let food = game.public.players[1].supply.food;
    assert!(food > 0);
    assert_eq!(crate::round_boundary::entrepreneur_food(&game, 1), 0);

    // The real round-opening decision belongs to the other seat. The
    // human Web session must not render or answer it, even with the exact id
    // and an otherwise legal E162 answer.
    let mut session = Session::new(config).unwrap();
    session.game = game;
    assert_ne!(
        session.view()["decision"]["type"],
        json!("e162_entrepreneur")
    );
    let before = session.game.public.clone();
    let hash = session.game.state_hash();
    for answer in [
        json!({"decision_id": id, "e162_action": "deposit", "good": good}),
        json!({"decision_id": id, "e162_action": "decline"}),
    ] {
        assert!(session.resolve_decision(&answer).is_err());
        assert_eq!(session.game.public, before);
        assert_eq!(session.game.state_hash(), hash);
        assert_eq!(session.game.pending().unwrap().id, id);
    }

    // CPU advancement alone may resolve the CPU-owned optional choice.
    // The existing headless default is decline, not a human-made deposit.
    session.advance_cpu().unwrap();
    assert!(!session.game.has_pending());
    assert_eq!(session.game.public.active_player, 0);
    assert_eq!(session.game.public.players[1].supply.food, food);
    assert_eq!(session.game.public.players[1].supply.get(good), 0);
    assert_eq!(
        crate::round_boundary::entrepreneur_food(&session.game, 1),
        0
    );
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.game.public, session.game.public);
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
}

#[test]
fn c167_web_ordinary_owner_offer_validates_and_applies_accept_and_decline() {
    let (game, _actor) = crate::c167_test_fixture::game_before_fencing(0, false);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(crate::c167_test_fixture::fencing_action(&session.game))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c167_cattle_buyer");
    assert_eq!(offer["player"], 0);
    assert!(!offer["options"].as_array().unwrap().is_empty());
    let id = offer["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let hash = session.game.state_hash();
    for bad in [
        json!({"decision_id":id + 1,"choice_index":0}),
        json!({"decision_id":id,"choice_index":999}),
        json!({"decision_id":id,"animal":"dragon"}),
        json!({"decision_id":id,"accept":true}),
        json!({"decision_id":id,"choice_index":0,"animal":"sheep"}),
    ] {
        assert!(
            session.resolve_decision(&bad).is_err(),
            "accepted invalid {bad}"
        );
        assert_eq!(session.game.state_hash(), hash);
    }

    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], offer);
    let food_before = restored.game.public.players[0].supply.get(Good::Food);
    restored
        .resolve_decision(&json!({"decision_id":id,"choice_index":0}))
        .unwrap();
    let cost = u32::try_from(offer["options"][0]["cost"].as_u64().unwrap()).unwrap();
    assert_eq!(
        restored.game.public.players[0].supply.get(Good::Food),
        food_before - cost
    );
    let selected = offer["options"][0]["animal"].as_str().unwrap();
    let count = |player: &crate::model::Player, animal: &str| match animal {
        "sheep" => player.animal_count(Animal::Sheep),
        "boar" => player.animal_count(Animal::Boar),
        "cattle" => player.animal_count(Animal::Cattle),
        _ => unreachable!(),
    };
    assert_eq!(
        count(&restored.game.public.players[0], selected),
        count(&session.game.public.players[0], selected) + 1
    );

    let mut declined = session.clone();
    let before = declined.game.public.players[0].clone();
    declined
        .resolve_decision(&json!({"decision_id":id,"choice_index":null}))
        .unwrap();
    assert_eq!(declined.game.public.players[0].supply, before.supply);
    assert_eq!(
        declined.game.public.players[0].animal_count(Animal::Sheep),
        before.animal_count(Animal::Sheep)
    );
}

#[test]
fn c167_web_final_worker_stages_owner_choice_before_harvest() {
    // Allocate a historical Web stage ID before the offer is staged. The
    // reused-ID regression below must not accidentally use a fresh ID.
    let previously_issued_id = Session::next_stage_id();
    let (game, _actor) = crate::c167_test_fixture::game_before_fencing(0, true);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(crate::c167_test_fixture::fencing_action(&session.game))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c167_cattle_buyer");
    assert!(session.view()["harvest"].is_null());
    let id = offer["decision_id"].as_u64().unwrap();
    assert_ne!(id, previously_issued_id);
    let saved = session.export_save().unwrap();
    assert_eq!(saved["session"]["c167_staged"], json!(true));
    assert_eq!(saved["c167"]["offer"], offer);
    assert_eq!(saved["c167"]["offer_id"], json!(id));

    // A staged C167 choice cannot be restored from an ordinary pre-work save,
    // a partial sidecar, or a sidecar carrying another offer/decision. In
    // particular, changing only the Web stage ID must not be accepted merely
    // because the reconstructed pending decision is still C167.
    let mut invalid = Vec::new();
    let mut missing_sidecar = saved.clone();
    missing_sidecar.as_object_mut().unwrap().remove("c167");
    invalid.push(missing_sidecar);
    let mut missing_offer_id = saved.clone();
    missing_offer_id["c167"]
        .as_object_mut()
        .unwrap()
        .remove("offer_id");
    invalid.push(missing_offer_id);
    let mut missing_offer = saved.clone();
    missing_offer["c167"]
        .as_object_mut()
        .unwrap()
        .remove("offer");
    invalid.push(missing_offer);
    let mut malformed = saved.clone();
    malformed["c167"] = json!("not a C167 sidecar");
    invalid.push(malformed);
    let mut malformed_answers = saved.clone();
    malformed_answers["c167"]["answers"] = json!("not an answer list");
    invalid.push(malformed_answers);
    let mut wrong_type = saved.clone();
    wrong_type["c167"]["offer"]["type"] = json!("a003_select");
    invalid.push(wrong_type);
    let mut unrelated_decision = saved.clone();
    unrelated_decision["c167"]["decision"]["player"] = json!(1);
    invalid.push(unrelated_decision);
    let mut arbitrary_stage_id = saved.clone();
    arbitrary_stage_id["c167"]["offer_id"] = json!(id + 1);
    invalid.push(arbitrary_stage_id);
    let mut reused_stage_id = saved.clone();
    reused_stage_id["c167"]["offer_id"] = json!(previously_issued_id);
    invalid.push(reused_stage_id);
    let mut mismatched_stage_payload = saved.clone();
    mismatched_stage_payload["c167"]["offer"]["decision_id"] = json!(id + 1);
    invalid.push(mismatched_stage_payload);
    let mut coordinated_stage_id = saved.clone();
    coordinated_stage_id["c167"]["offer_id"] = json!(id + 1);
    coordinated_stage_id["c167"]["offer"]["decision_id"] = json!(id + 1);
    invalid.push(coordinated_stage_id);
    let mut conflicting_sidecars = saved.clone();
    conflicting_sidecars["paper_knife"] = saved["c167"].clone();
    invalid.push(conflicting_sidecars);
    for bad in invalid {
        let mut candidate = session.clone();
        assert!(candidate.import_save(&bad).is_err(), "accepted {bad}");
        assert_eq!(candidate.export_save().unwrap(), saved);
    }

    for accept in [false, true] {
        let mut restored = Session::new(session.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        assert_eq!(restored.export_save().unwrap(), saved);
        let before = restored.game.public.players[0].clone();
        let selection = if accept { json!(0) } else { Value::Null };
        restored
            .resolve_decision(&json!({"decision_id":id,"choice_index":selection}))
            .unwrap();
        assert_eq!(restored.game.public.players[0].supply, before.supply);
        let Some(PendingHarvest::Feeding(work)) = restored.pending.as_ref() else {
            panic!("the final C167 answer must lead to manual feeding");
        };
        let projection = work.final_work_projection(&restored.game).unwrap();
        let projected = &projection.public.players[0];
        assert_eq!(offer["options"][0]["animal"], "sheep");
        assert_eq!(
            projected.supply.food,
            before.supply.food - u32::from(accept)
        );
        assert_eq!(
            projected.animal_count(Animal::Sheep),
            before.animal_count(Animal::Sheep) + u32::from(accept)
        );
        restored
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        if restored.view()["harvest"]["phase"] == "breeding" {
            restored
                .harvest(&json!({"breeding": crate::breeding::BreedingPlan {
                    births: vec![],
                    before_birth: None,
                    e090_plows: 0,
                }}))
                .unwrap();
        }
        assert!(restored.view()["harvest"].is_null());
        assert_eq!(restored.game.public.round, 5);
        replay::assert_session_replay(&mut restored);
    }

    // A valid C167 sidecar from this final-worker fixture is unrelated to an
    // ordinary pre-work save. It must not be attached to that save merely
    // because both games contain C167 in their catalogs.
    let (ordinary_game, _) = crate::c167_test_fixture::game_before_fencing(0, false);
    let mut ordinary = Session::new(ordinary_game.config.clone()).unwrap();
    ordinary.game = ordinary_game;
    let ordinary_saved = ordinary.export_save().unwrap();
    assert!(ordinary_saved.get("c167").is_none());
    let mut unrelated = ordinary_saved.clone();
    unrelated["c167"] = saved["c167"].clone();
    let mut candidate = ordinary.clone();
    assert!(candidate.import_save(&unrelated).is_err());
    assert_eq!(candidate.export_save().unwrap(), ordinary_saved);

    let mut ordinary_restored = Session::new(ordinary.game.config.clone()).unwrap();
    ordinary_restored.import_save(&ordinary_saved).unwrap();
    assert_eq!(ordinary_restored.export_save().unwrap(), ordinary_saved);
}

#[test]
fn c167_web_cpu_animal_prefix_preserves_human_offer_and_staged_answer() {
    let (game, _actor) = crate::c167_test_fixture::game_before_earlier_pause_c167(0);

    // The same CPU default is accepted when a PostWorkSequence replays the
    // recorded prefix, even though D083 has no dedicated Web offer view.
    let mut paused = game.clone();
    let Transition::Paused(prefix) = paused
        .apply_with_decisions(crate::c167_test_fixture::fencing_action(&paused))
        .expect("D083 must pause before C167")
    else {
        panic!("D083 must be the first pause");
    };
    assert_eq!(prefix.context["card"], "D083", "actual phase receipt");
    assert!(matches!(
        &prefix.kind,
        PendingKind::ChooseAnimalPlacement {
            source_card,
            animal: Animal::Boar,
            amount: 1,
        } if source_card == "C147"
    ));
    let answer = prefix
        .headless_default_resolution()
        .expect("D083 has a deterministic CPU placement");
    let fencing = crate::c167_test_fixture::fencing_action(&paused).space;
    assert!(post_work_sequence_accepts_answer(&paused, fencing, &answer));
    assert!(
        !post_work_sequence_accepts_answer(&paused, Space::WesternQuarry, &answer),
        "a CPU default cannot be replayed against a different action"
    );
    assert!(
        !post_work_sequence_accepts_answer(
            &paused,
            fencing,
            &PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": false}),
            },
        ),
        "the CPU-prefix gate requires the exact headless-default answer"
    );
    let mut valid_preview = paused.clone();
    assert!(
        preview_resume_post_work_sequence(&mut valid_preview, fencing, answer.clone()).is_ok(),
        "the genuine D083 receipt must still replay"
    );
    let mut human_decision = paused.clone();
    human_decision.pending.as_mut().expect("D083 pause").player = 0;
    assert!(
        !post_work_sequence_accepts_answer(&human_decision, fencing, &answer),
        "the CPU-prefix gate cannot consume a human decision"
    );
    // Pending decisions are excluded from Game::state_hash, so changing only
    // this receipt isolates the gate from state-hash validation.
    let mut wrong_context = paused.clone();
    wrong_context.pending.as_mut().expect("D083 pause").context["card"] = json!("C147");
    let wrong_pending = wrong_context.pending().expect("D083 pause");
    assert!(c167_d083_prefix_default(&wrong_context, wrong_pending).is_none());
    assert!(
        !post_work_sequence_accepts_answer(&wrong_context, fencing, &answer),
        "a forged card receipt cannot authorize CPU prefix replay"
    );
    let mut wrong_preview = wrong_context;
    assert!(
        preview_resume_post_work_sequence(&mut wrong_preview, fencing, answer.clone()).is_err(),
        "a forged card receipt cannot resume the preview"
    );

    // The live Web boundary resolves that CPU prefix and stops at the human
    // owner's C167 choice rather than auto-declining it.
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(crate::c167_test_fixture::fencing_action(&session.game))
        .unwrap();
    assert_eq!(
        session.view()["decision"]["type"],
        json!("c167_cattle_buyer")
    );
}

#[test]
fn c167_web_final_worker_d083_prefix_save_restore_and_tamper() {
    let (game, _actor) = crate::c167_test_fixture::game_before_earlier_pause_c167_final(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .queue_or_apply(crate::c167_test_fixture::fencing_action(&session.game))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c167_cattle_buyer");
    let id = offer["decision_id"].as_u64().unwrap();
    let offered_option = offer["options"]
        .as_array()
        .unwrap()
        .first()
        .expect("C167 must offer at least one canonical animal");
    let offered_animal = match offered_option["animal"].as_str().unwrap() {
        "sheep" => Animal::Sheep,
        "boar" => Animal::Boar,
        "cattle" => Animal::Cattle,
        other => panic!("unexpected C167 animal option: {other}"),
    };
    let offered_cost = u32::try_from(offered_option["cost"].as_u64().unwrap()).unwrap();
    let saved = session.export_save().unwrap();
    assert_eq!(saved["session"]["c167_staged"], json!(true));
    let recorded_answers = saved["c167"]["answers"].as_array().unwrap();
    assert_eq!(recorded_answers.len(), 1, "only the genuine D083 prefix");
    let recorded_answer = match &session.pending {
        Some(PendingHarvest::PostWorkSequence { answers, .. }) => {
            answers.first().cloned().expect("D083 answer")
        }
        _ => panic!("the final D083 prefix must be staged"),
    };
    let PendingResolution::ChooseAnimalPlacement { plan } = recorded_answer else {
        panic!("D083 must record its animal placement");
    };
    assert_eq!(plan.animal, Animal::Boar);
    let mut forged_answer = plan.clone();
    forged_answer.animal = Animal::Sheep;
    let mut forged = saved.clone();
    forged["c167"]["answers"][0] = serde_json::to_value(PendingResolution::ChooseAnimalPlacement {
        plan: forged_answer,
    })
    .unwrap();
    let mut candidate = session.clone();
    assert!(candidate.import_save(&forged).is_err());
    assert_eq!(candidate.export_save().unwrap(), saved);

    for accept in [false, true] {
        let mut restored = Session::new(session.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        assert_eq!(restored.export_save().unwrap(), saved);
        let before = restored.game.public.players[0].clone();
        let selection = if accept { json!(0) } else { Value::Null };
        restored
            .resolve_decision(&json!({"decision_id":id,"choice_index":selection}))
            .unwrap();
        assert_eq!(restored.game.public.players[0].supply, before.supply);
        let Some(PendingHarvest::Feeding(work)) = restored.pending.as_ref() else {
            panic!("the restored C167 answer must lead to manual feeding");
        };
        let projection = work.final_work_projection(&restored.game).unwrap();
        let projected = &projection.public.players[0];
        assert_eq!(
            projected.supply.food,
            before.supply.food - u32::from(accept) * offered_cost
        );
        assert_eq!(
            projected.animal_count(offered_animal),
            before.animal_count(offered_animal) + u32::from(accept)
        );
        restored
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        if restored.view()["harvest"]["phase"] == "breeding" {
            restored
                .harvest(&json!({"breeding": crate::breeding::BreedingPlan {
                    births: vec![],
                    before_birth: None,
                    e090_plows: 0,
                }}))
                .unwrap();
        }
        assert!(restored.view()["harvest"].is_null());
        assert_eq!(restored.game.public.round, 5);
        replay::assert_session_replay(&mut restored);
    }
}

#[test]
fn c167_web_cpu_owner_uses_decline_default() {
    let (game, _actor) = crate::c167_test_fixture::game_before_fencing(1, false);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.players[1].clone();
    session
        .queue_or_apply(crate::c167_test_fixture::fencing_action(&session.game))
        .unwrap();
    assert!(!session.game.has_pending());
    assert_eq!(session.game.public.players[1].supply, before.supply);
    assert_eq!(
        session.game.public.players[1].animal_count(Animal::Sheep),
        before.animal_count(Animal::Sheep)
    );
}

fn e148_web_game() -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};

    let cards = card_set_for_game(4, true);
    let actual = cards.definition("E148").unwrap().clone();
    let c138 = cards.definition("C138").unwrap().clone();
    let mut definitions = vec![actual, c138];
    let mut hands = vec![Vec::new(); 4];
    hands[0].push("E148".into());
    hands[3].push("C138".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && (seat == 0 || seat == 3) {
                6
            } else {
                7
            };
            for index in 0..count {
                let id = format!("E148_WEB_{kind:?}_{seat}_{index}");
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
            seed: 3922,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

fn e148_web_play_owner(game: &mut Game, reserved: Space) {
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E148".into(),
            },
        })
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
        spaces: vec![reserved],
    })
    .unwrap();
}

#[test]
fn e148_web_place_triggered_reserved_stable_choice() {
    let mut game = e148_web_game();
    e148_web_play_owner(&mut game, Space::DayLaborer);
    assert_eq!(game.public.active_player, 1);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }));
    session.advance_cpu().unwrap();

    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "e148_place_triggered_reserved_stable");
    assert_eq!(view["source_card"], "E148");
    assert_eq!(view["trigger_space"], json!(Space::DayLaborer));
    assert_eq!(view["player"], 0);
    let sites = view["valid_sites"].as_array().unwrap();
    assert!(!sites.is_empty());
    let site_index = sites.len() - 1;
    let cell = sites[site_index].as_u64().unwrap() as usize;
    let id = view["decision_id"].as_u64().unwrap();
    assert!(!session.game.public.players[0]
        .e148_reserved_spaces
        .contains(&Space::DayLaborer));

    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], view);
    for invalid in [
        json!({"decision_id": id + 1, "site_index": site_index}),
        json!({"decision_id": id, "site_index": sites.len()}),
        json!({"decision_id": id, "site_index": null}),
        json!({"decision_id": id, "cancel": true}),
    ] {
        assert!(restored.resolve_decision(&invalid).is_err());
        assert_eq!(restored.view()["decision"], view);
    }

    let mut branch = restored.clone();
    branch
        .resolve_decision(&json!({"decision_id": id, "site_index": site_index}))
        .unwrap();
    let owner = &branch.game.public.players[0];
    assert!(owner.farm[cell].stable);
    assert_eq!(owner.occupied_stables(), 1);
    assert_eq!(owner.available_stables(), 3);
    assert!(!owner.e148_reserved_spaces.contains(&Space::DayLaborer));
}

#[test]
fn e148_web_rejects_another_seats_triggered_stable_answer() {
    let mut game = e148_web_game();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E148");
    }
    game.cards.undealt.retain(|id| id != "E148");
    game.public.players[1].played_cards.push("E148".into());
    game.public.players[1]
        .e148_reserved_spaces
        .insert(Space::DayLaborer);

    let transition = game
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    let pending = match transition {
        Transition::Paused(pending) => pending,
        Transition::Completed => panic!("expected the CPU owner's E148 choice"),
    };
    assert_eq!(pending.player, 1);
    let PendingKind::PlaceTriggeredReservedStable { valid_sites, .. } = &pending.kind else {
        panic!("expected E148's triggered stable choice");
    };
    assert!(!valid_sites.is_empty());
    let id = pending.id;

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.state_hash();
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "site_index": 0}))
        .is_err());
    assert_eq!(session.game.state_hash(), before);
    assert!(session.game.pending().is_some());
}

#[test]
fn e148_web_place_triggered_reserved_stable_before_harvest() {
    let mut game = e148_web_game();
    e148_web_play_owner(&mut game, Space::DayLaborer);
    a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    a129_use_space(
        &mut game,
        3,
        Space::ExtraLessons,
        Detail::PlayOccupation {
            card_id: "C138".into(),
        },
    );
    // The owner may use their own reserved space without consuming it.
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 2, Space::Forest, Detail::None);
    a129_use_space(&mut game, 3, Space::TravelingPlayers, Detail::None);
    for round in 2..=4 {
        // Keep Day Laborer unused by the other seats in the final round so
        // player 3 can be the final worker who triggers the human owner.
        let first = if round == 4 {
            Space::Fishing
        } else {
            Space::DayLaborer
        };
        a129_use_space(&mut game, 0, first, Detail::None);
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
    assert!(game.public.players[3]
        .played_cards
        .iter()
        .any(|id| id == "C138"));
    assert!(game.public.players[0]
        .e148_reserved_spaces
        .contains(&Space::DayLaborer));

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }));
    assert!(matches!(
        &session.pending,
        Some(PendingHarvest::PostWorkSequence { .. })
    ));
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "e148_place_triggered_reserved_stable");
    let sites = view["valid_sites"].as_array().unwrap();
    let site_index = sites.len() - 1;
    let cell = sites[site_index].as_u64().unwrap() as usize;
    let id = view["decision_id"].as_u64().unwrap();

    // E148's printed reservations do not include Fencing. A recorded stable
    // answer must not be replayed against a different triggering action, and
    // an unresolved E148-only stage is not a supported save sidecar.
    let mut wrong_action = match &session.pending {
        Some(PendingHarvest::PostWorkSequence { game, .. }) => (**game).clone(),
        _ => panic!("the E148 final-work stage must be staged"),
    };
    assert!(preview_resume_post_work_sequence(
        &mut wrong_action,
        Space::Fencing,
        PendingResolution::PlaceTriggeredReservedStable { site_index },
    )
    .is_err());
    assert!(session.export_save().is_err());

    session
        .resolve_decision(&json!({"decision_id": id, "site_index": site_index}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("manual feeding expected after the E148 answer");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert!(projected.players[0].farm[cell].stable);

    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let breeding = {
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("manual breeding expected");
        };
        let projected = work.preview(&session.game, Some(feeding)).unwrap();
        BreedingPlan::simple(&projected.players[0])
    };
    session.harvest(&json!({"breeding": breeding})).unwrap();
    assert!(session.game.public.players[0].farm[cell].stable);
}

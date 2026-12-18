use agricola_re_ai::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, ConstructionPayment, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, Space};

fn step(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("R{} {space:?}: {e}", game.public.round));
}

fn next_owner(game: &mut Game) {
    while game.public.active_player != 0 {
        let space = [
            Space::Grove,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Copse,
            Space::Hollow,
            Space::DayLaborer,
            Space::TravelingPlayers,
        ]
        .into_iter()
        .find(|s| game.legal_spaces().contains(s))
        .unwrap();
        step(game, space, Detail::None);
    }
}

fn ready_for_renovation() -> Game {
    ready_for_renovation_with_goods(true)
}

fn ready_for_renovation_with_goods(stock: bool) -> Game {
    ready_for_renovation_with_grants(stock, false)
}

fn ready_for_renovation_with_grants(stock: bool, grants: bool) -> Game {
    let mut set = card_set_for_game(4, true);
    assert!(set.definition("A123").is_none());
    set.definitions.push(CardDefinition {
        id: "A123".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![],
    });
    if grants {
        assert!(set.definition("E052").is_none());
        set.definitions.push(CardDefinition {
            id: "E052".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![
                agricola_re_ai::cards::CardEffect::AfterRoomBuildPlaceOnCard {
                    good: Good::Clay,
                    amount: 1,
                },
            ],
        });
    }
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(move |c| {
                c.kind == kind && !["A123", "B145", "A149", "D002", "E052"].contains(&c.id.as_str())
            })
            .map(|c| c.id.clone())
    };
    let fixed = ["A123", "B145", "A149"];
    let mut occupations = fixed
        .into_iter()
        .chain(grants.then_some("E052"))
        .map(str::to_owned)
        .chain(ids(CardKind::Occupation));
    let mut minors = std::iter::once("D002".to_owned()).chain(ids(CardKind::MinorImprovement));
    let hands = (0..4)
        .map(|_| {
            occupations
                .by_ref()
                .take(7)
                .chain(minors.by_ref().take(7))
                .collect()
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 123,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    step(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A123".into(),
        },
    );
    next_owner(&mut game);
    step(
        &mut game,
        if stock {
            Space::ReedBank
        } else {
            Space::Forest
        },
        Detail::None,
    );
    next_owner(&mut game);
    step(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "B145".into(),
        },
    );
    next_owner(&mut game);
    step(&mut game, Space::Forest, Detail::None);
    next_owner(&mut game);
    while game.public.round < 7 {
        if grants && [3, 4].contains(&game.public.round) {
            let card_id = if game.public.round == 3 {
                "A149"
            } else {
                "E052"
            };
            step(
                &mut game,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: card_id.into(),
                },
            );
        } else {
            step(
                &mut game,
                if stock {
                    Space::ReedBank
                } else {
                    Space::Forest
                },
                Detail::None,
            );
        }
        next_owner(&mut game);
        let space = if stock {
            match game.public.round {
                2 => Space::Forest,
                3 | 5 => Space::Hollow,
                _ => Space::ClayPit,
            }
        } else {
            Space::TravelingPlayers
        };
        step(&mut game, space, Detail::None);
        next_owner(&mut game);
    }
    game
}

#[test]
fn a123_regular_worker_actions_pay_wood_for_two_materials_and_replay() {
    let mut game = ready_for_renovation();
    let renovate = || Detail::WithConstructionPayment {
        detail: Box::new(Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        }),
        payment: ConstructionPayment::FrameRenovation {
            replace_reed: false,
        },
    };
    let start = game.public.players[0].supply.clone();
    step(&mut game, Space::HouseRedevelopment, renovate());
    let owner = &game.public.players[0];
    assert_eq!(owner.house, House::Clay);
    assert_eq!(owner.supply.clay, start.clay);
    assert_eq!(owner.supply.wood, start.wood - 1);
    assert_eq!(owner.supply.reed, start.reed - 1);
    next_owner(&mut game);
    let mut build = game.clone();
    let snapshot = build.save_json().unwrap();
    let duplicate = Action {
        space: Space::FarmExpansion,
        detail: Detail::WithConstructionPayment {
            detail: Box::new(Detail::Build {
                rooms: vec![1, 6],
                stables: vec![],
            }),
            payment: ConstructionPayment::FrameRooms {
                frame_sites: vec![6, 6],
                wood_sites: vec![],
            },
        },
    };
    assert!(build.apply(duplicate).is_err());
    assert_eq!(build.save_json().unwrap(), snapshot);
    let before = build.public.players[0].supply.clone();
    step(
        &mut build,
        Space::FarmExpansion,
        Detail::WithConstructionPayment {
            detail: Box::new(Detail::Build {
                rooms: vec![1, 6],
                stables: vec![],
            }),
            payment: ConstructionPayment::FrameRooms {
                frame_sites: vec![6],
                wood_sites: vec![],
            },
        },
    );
    let actual = &build.public.players[0];
    assert_eq!(actual.rooms(), 4);
    assert_eq!(actual.supply.get(Good::Clay), before.clay - 8);
    assert_eq!(actual.supply.wood, before.wood - 1);
    assert_eq!(actual.supply.reed, before.reed - 4);
    let saved = build.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    step(&mut game, Space::Forest, Detail::None);
    next_owner(&mut game);
    let before = game.public.players[0].supply.clone();
    step(&mut game, Space::HouseRedevelopment, renovate());
    let owner = &game.public.players[0];
    assert_eq!(owner.house, House::Stone);
    assert_eq!(owner.supply.stone, before.stone);
    assert_eq!(owner.supply.wood, before.wood - 1);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn a123_web_payment_combines_b145_for_each_construction_and_replays() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let board = ready_for_renovation();
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut wrapper = web.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&wrapper).unwrap();
    let hint = web.view()["detail_hints"]["house_redevelopment"]["frame_payment"].clone();
    assert_eq!(
        (
            hint["frame"]["wood"].as_u64(),
            hint["frame"]["reed"].as_u64()
        ),
        (Some(1), Some(1))
    );
    assert_eq!(
        (
            hint["combined"]["wood"].as_u64(),
            hint["combined"]["reed"].as_u64()
        ),
        (Some(2), Some(0))
    );
    let before = board.public.players[0].supply.clone();
    web.play(&json!(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::WithConstructionPayment {
            detail: Box::new(Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![]
            }),
            payment: ConstructionPayment::FrameRenovation { replace_reed: true },
        }
    }))
    .unwrap();
    let saved = web.export_save().unwrap();
    let clay = Game::load_json(&saved["game"].to_string()).unwrap();
    let owner = &clay.public.players[0];
    assert_eq!(owner.house, House::Clay);
    assert_eq!(owner.supply.wood, before.wood - 2);
    assert_eq!(owner.supply.clay, before.clay);
    assert_eq!(owner.supply.reed, before.reed);
    assert_eq!(clay.public.active_player, 0);
    let mut ready = clay.clone();
    let open = [
        Space::Forest,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Grove,
        Space::Hollow,
        Space::Copse,
        Space::TravelingPlayers,
        Space::Fishing,
        Space::ReedBank,
    ]
    .into_iter()
    .find(|space| ready.legal_spaces().contains(space))
    .unwrap();
    step(&mut ready, open, Detail::None);
    next_owner(&mut ready);
    assert_eq!(ready.public.round, 8);
    let owner = &ready.public.players[0];
    let mut wrapper = web.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&ready.save_json().unwrap()).unwrap();
    web.import_save(&wrapper).unwrap();
    let hint = web.view()["detail_hints"]["farm_expansion"]["frame_payment"].clone();
    assert_eq!(
        (
            hint["combined"]["amount"].as_u64(),
            hint["combined"]["wood"].as_u64(),
            hint["combined"]["reed"].as_u64()
        ),
        (Some(3), Some(2), Some(0))
    );
    web.play(&json!(Action {
        space: Space::FarmExpansion,
        detail: Detail::WithConstructionPayment {
            detail: Box::new(Detail::Build {
                rooms: vec![1],
                stables: vec![]
            }),
            payment: ConstructionPayment::FrameRooms {
                frame_sites: vec![1],
                wood_sites: vec![1]
            },
        }
    }))
    .unwrap();
    let saved = web.export_save().unwrap();
    let rebuilt = Game::load_json(&saved["game"].to_string()).unwrap();
    let after = &rebuilt.public.players[0];
    assert_eq!(after.rooms(), 3);
    assert_eq!(after.supply.wood, owner.supply.wood - 2);
    assert_eq!(after.supply.clay, owner.supply.clay - 3);
    assert_eq!(after.supply.reed, owner.supply.reed);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&rebuilt.save_json().unwrap()).unwrap(),
        saved["game"]
    );
}

#[test]
fn a123_only_combined_payment_is_visible_and_cpu_can_use_it() {
    use agricola_re_ai::engine::FreeAction;
    use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let mut board = ready_for_renovation_with_goods(false);
    for (space, key, clay, expected_clay) in [
        (Space::HouseRedevelopment, "house_redevelopment", 0, 0),
        (Space::FarmExpansion, "farm_expansion", 3, 0),
    ] {
        assert_eq!(board.public.players[0].supply.reed, 0);
        assert_eq!(board.public.players[0].supply.clay, clay);
        assert!(board.legal_spaces().contains(&space));
        let mut web = Session::new(board.config.clone()).unwrap();
        let mut save = web.export_save().unwrap();
        save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
        web.import_save(&save).unwrap();
        if std::env::var_os("A123_EXPORT_BROWSER").is_some() {
            println!(
                "A123_BROWSER={}",
                json!({"space":space,"save_text":save.to_string()})
            );
        }
        let view = web.view();
        let hint = &view["detail_hints"][key]["frame_payment"];
        assert_eq!(hint["ordinary"], false);
        assert_eq!(hint["frame"], Value::Null);
        assert_eq!(hint["combined"]["wood"], 2);
        assert_eq!(hint["combined"]["reed"], 0);
        let action = SimpleDetails
            .produce(&board.observation(0).unwrap(), space)
            .unwrap();
        let detail = match &action.detail {
            Detail::WithConstructionPayment { detail, payment } => {
                match payment {
                    ConstructionPayment::FrameRenovation { replace_reed: true } => {
                        assert_eq!(space, Space::HouseRedevelopment)
                    }
                    ConstructionPayment::FrameRooms {
                        frame_sites,
                        wood_sites,
                    } if frame_sites == wood_sites => assert_eq!(space, Space::FarmExpansion),
                    other => panic!("combined CPU tender required, got {other:?}"),
                }
                detail.as_ref().clone()
            }
            other => panic!("combined CPU tender required, got {other:?}"),
        };
        let snapshot = board.save_json().unwrap();
        assert!(board.apply(Action { space, detail }).is_err());
        assert_eq!(board.save_json().unwrap(), snapshot);
        let before = board.public.players[0].supply.wood;
        web.play(&json!(&action)).unwrap();
        let saved = web.export_save().unwrap();
        let cpu_replay = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(cpu_replay.public.players[0].supply.wood, before - 2);
        assert_eq!(cpu_replay.public.players[0].supply.clay, expected_clay);
        assert_eq!(cpu_replay.public.players[0].supply.reed, 0);
        board.apply(action).unwrap();
        assert_eq!(
            board.public.players[0].supply,
            cpu_replay.public.players[0].supply
        );
        let save = board.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        if space == Space::HouseRedevelopment {
            next_owner(&mut board);
            step(&mut board, Space::ClayPit, Detail::None);
            next_owner(&mut board);
            let excess = board.public.players[0].supply.clay - 3;
            if excess > 0 {
                board
                    .apply_free(
                        0,
                        FreeAction::DiscardGood {
                            good: Good::Clay,
                            quantity: excess,
                        },
                    )
                    .unwrap();
            }
        }
    }
}

#[test]
fn a123_card_grants_preserve_dwelling_handoff_and_room_event() {
    use agricola_re_ai::engine::FreeAction;
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
    let board = ready_for_renovation_with_grants(false, true);
    assert_eq!(board.public.players[0].supply.clay, 0);
    assert_eq!(board.public.players[0].supply.reed, 0);
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let session_for = |game: &Game| {
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut save = session.export_save().unwrap();
        save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&save).unwrap();
        session
    };
    let mut dwelling = board.clone();
    let action = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D002".into(),
        },
    };
    let mut web = session_for(&board);
    web.play(&json!(&action)).unwrap();
    let view = web.view();
    let offer_id = &view["decision"]["decision_id"];
    assert_eq!(view["decision"]["type"], "dwelling_plan_renovation");
    assert_eq!(view["decision"]["frame_payment"]["combined"]["wood"], 2);
    assert!(web
        .resolve_decision(
            &json!({"decision_id":offer_id,"confirmed":false,"with_frame":true,"with_wood":true})
        )
        .is_err());
    assert_eq!(web.view()["decision"], view["decision"]);
    web.resolve_decision(
        &json!({"decision_id":offer_id,"confirmed":true,"with_frame":true,"with_wood":true}),
    )
    .unwrap();
    let replay = Game::load_json(&web.export_save().unwrap()["game"].to_string()).unwrap();
    assert_eq!(replay.public.players[0].house, House::Clay);
    assert!(replay.cards.hands
        [agricola_re_ai::post_play_destination::left_neighbor_seat(0, 4).unwrap()]
    .iter()
    .any(|id| id == "D002"));
    let Transition::Paused(offer) = dwelling.apply_with_decisions(action).unwrap() else {
        panic!("Dwelling Plan must offer a payable Frame Builder renovation")
    };
    assert!(matches!(
        offer.kind,
        PendingKind::RenovationPayment {
            ordinary: false,
            ..
        }
    ));
    let saved = dwelling.save_json().unwrap();
    for accepted in [false, true] {
        let mut branch = Game::load_json(&saved).unwrap();
        let initial_wood = branch.public.players[0].supply.wood;
        let resolution = if accepted {
            PendingResolution::RenovateWithFrame { replace_reed: true }
        } else {
            PendingResolution::Renovate { confirmed: false }
        };
        branch.resolve_pending_and_resume(resolution).unwrap();
        assert_eq!(
            branch.public.players[0].house,
            if accepted { House::Clay } else { House::Wood }
        );
        assert_eq!(
            branch.public.players[0].supply.wood,
            initial_wood - 2 * u32::from(accepted)
        );
        let receiver = (0..4)
            .find(|&seat| branch.cards.hands[seat].iter().any(|id| id == "D002"))
            .unwrap();
        assert_eq!(
            receiver,
            agricola_re_ai::post_play_destination::left_neighbor_seat(0, 4).unwrap()
        );
        let saved = branch.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }

    let mut artist = board;
    let renovation = SimpleDetails
        .produce(&artist.observation(0).unwrap(), Space::HouseRedevelopment)
        .unwrap();
    artist.apply(renovation).unwrap();
    next_owner(&mut artist);
    step(&mut artist, Space::ClayPit, Detail::None);
    next_owner(&mut artist);
    let excess = artist.public.players[0].supply.clay - 3;
    if excess > 0 {
        artist
            .apply_free(
                0,
                FreeAction::DiscardGood {
                    good: Good::Clay,
                    quantity: excess,
                },
            )
            .unwrap();
    }
    let traveling = Action {
        space: Space::TravelingPlayers,
        detail: Detail::None,
    };
    let mut web = session_for(&artist);
    web.play(&json!(&traveling)).unwrap();
    let view = web.view();
    let offer_id = &view["decision"]["decision_id"];
    assert_eq!(view["decision"]["type"], "build_rooms");
    assert_eq!(view["decision"]["frame_payment"]["combined"]["wood"], 2);
    let Transition::Paused(offer) = artist.apply_with_decisions(traveling).unwrap() else {
        panic!("House Artist must offer a payable Frame Builder room")
    };
    let PendingKind::BuildRooms {
        valid_sites,
        default_sites,
        ..
    } = offer.kind
    else {
        panic!("incorrect A149 offer")
    };
    assert!(default_sites.is_empty());
    let site = valid_sites[0];
    assert!(web.resolve_decision(&json!({"decision_id":offer_id,"sites":[site],"frame_sites":[site,site],"wood_sites":[site]})).is_err());
    assert_eq!(web.view()["decision"], view["decision"]);
    web.resolve_decision(
        &json!({"decision_id":offer_id,"sites":[site],"frame_sites":[site],"wood_sites":[site]}),
    )
    .unwrap();
    let replay = Game::load_json(&web.export_save().unwrap()["game"].to_string()).unwrap();
    assert_eq!(replay.public.players[0].rooms(), 3);
    assert!(replay
        .log
        .events
        .iter()
        .any(|event| event.payload["PendingResolution"]
            .get("room_construction")
            .is_some()));
    let saved = artist.save_json().unwrap();
    let wood_before = artist.public.players[0].supply.wood;
    for accepted in [false, true] {
        let mut branch = Game::load_json(&saved).unwrap();
        let resolution = if accepted {
            PendingResolution::BuildRoomsWithFrame {
                sites: vec![site],
                frame_sites: vec![site],
                wood_sites: vec![site],
            }
        } else {
            PendingResolution::BuildRooms { sites: vec![] }
        };
        branch.resolve_pending_and_resume(resolution).unwrap();
        assert_eq!(branch.public.players[0].rooms(), 2 + usize::from(accepted));
        assert_eq!(
            branch.public.players[0].supply.wood,
            wood_before - 2 * u32::from(accepted)
        );
        assert_eq!(
            branch.log.events.last().unwrap().payload["PendingResolution"]
                .get("room_construction")
                .is_some(),
            accepted
        );
        let saved = branch.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

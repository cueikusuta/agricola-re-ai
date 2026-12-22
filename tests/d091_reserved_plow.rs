use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn d091_r5(players: usize, seed: u64) -> Game {
    d091_r5_for_owner(players, seed, 0, false)
}

fn d091_r5_for_owner(players: usize, seed: u64, owner: usize, no_food: bool) -> Game {
    let set = card_set_for_game(players, true);
    assert!(set.definition("D091").is_some());
    let mut hands = vec![Vec::new(); players];
    hands[owner].push("D091".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D091");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == owner && kind == CardKind::Occupation))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D091".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[owner]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [5, 8, 11]
    );
    while game.public.round == 1 || game.public.round < 4 || !game.will_harvest_after_work() {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
            Space::TravelingPlayers,
            Space::MeetingPlace,
        ]
        .into_iter()
        .find(|space| {
            legal.contains(space)
                && (!no_food
                    || game.public.active_player != owner
                    || !matches!(
                        space,
                        Space::DayLaborer | Space::Fishing | Space::TravelingPlayers
                    ))
        })
        .expect("filler");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| {
        legal.contains(space)
            && (!no_food
                || game.public.active_player != owner
                || !matches!(
                    space,
                    Space::DayLaborer | Space::Fishing | Space::TravelingPlayers
                ))
    })
    .expect("last R4 fixer");
    let t = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(p) = t else {
        panic!("R5 reservation should pause")
    };
    assert_eq!(p.player, owner);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("round-space offer");
    };
    assert_eq!(*round, 5);
    assert_eq!(entries[0].card_id, "D091");
    assert_eq!(entries.len(), 1);
    assert_eq!(game.public.players[owner].supply.food == 0, no_food);
    game
}

#[test]
fn owner_resumes_d091_and_chooses_a_real_cell_or_declines() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = d091_r5(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "d091_plow");
        assert_eq!(offer["cost"], 1);
        assert!(offer["cells"].as_array().unwrap().contains(&json!(2)));
        assert!(!offer["cells"].as_array().unwrap().contains(&json!(0)));
        let before = session.export_save().unwrap();
        for cell in [None, Some(2)] {
            let mut w = Session::new(game.config.clone()).unwrap();
            w.import_save(&before).unwrap();
            assert_eq!(w.view()["decision"], offer);
            assert!(w
                .resolve_decision(&json!({"decision_id":offer["decision_id"],
                "d091_cell":0}))
                .is_err());
            assert_eq!(w.export_save().unwrap(), before);
            w.resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .unwrap();
            let saved = w.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            let owner = &result.public.players[0];
            assert_eq!(
                owner.supply.food,
                game.public.players[0].supply.food - u32::from(cell.is_some())
            );
            assert_eq!(owner.fields(), usize::from(cell.is_some()));
            assert!(!owner.round_space_deliveries.contains_key(&5));
            assert!(
                owner.round_space_deliveries.contains_key(&8)
                    && owner.round_space_deliveries.contains_key(&11)
            );
            assert!(w
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .is_err());
            assert_eq!(w.export_save().unwrap(), saved);
        }
    }
}

fn advance(g: &mut Game, target: u8) {
    let mut moves = 0;
    while g.public.round < target {
        moves += 1;
        assert!(moves < 240);
        let legal = g.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
            Space::TravelingPlayers,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("filler");
        let edge = g.public.round + 1 == target
            && g.public.workers_placed.iter().sum::<u8>() == 2 * g.public.players.len() as u8 - 1;
        let action = Action {
            space,
            detail: Detail::None,
        };
        if edge {
            assert!(matches!(
                g.apply_with_decisions(action).unwrap(),
                Transition::Paused(_)
            ));
        } else {
            g.apply(action).unwrap();
        }
    }
}

#[test]
fn later_reserved_rounds_keep_adjacent_choice_and_replay() {
    use agricola_re_ai::model::Tile;
    use agricola_re_ai::pending::PendingResolution;
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let mut game = d091_r5(players, 23);
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Plow { cell: 2 }),
        })
        .unwrap();
        for (round, cell) in [(8, 3), (11, 4)] {
            advance(&mut game, round);
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut paused = session.export_save().unwrap();
            paused["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&paused).unwrap();
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "d091_plow");
            assert!(offer["cells"].as_array().unwrap().contains(&json!(cell)));
            assert!(!offer["cells"].as_array().unwrap().contains(&json!(14)));
            let food = game.public.players[0].supply.food;
            session
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .unwrap();
            let saved = session.export_save().unwrap();
            game = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(game.public.players[0].supply.food, food - 1);
            assert!(matches!(
                game.public.players[0].farm[cell].tile,
                Tile::Field { .. }
            ));
        }
    }
}

fn d091_with_same_round_stable(players: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("D091").is_some());
    set.definitions.push(CardDefinition {
        id: "fixture-known-stable".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![3]),
            payloads: vec![RoundSpacePayload::Stable],
            action: Some(RoundSpaceAction::BuildStable),
            from_supply: true,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("D091".into());
    hands[0].push("fixture-known-stable".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|card| {
            card.kind == kind && card.id != "D091" && card.id != "fixture-known-stable"
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D091".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [5, 8, 11]
    );
    while game.public.round < 2 || game.public.active_player != 0 {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
        ]
        .into_iter()
        .find(|sp| legal.contains(sp))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "fixture-known-stable".into(),
        },
    })
    .unwrap();
    while game.public.round == 1 || game.public.round < 4 || !game.will_harvest_after_work() {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
            Space::TravelingPlayers,
            Space::MeetingPlace,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("filler");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("last R4 fixer");
    let t = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(p) = t else {
        panic!("R5 reservation should pause")
    };
    assert_eq!(p.player, 0);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("round-space offer");
    };
    assert_eq!(*round, 5);
    assert_eq!(entries[0].card_id, "D091");
    assert_eq!(entries.len(), 2);
    assert!(game.public.players[0].supply.food >= 1);
    game
}

#[test]
fn owner_answers_plow_and_stable_in_either_order_and_reopens_between() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = d091_with_same_round_stable(players, 23);
        for stable_first in [false, true] {
            for build in [false, true] {
                let mut session = Session::new(game.config.clone()).unwrap();
                let mut wrapper = session.export_save().unwrap();
                wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
                session.import_save(&wrapper).unwrap();
                let initial = session.view()["decision"].clone();
                assert_eq!(initial["type"], "d091_plow");
                let stable = initial["stables"].as_array().unwrap();
                assert_eq!(stable.len(), 1);
                assert!(stable[0]["cells"].as_array().unwrap().contains(&json!(3)));
                assert_ne!(stable[0]["entry"], json!(0));
                assert!(session.resolve_decision(&json!({
                    "decision_id":initial["decision_id"],"d091_stable_entry":0,"d091_stable_cell":3
                })).is_err());
                assert_eq!(session.view()["decision"], initial);
                let answer = |offer: &serde_json::Value, stable: bool| {
                    if stable {
                        json!({"decision_id":offer["decision_id"],
                               "d091_stable_entry":offer["stables"][0]["entry"],
                               "d091_stable_cell":build.then_some(3)})
                    } else {
                        json!({"decision_id":offer["decision_id"],"d091_cell":2})
                    }
                };
                session
                    .resolve_decision(&answer(&initial, stable_first))
                    .unwrap();
                let pending = session.view()["decision"].clone();
                assert_eq!(
                    pending["type"],
                    if stable_first {
                        "d091_plow"
                    } else {
                        "d091_stable"
                    }
                );
                assert_ne!(pending["decision_id"], initial["decision_id"]);
                let saved = session.export_save().unwrap();
                let mut reopened = Session::new(game.config.clone()).unwrap();
                reopened.import_save(&saved).unwrap();
                assert_eq!(reopened.view()["decision"], pending);
                assert!(reopened
                    .resolve_decision(&answer(&initial, stable_first))
                    .is_err());
                assert_eq!(reopened.export_save().unwrap(), saved);
                reopened
                    .resolve_decision(&answer(&pending, !stable_first))
                    .unwrap();
                let final_save = reopened.export_save().unwrap();
                let result = Game::load_json(&final_save["game"].to_string()).unwrap();
                let owner = &result.public.players[0];
                assert_eq!(owner.fields(), 1);
                assert_eq!(owner.farm[3].stable, build);
                assert_eq!(owner.supply.food, game.public.players[0].supply.food - 1);
                assert!(!owner.round_space_deliveries.contains_key(&5));
                assert!(owner.round_space_deliveries.contains_key(&8));
                assert!(owner.round_space_deliveries.contains_key(&11));
            }
        }
    }
}

fn d091_first_play_r8(players: usize, seed: u64) -> Game {
    let set = card_set_for_game(players, true);
    assert!(set.definition("D091").is_some());
    let mut hands = vec![Vec::new(); players];
    hands[0].push("D091".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D091");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for _ in 0..100 {
        if game.public.round == 8 && game.public.active_player == 0 {
            break;
        }
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
            Space::TravelingPlayers,
        ]
        .into_iter()
        .find(|x| legal.contains(x))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (8, 0));
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D091".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [12]
    );
    advance(&mut game, 12);
    game
}

#[test]
fn empty_plow_candidates_do_not_spend_food_and_cpu_hides_its_choice() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        for owner in [0, 1] {
            let game = d091_r5_for_owner(players, 23, owner, owner == 0);
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut wrapper = session.export_save().unwrap();
            wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&wrapper).unwrap();
            let offer = session.view()["decision"].clone();
            if owner == 0 {
                assert_eq!(offer["type"], "d091_plow");
                assert_eq!(offer["cells"], json!([]));
                let before = session.export_save().unwrap();
                assert!(session
                    .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":2}))
                    .is_err());
                assert_eq!(session.export_save().unwrap(), before);
                session
                    .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":null}))
                    .unwrap();
            } else {
                assert_ne!(offer["type"], "d091_plow");
                session.advance_cpu().unwrap();
            }
            let saved = session.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            if owner == 0 {
                assert_eq!(result.public.players[owner].fields(), 0);
                assert_eq!(result.public.players[owner].supply.food, 0);
            } else {
                assert!(result.log.events.iter().any(|event| {
                    event.player == Some(owner)
                        && event.payload["PendingResolution"]["round_space"]["delivery"]["card_id"]
                            == "D091"
                }));
            }
            assert!(!result.public.players[owner]
                .round_space_deliveries
                .contains_key(&5));
            assert!(result.public.players[owner]
                .round_space_deliveries
                .contains_key(&8));
            assert!(result.public.players[owner]
                .round_space_deliveries
                .contains_key(&11));
        }
    }
}

#[test]
fn playing_d091_late_only_offers_r12_on_web() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = d091_first_play_r8(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "d091_plow");
        for cell in [None, Some(2)] {
            let mut retry = Session::new(game.config.clone()).unwrap();
            retry.import_save(&wrapper).unwrap();
            retry
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .unwrap();
            let saved = retry.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(result.public.round, 12);
            assert_eq!(
                result.public.players[0].fields(),
                usize::from(cell.is_some())
            );
            assert!(result.public.players[0].round_space_deliveries.is_empty());
        }
    }
}

fn d091_with_real_a019(players: usize, seed: u64) -> Game {
    let set = card_set_for_game(players, true);
    assert!(set.definition("D091").is_some());
    let mut hands = vec![Vec::new(); players];
    hands[0].push("D091".into());
    hands[0].push("A019".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D091" && card.id != "A019");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let fill = |g: &mut Game| {
        let legal = g.legal_spaces();
        let space = [
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Grove,
            Space::Copse,
            Space::Hollow,
        ]
        .into_iter()
        .find(|s| legal.contains(s))
        .unwrap();
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    while game.public.active_player != 0 {
        fill(&mut game);
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A019".into(),
        },
    })
    .unwrap();
    while game.public.round == 1 {
        fill(&mut game);
    }
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D091".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].round_space_deliveries[&6].len(), 2);
    advance(&mut game, 6);
    game
}

#[test]
fn a019_automatic_field_precedes_d091_owner_candidates() {
    use agricola_re_ai::model::Tile;
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = d091_with_real_a019(players, 23);
        let owner = &game.public.players[0];
        assert_eq!(owner.fields(), 0);
        let pending = game.pending().unwrap();
        let PendingKind::RoundSpace { round, entries } = &pending.kind else {
            panic!("expected A019 and D091 round-space choices")
        };
        assert_eq!(*round, 6);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].card_id, "A019");
        assert_eq!(entries[1].card_id, "D091");

        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let a019_offer = session.view()["decision"].clone();
        assert_eq!(a019_offer["type"], "a019_plow");
        let auto = a019_offer["cells"][0].as_u64().unwrap() as usize;
        session
            .resolve_decision(&json!({"decision_id":a019_offer["decision_id"],"a019_cell":auto}))
            .unwrap();
        let wrapper = session.export_save().unwrap();
        let after_a019 = Game::load_json(&wrapper["game"].to_string()).unwrap();
        let owner = &after_a019.public.players[0];
        assert_eq!(owner.fields(), 1);
        assert!(matches!(owner.farm[auto].tile, Tile::Field { .. }));
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "d091_plow");
        assert!(!offer["cells"].as_array().unwrap().contains(&json!(auto)));
        assert!(offer["cells"].as_array().unwrap().contains(&json!(2)));
        for cell in [None, Some(2)] {
            let mut reopened = Session::new(game.config.clone()).unwrap();
            reopened.import_save(&wrapper).unwrap();
            let before = reopened.export_save().unwrap();
            assert!(reopened
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":auto}))
                .is_err());
            assert_eq!(reopened.export_save().unwrap(), before);
            reopened
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .unwrap();
            let saved = reopened.export_save().unwrap();
            let replay = Game::load_json(&saved["game"].to_string()).unwrap();
            let player = &replay.public.players[0];
            assert_eq!(player.fields(), 1 + usize::from(cell.is_some()));
            assert!(matches!(player.farm[auto].tile, Tile::Field { .. }));
            assert_eq!(
                player.supply.food,
                owner.supply.food - u32::from(cell.is_some())
            );
            assert!(player.round_space_deliveries.contains_key(&9));
            assert!(player.round_space_deliveries.contains_key(&12));
        }
    }
}

#[test]
fn food_is_not_charged_when_a_legally_full_farm_has_no_plow_cell() {
    use agricola_re_ai::model::Tile;
    use agricola_re_ai::web::Session;
    use serde_json::json;

    let set = card_set_for_game(2, true);
    assert!(set.definition("D091").is_some());
    let mut hands = vec![vec!["D091".into()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut others = set
            .definitions
            .iter()
            .filter(|def| def.kind == kind && def.id != "D091");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                others
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                    .map(|def| def.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let cells = [1, 2, 3, 4, 6, 7, 8, 9, 14];
    while game.public.round < 10 || game.public.workers_placed != [1, 1] {
        let round = game.public.round;
        let seat = game.public.active_player;
        let first = game.public.workers_placed[seat] == 0;
        let (space, detail) = if seat == 1 {
            (
                if first {
                    Space::ClayPit
                } else {
                    Space::ReedBank
                },
                Detail::None,
            )
        } else {
            match (round, first) {
                (1, true) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D091".into(),
                    },
                ),
                (1, false) | (2..=9, true) => (
                    Space::Farmland,
                    Detail::Plow {
                        cell: cells[usize::from(round - 1)],
                    },
                ),
                (2 | 3, false) => (Space::Forest, Detail::None),
                (4, false) => (
                    Space::FarmExpansion,
                    Detail::Build {
                        rooms: vec![],
                        stables: vec![10, 11, 12, 13],
                    },
                ),
                _ => (Space::DayLaborer, Detail::None),
            }
        };
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    let human = &game.public.players[0];
    assert_eq!(human.fields(), 9);
    assert!(human
        .farm
        .iter()
        .all(|cell| cell.stable || !matches!(cell.tile, Tile::Empty)));
    assert!(human.supply.food >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    session
        .play(&json!({"space":"fishing","detail":"None"}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d091_plow");
    assert_eq!(offer["cells"], json!([]));
    let before = session.export_save().unwrap();
    assert!(session
        .resolve_decision(&json!({
            "decision_id":offer["decision_id"], "d091_cell":14
        }))
        .is_err());
    assert_eq!(session.export_save().unwrap(), before);
    session
        .resolve_decision(&json!({
            "decision_id":offer["decision_id"], "d091_cell":null
        }))
        .unwrap();
    let after = session.export_save().unwrap();
    let previous = Game::load_json(&before["game"].to_string()).unwrap();
    let result = Game::load_json(&after["game"].to_string()).unwrap();
    assert_eq!(result.public.round, 11);
    assert_eq!(
        result.public.players[0].supply,
        previous.public.players[0].supply
    );
    assert_eq!(
        result.public.players[0].farm,
        previous.public.players[0].farm
    );
    assert!(result.public.players[0].round_space_deliveries.is_empty());
    assert!(result.pending().is_none());
}

#[test]
fn standard_deals_offer_exactly_one_d091_to_any_eligible_seat() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        assert_eq!(
            set.definitions
                .iter()
                .filter(|card| card.id == "D091")
                .count(),
            1,
        );
        assert!(card_set_for_game(players, false)
            .definition("D091")
            .is_none());
        let mut seats = vec![false; players];
        for seed in 0..512 {
            let config = Config {
                players,
                seed,
                ..Config::default()
            };
            let game = Game::with_cards(config, set.clone()).unwrap();
            let mut appearances = 0;
            for (seat, hand) in game.cards.hands.iter().enumerate() {
                let count = hand.iter().filter(|id| *id == "D091").count();
                appearances += count;
                seats[seat] |= count > 0;
            }
            assert!(appearances <= 1);
        }
        assert!(
            seats.iter().all(|seen| *seen),
            "D091 not dealt to all {players} seats"
        );
    }
}

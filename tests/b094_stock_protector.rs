//! B094: funds the actual ordinary Fencing bill before offering one more person.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::web::Session;
use serde_json::json;

fn simple(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn fill(game: &mut Game) {
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::ReedBank,
        Space::ClayPit,
        Space::Hollow,
        Space::Copse,
        Space::Grove,
        Space::GrainSeeds,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .unwrap();
    game.apply(simple(space)).unwrap();
}

fn before_fencing(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    assert!(set.definition("B094").is_some());
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B094".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B094");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut game = (1..200)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed == vec![RoundCard::Fencing]).then_some(game)
        })
        .expect("R1 Fencing seed");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B094".into(),
        },
    })
    .unwrap();
    while game.public.active_player != 0 {
        fill(&mut game);
    }
    game.apply(simple(Space::Forest)).unwrap();
    while game.public.round == 1 {
        fill(&mut game);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.wood, 3);
    game
}

fn fencing(game: &Game) -> Action {
    let proposal = game
        .fence_hints()
        .proposals
        .into_iter()
        .find(|p| p.pastures.len() == 1 && p.pastures[0].len() == 1 && p.cost_wood == 4)
        .expect("three existing wood plus two before fencing buys a pasture");
    Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: proposal.pastures,
        },
    }
}

#[test]
fn before_payment_then_optional_consecutive_ordinary_worker() {
    for players in [2, 3, 4] {
        let original = before_fencing(players);
        let before = original.save_json().unwrap();
        assert!(original.legal_spaces().contains(&Space::Fencing));
        assert_eq!(original.fence_hints().available_wood, 5);
        assert_eq!(original.save_json().unwrap(), before);
        let mut game = original.clone();
        assert!(game
            .apply(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![0]]
                }
            })
            .is_err());
        assert_eq!(game.save_json().unwrap(), before);

        let action = fencing(&game);
        let Transition::Paused(offer) = game.apply_with_decisions(action).unwrap() else {
            panic!("the owner should be offered the remaining person");
        };
        assert!(
            matches!(offer.kind, PendingKind::Custom {ref source_card, ..} if source_card == "B094")
        );
        let saved = game.save_json().unwrap();
        for confirmed in [false, true] {
            let mut answer = Game::load_json(&saved).unwrap();
            answer
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"confirmed":confirmed}),
                })
                .unwrap();
            assert_eq!(answer.public.players[0].supply.wood, 1);
            assert_eq!(answer.public.active_player, if confirmed { 0 } else { 1 });
            assert_eq!(answer.public.workers_placed[0], 1);
            if confirmed {
                fill(&mut answer);
                assert_eq!(answer.public.active_player, 1);
                assert_eq!(answer.public.workers_placed[0], 2);
            }
            let bytes = answer.save_json().unwrap();
            assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
        }
    }
}

#[test]
fn no_other_person_means_wood_only() {
    let mut game = before_fencing(4);
    game.apply(simple(Space::ReedBank)).unwrap();
    while game.public.active_player != 0 {
        fill(&mut game);
    }
    assert!(matches!(
        game.apply_with_decisions(fencing(&game)).unwrap(),
        Transition::Completed
    ));
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.workers_placed[0], 2);
    assert_eq!(game.public.players[0].supply.wood, 1);
}

#[test]
fn b094_farm_redevelopment_fencing_gets_neither_wood_nor_followup() {
    let mut game = before_fencing(2);
    while game.public.round < 14 {
        game.start_round().unwrap();
    }
    assert_eq!(
        game.public.revealed.last(),
        Some(&RoundCard::FarmRedevelopment)
    );
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;
    let action = Action {
        space: Space::FarmRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![vec![2]],
        },
    };
    let before = game.save_json().unwrap();
    assert!(game.apply_with_decisions(action.clone()).is_err());
    assert_eq!(game.save_json().unwrap(), before);

    game.public.players[0].supply.wood = 4;
    assert!(matches!(
        game.apply_with_decisions(action).unwrap(),
        Transition::Completed
    ));
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.workers_placed[0], 1);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(game.public.players[0].pastures.len(), 1);
    assert_eq!(
        game.public.space_occupants.get(&Space::FarmRedevelopment),
        Some(&1)
    );
    game.validate().unwrap();
}

#[test]
fn web_offers_same_turn_and_rejects_stale_answer() {
    let game = before_fencing(3);
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    let action = fencing(&game);
    session
        .play(&json!({"space":action.space,"detail":action.detail}))
        .unwrap();
    let choice = session.view()["decision"].clone();
    assert_eq!(choice["type"], "b094_followup");
    let mut restored = Session::new(game.config.clone()).unwrap();
    restored
        .import_save(&session.export_save().unwrap())
        .unwrap();
    assert_eq!(restored.view()["decision"], choice);
    restored
        .resolve_decision(&json!({"decision_id":choice["decision_id"],"b094_continue":true}))
        .unwrap();
    let resolved = restored.export_save().unwrap();
    assert_eq!(
        Game::load_json(&resolved["game"].to_string())
            .unwrap()
            .public
            .active_player,
        0
    );
    assert!(restored
        .resolve_decision(&json!({"decision_id":choice["decision_id"],"b094_continue":true}))
        .is_err());
    assert_eq!(restored.export_save().unwrap(), resolved);
}

#[test]
fn fencing_with_two_other_effects_keeps_web_order_and_headless_replay() {
    let set = card_set_for_game(2, true);
    let cards = ["B094", "B056", "A068"];
    let mut hands = vec![
        cards
            .iter()
            .map(|card| (*card).to_owned())
            .collect::<Vec<_>>(),
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut candidates = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !cards.contains(&card.id.as_str()));
        let already = if kind == CardKind::Occupation { 1 } else { 2 };
        hands[0].extend(
            candidates
                .by_ref()
                .take(7 - already)
                .map(|card| card.id.clone()),
        );
        hands[1].extend(candidates.take(7).map(|card| card.id.clone()));
    }
    let mut game = (1..200)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed == vec![RoundCard::Fencing]).then_some(game)
        })
        .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B094".into(),
            },
        ),
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B056".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A068".into(),
            },
        ),
    ] {
        assert_eq!(game.public.active_player, 0);
        game.apply(Action { space, detail }).unwrap();
        while game.public.active_player != 0 {
            // Leave the owner's reserved Fishing action and Forest accumulation
            // untouched in this deterministic replay fixture.
            let legal = game.legal_spaces();
            let next = [
                Space::DayLaborer,
                Space::ReedBank,
                Space::ClayPit,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap();
            game.apply(simple(next)).unwrap();
        }
    }
    assert_eq!(game.public.round, 4);
    let action = fencing(&game);

    let mut headless = game.clone();
    headless.apply(action.clone()).unwrap();
    assert_eq!(headless.public.active_player, 1);
    assert_eq!(headless.public.players[0].supply.vegetable, 1);
    let headless_save = headless.save_json().unwrap();
    assert_eq!(
        Game::load_json(&headless_save)
            .unwrap()
            .save_json()
            .unwrap(),
        headless_save
    );

    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    session
        .play(&json!({"space":action.space, "detail":action.detail}))
        .unwrap();
    let first = session.view()["decision"].clone();
    assert_eq!(first["type"], "b094_trigger_order");
    assert_eq!(first["cards"], json!(["B056", "A068"]));

    for order in [[0, 1], [1, 0]] {
        let mut restored = Session::new(game.config.clone()).unwrap();
        restored
            .import_save(&session.export_save().unwrap())
            .unwrap();
        assert_eq!(restored.view()["decision"], first);
        restored
            .resolve_decision(&json!({"decision_id":first["decision_id"],"order":order}))
            .unwrap();
        let followup = restored.view()["decision"].clone();
        assert_eq!(followup["type"], "b094_followup");
        restored
            .resolve_decision(&json!({"decision_id":followup["decision_id"],"b094_continue":true}))
            .unwrap();
        let resolved = restored.export_save().unwrap();
        let loaded = Game::load_json(&resolved["game"].to_string()).unwrap();
        assert_eq!(loaded.public.active_player, 0);
        assert_eq!(loaded.public.players[0].supply.vegetable, 1);
    }
}

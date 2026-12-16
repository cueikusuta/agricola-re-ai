use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Improvement, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn action(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn collect(game: &mut Game, space: Space) {
    game.apply(action(space, Detail::None)).unwrap();
}

fn bake(amount: u32) -> Action {
    action(
        Space::GrainUtilization,
        Detail::Sow {
            bake: amount,
            plantings: vec![],
        },
    )
}

fn position(last: bool) -> Game {
    let set = card_set_for_game(2, true);
    let card = set.definition("A030").unwrap();
    assert_eq!(card.points, 0);
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("A030")
        .is_none());
    let occupations: Vec<_> = set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::Occupation)
        .map(|d| d.id.clone())
        .take(14)
        .collect();
    let minors: Vec<_> = std::iter::once("A030".to_owned())
        .chain(
            set.definitions
                .iter()
                .filter(|d| d.kind == CardKind::MinorImprovement && d.id != "A030")
                .map(|d| d.id.clone())
                .take(13),
        )
        .collect();
    let hands: Vec<Vec<String>> = (0..2)
        .map(|seat| {
            (seat * 7..seat * 7 + 7)
                .flat_map(|i| [occupations[i].clone(), minors[i].clone()])
                .collect()
        })
        .collect();
    let mut game = (0..128)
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
            let first: Vec<_> = game
                .public
                .revealed
                .iter()
                .chain(game.hidden_round_deck.iter().rev())
                .take(3)
                .copied()
                .collect();
            (first[..2].contains(&RoundCard::MajorImprovement)
                && first.contains(&RoundCard::GrainUtilization))
            .then_some(game)
        })
        .expect("deterministic round deck");
    game.apply(action(
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A030".into(),
        },
    ))
    .unwrap();
    collect(&mut game, Space::Fishing);
    collect(&mut game, Space::GrainSeeds);
    collect(&mut game, Space::Forest);
    collect(&mut game, Space::ClayPit);
    collect(&mut game, Space::Fishing);
    game.apply(action(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    ))
    .unwrap();
    collect(&mut game, Space::Forest);
    collect(&mut game, Space::GrainSeeds);
    collect(
        &mut game,
        if last {
            Space::MeetingPlace
        } else {
            Space::Fishing
        },
    );
    if last {
        collect(&mut game, Space::DayLaborer);
        collect(&mut game, Space::Forest);
        collect(&mut game, Space::Fishing);
        collect(&mut game, Space::DayLaborer);
        collect(&mut game, Space::Forest);
        assert!(game.will_harvest_after_work());
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.grain, 2);
    game
}

fn assert_restores(game: &Game) {
    let raw = game.save_json().unwrap();
    assert_eq!(Game::load_json(&raw).unwrap().save_json().unwrap(), raw);
}

#[test]
fn a030_bakes_then_offers_the_printed_exchange_once() {
    let original = position(false);
    let raw = original.save_json().unwrap();
    let mut paused = original.clone();
    let before = paused.public.players[0].supply.food;
    let Transition::Paused(p) = paused.apply_with_decisions(bake(1)).unwrap() else {
        panic!("missing A030 choice")
    };
    assert!(
        matches!(&p.kind, PendingKind::AfterBakeBreadOptionalExchange { source_card, .. } if source_card == "A030")
    );
    assert_eq!(paused.public.players[0].bonus_points, 0);
    assert_eq!(paused.public.players[0].supply.food, before + 2);
    assert_restores(&paused);
    for confirmed in [true, false] {
        let mut game = paused.clone();
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed
            })
            .unwrap(),
            Transition::Completed
        ));
        assert_eq!(
            game.public.players[0].bonus_points,
            if confirmed { 1 } else { 0 }
        );
        assert_eq!(
            game.public.players[0].supply.grain,
            if confirmed { 0 } else { 1 }
        );
        assert_eq!(
            game.public.players[0].supply.food,
            before + if confirmed { 4 } else { 2 }
        );
        assert_eq!(game.public.players[1], original.public.players[1]);
        assert_restores(&game);
    }
    assert_eq!(raw, original.save_json().unwrap());
    let mut exhausted = original.clone();
    assert!(matches!(
        exhausted.apply_with_decisions(bake(2)).unwrap(),
        Transition::Completed
    ));
    assert_eq!(exhausted.public.players[0].bonus_points, 0);
    let mut invalid = original;
    assert!(invalid.apply_with_decisions(bake(3)).is_err());
    assert_eq!(invalid.save_json().unwrap(), raw);
}

#[test]
fn a030_final_worker_pauses_before_harvest_and_reloads() {
    let initial = position(true);
    for confirmed in [true, false] {
        let mut game = initial.clone();
        assert!(matches!(
            game.apply_with_decisions(bake(1)).unwrap(),
            Transition::Paused(_)
        ));
        assert_eq!(game.public.round, 4);
        assert_restores(&game);
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed
            })
            .unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.round, 5);
        assert_eq!(
            game.public.players[0].bonus_points,
            if confirmed { 1 } else { 0 }
        );
        assert_restores(&game);
    }
}

#[test]
fn a030_web_owner_can_cancel_and_feed_after_the_real_choice() {
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};

    for last in [false, true] {
        let game = position(last);
        let save = json!({
            "format": "agricola-web-save", "schema_version": 1,
            "session": {"mcts": false, "budget": 1},
            "game": serde_json::from_str::<Value>(&game.save_json().unwrap()).unwrap(),
        });
        for paid in [false, true] {
            let mut web = Session::new(game.config.clone()).unwrap();
            web.import_save(&save).unwrap();
            let original = web.export_save().unwrap();
            let action = serde_json::to_value(bake(1)).unwrap();
            web.play(&action).unwrap();
            let first = web.view()["decision"]["decision_id"].as_u64().unwrap();
            assert_eq!(web.view()["decision"]["type"], "baking_sheet");
            assert!(web.export_save().is_err());
            assert!(web
                .resolve_decision(&json!({"decision_id":first,"cancel":true,"confirmed":true}))
                .is_err());
            web.resolve_decision(&json!({"decision_id":first,"cancel":true}))
                .unwrap();
            assert_eq!(web.export_save().unwrap(), original);
            web.play(&action).unwrap();
            let id = web.view()["decision"]["decision_id"].as_u64().unwrap();
            assert_ne!(id, first);
            assert!(web
                .resolve_decision(&json!({"decision_id":first,"confirmed":true}))
                .is_err());
            web.resolve_decision(&json!({"decision_id":id,"confirmed":paid}))
                .unwrap();
            if last {
                assert_eq!(web.view()["harvest"]["phase"], "feeding");
                web.harvest(&json!({"feeding": agricola_re_ai::harvest::FeedingPlan::default()}))
                    .unwrap();
                assert_eq!(web.view()["harvest"]["phase"], "breeding");
                web.harvest(&json!({"breeding": agricola_re_ai::breeding::BreedingPlan::simple(&game.public.players[0])})).unwrap();
            }
            let result = web.export_save().unwrap();
            let replayed = Game::load_json(&result["game"].to_string()).unwrap();
            assert_eq!(replayed.public.players[0].bonus_points, i32::from(paid));
            assert!(web
                .resolve_decision(&json!({"decision_id":id,"confirmed":paid}))
                .is_err());
        }
    }
}

#[test]
fn a030_requires_no_grain_crop_but_allows_empty_and_vegetable_fields() {
    use agricola_re_ai::cards::can_play;
    use agricola_re_ai::model::{Crop, Player, Tile};

    let set = card_set_for_game(2, true);
    let card = set.definition("A030").unwrap();
    let mut player = Player::new(0, 0);
    for (crop, allowed) in [
        (None, true),
        (Some(Crop::Vegetable), true),
        (Some(Crop::Grain), false),
    ] {
        player.farm[10].tile = Tile::Field {
            crop,
            remaining: u8::from(crop.is_some()),
        };
        assert_eq!(can_play(&set, card, &player, 1, 0), allowed);
    }
}

#[test]
fn a030_granted_bake_that_uses_all_grain_has_no_exchange() {
    let mut game = position(false);
    // Synthetic card ownership; the worker, grant and bake are real actions.
    game.public.players[0].played_cards.push("C026".into());
    let before = game.public.players[0].supply.food;
    let Transition::Paused(offer) = game
        .apply_with_decisions(action(Space::Farmland, Detail::Plow { cell: 10 }))
        .unwrap()
    else {
        panic!("missing C026 grant")
    };
    assert!(matches!(offer.kind, PendingKind::BakeBread { .. }));
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
            .unwrap(),
        Transition::Completed
    ));
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, before + 4);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert!(game.public.used.contains(&Space::Farmland));
}

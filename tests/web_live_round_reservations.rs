//! Drive Web final worker and harvest requests before, not after, the boundary.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{
    Config, Game, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
};
use agricola_re_ai::pending::PendingKind;
use agricola_re_ai::web::Session;
use serde_json::json;

fn before_last_worker(owner: usize, due: u8, mixed: bool) -> (Game, Space) {
    let mut cards = card_set_for_game(2, true);
    assert!(cards.definition("D091").is_none());
    cards.definitions.push(CardDefinition {
        id: "D091".into(),
        kind: CardKind::Occupation,
        points: 0,
        cost: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![4, 7, 10]),
            payloads: vec![RoundSpacePayload::FieldTile],
            action: Some(RoundSpaceAction::Plow { food_cost: 1 }),
            from_supply: false,
        }],
    });
    if mixed {
        assert!(cards.definition("E028").is_none());
        cards.definitions.push(CardDefinition {
            id: "E028".into(),
            kind: CardKind::Occupation,
            points: 0,
            cost: vec![],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![9]),
                payloads: vec![RoundSpacePayload::Marker],
                action: Some(RoundSpaceAction::ChooseAction {
                    options: vec![RoundSpaceGrantedAction::FreeOccupation],
                }),
                from_supply: false,
            }],
        });
    }
    let mut hands = vec![Vec::<String>::new(); 2];
    hands[owner].push("D091".into());
    if mixed {
        hands[1].push("E028".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = cards
            .definitions
            .iter()
            .filter(|def| def.kind == kind && !["D091", "E028"].contains(&def.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                deck.by_ref()
                    .take(
                        7 - usize::from(
                            (seat == owner || (mixed && seat == 1)) && kind == CardKind::Occupation,
                        ),
                    )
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
        cards,
        hands,
        usize::from(!mixed),
    )
    .unwrap();
    let mut installed = false;
    loop {
        let legal = game.legal_spaces();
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
        .unwrap();
        if game.public.round + 1 == due
            && game.public.workers_placed.iter().sum::<u8>() == if mixed { 2 } else { 3 }
        {
            assert_eq!(game.public.active_player, 0);
            assert!(installed);
            assert!(game.pending().is_none());
            return (game, space);
        }
        if mixed
            && game.public.round == 2
            && game.public.active_player == 1
            && !game.public.players[1]
                .played_cards
                .iter()
                .any(|id| id == "E028")
        {
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E028".into(),
                },
            })
            .unwrap();
        } else if !installed && game.public.active_player == owner {
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "D091".into(),
                },
            })
            .unwrap();
            installed = true;
        } else {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
}

#[test]
fn live_web_crosses_harvest_and_normal_boundaries_with_human_or_cpu_reservation() {
    for due in [5, 11] {
        for owner in [0, 1] {
            let (game, space) = before_last_worker(owner, due, false);
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut wrapper = session.export_save().unwrap();
            wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&wrapper).unwrap();
            // Only the before-work state is imported. The next-round pending
            // must originate directly in Session, not in the saved fixture.
            session
                .play(&json!({"space":space,"detail":"None"}))
                .unwrap();
            if due == 5 {
                assert_eq!(session.view()["harvest"]["phase"], "feeding");
                session
                    .harvest(&json!({"feeding":FeedingPlan::default()}))
                    .unwrap();
                assert_eq!(session.view()["harvest"]["phase"], "breeding");
                session.harvest(&json!({"breeding":{"births":[]}})).unwrap();
            }
            let after = session.export_save().unwrap();
            let result = Game::load_json(&after["game"].to_string()).unwrap();
            assert_eq!(result.public.round, due);
            if owner == 0 {
                let pending = result
                    .pending()
                    .expect("human's round-space choice must not be auto-declined");
                assert_eq!(pending.player, 0);
                let PendingKind::RoundSpace { round, entries } = &pending.kind else {
                    panic!("expected round-space choice");
                };
                assert_eq!(*round, due);
                assert_eq!(entries[0].card_id, "D091");
                assert!(result.public.players[0]
                    .round_space_deliveries
                    .contains_key(&due));
                let offer = session.view()["decision"].clone();
                assert_eq!(offer["type"], "d091_plow");
                let mut decline = session.clone();
                decline
                    .resolve_decision(&json!({
                        "decision_id": offer["decision_id"],
                        "d091_cell": null,
                    }))
                    .unwrap();
                let declined_save = decline.export_save().unwrap();
                let declined = Game::load_json(&declined_save["game"].to_string()).unwrap();
                assert!(declined.pending().is_none());
                assert_eq!(
                    declined.public.players[0].supply.food,
                    result.public.players[0].supply.food
                );
                assert!(!declined.public.players[0]
                    .round_space_deliveries
                    .contains_key(&due));
                if due == 11 {
                    assert!(!offer["cells"].as_array().unwrap().is_empty());
                }
                if let Some(cell) = offer["cells"].as_array().and_then(|cells| cells.first()) {
                    session
                        .resolve_decision(&json!({
                            "decision_id": offer["decision_id"],
                            "d091_cell": cell,
                        }))
                        .unwrap();
                    let paid_save = session.export_save().unwrap();
                    let paid = Game::load_json(&paid_save["game"].to_string()).unwrap();
                    assert!(paid.pending().is_none());
                    assert_eq!(
                        paid.public.players[0].supply.food + 1,
                        result.public.players[0].supply.food
                    );
                    assert_eq!(
                        paid.public.players[0].fields(),
                        result.public.players[0].fields() + 1
                    );
                }
            } else {
                assert!(result.pending().is_none());
                assert_eq!(result.public.active_player, 0);
                assert!(!result.public.players[1]
                    .round_space_deliveries
                    .contains_key(&due));
                assert!(result
                    .log
                    .events
                    .iter()
                    .any(|event| event.player == Some(owner)
                        && event.payload["PendingResolution"]["round_space"]["round"] == due
                        && event.payload["PendingResolution"]["round_space"]["delivery"]
                            ["card_id"]
                            == "D091"));
            }
        }
    }
}

#[test]
fn human_d091_answer_resumes_later_cpu_reservation_without_a_reload() {
    let (game, space) = before_last_worker(0, 11, true);
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    session
        .play(&json!({"space":space,"detail":"None"}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d091_plow");
    session
        .resolve_decision(&json!({
            "decision_id": offer["decision_id"],
            "d091_cell": null,
        }))
        .unwrap();
    let after = session.export_save().unwrap();
    let result = Game::load_json(&after["game"].to_string()).unwrap();
    assert_eq!(result.public.round, 11);
    assert_eq!(result.public.active_player, 0);
    assert!(result.pending().is_none());
    let answers: Vec<_> = result
        .log
        .events
        .iter()
        .filter(|event| event.payload["PendingResolution"]["round_space"]["round"] == 11)
        .map(|event| {
            (
                event.player,
                event.payload["PendingResolution"]["round_space"]["delivery"]["card_id"]
                    .as_str()
                    .unwrap(),
            )
        })
        .collect();
    assert_eq!(answers, [(Some(0), "D091"), (Some(1), "E028")]);
}

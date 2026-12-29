use super::replay::assert_session_replay;
use super::*;

fn e106_web_game() -> Game {
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};

    let actual = card_set_for_game(2, true)
        .definition("E106")
        .unwrap()
        .clone();
    let mut definitions = vec![actual];
    let mut hands = vec![vec!["E106".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let num = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..num {
                let id = format!("E106_WEB_{kind:?}_{seat}_{index}");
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
            seed: 106,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn e106_web_offer_sells_building_resources_through_the_decision_endpoint() {
    use crate::engine::{Action, Detail};
    use crate::model::Good;
    use crate::pending::Transition;

    let mut game = e106_web_game();
    game.public.active_player = 0;
    game.public.players[0].supply.set(Good::Wood, 2);
    game.public.players[0].supply.set(Good::Clay, 1);
    game.public.players[0].supply.set(Good::Stone, 1);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E106".into(),
            },
        })
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "e106_emergency_seller");
    assert_eq!(decision["family_cap"], 2);
    assert_eq!(
        decision["available"],
        json!([
            {"good": "wood", "count": 2, "food_each": 2},
            {"good": "clay", "count": 1, "food_each": 2},
            {"good": "stone", "count": 1, "food_each": 3}
        ])
    );
    let id = decision["decision_id"].as_u64().unwrap();

    // Over the family cap, a stale decision id, and goods not in stock are refused.
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "sell": {"wood": 2, "clay": 1}}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "sell": {"wood": 1}}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "sell": {"reed": 1}}))
        .is_err());
    assert_eq!(session.game.pending().unwrap().player, 0);

    session
        .resolve_decision(&json!({"decision_id": id, "sell": {"wood": 1, "stone": 1}}))
        .unwrap();
    let player = &session.game.public.players[0];
    assert_eq!(player.supply.get(Good::Wood), 1);
    assert_eq!(player.supply.get(Good::Stone), 0);
    assert_eq!(player.supply.get(Good::Food), food_before + 5);
    assert!(!session.game.has_pending());
}

#[test]
fn e106_web_decline_keeps_stock_and_closes_the_offer() {
    use crate::engine::{Action, Detail};
    use crate::model::Good;

    let mut game = e106_web_game();
    game.public.active_player = 0;
    game.public.players[0].supply.set(Good::Wood, 2);
    let food_before = game.public.players[0].supply.get(Good::Food);
    game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E106".into(),
        },
    })
    .unwrap();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": id, "sell": {}}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.get(Good::Wood), 2);
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        food_before
    );
    assert!(!session.game.has_pending());
}

fn e106_true_game(start: usize) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["E106".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E106");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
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
            seed: 106,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        start,
    )
    .unwrap()
}

fn e106_assert_offer_and_invalid(session: &mut Session) -> u64 {
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "e106_emergency_seller");
    assert_eq!(offer["family_cap"], 2);
    let id = offer["decision_id"].as_u64().unwrap();
    let before = session.game.save_json().unwrap();
    for input in [
        json!({"decision_id":id+1,"sell":{"wood":1}}),
        json!({"decision_id":id,"sell":{"wood":3}}),
        json!({"decision_id":id,"sell":{"invalid":0}}),
        json!({"decision_id":id,"sell":{"wood":1},"forged":true}),
        json!({"decision_id":id,"sell":null}),
    ] {
        assert!(session.resolve_decision(&input).is_err());
        assert_eq!(session.game.save_json().unwrap(), before);
        assert_eq!(session.view()["decision"], offer);
    }
    id
}

#[test]
fn e106_actual_web_normal_work_owner_accept_decline_replay() {
    let mut game = e106_true_game(0);
    super::a129_use_space(&mut game, 0, Space::Forest, Detail::None);
    super::a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    let before = game.public.players[0].supply.clone();
    assert!(before.wood >= 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(
            &json!({"space":Space::Lessons,"detail":Detail::PlayOccupation{card_id:"E106".into()}}),
        )
        .unwrap();
    let id = e106_assert_offer_and_invalid(&mut session);
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"]["type"], "e106_emergency_seller");
    assert_eq!(
        restored.view()["decision"]["available"],
        session.view()["decision"]["available"]
    );
    for take in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"sell":{"wood":u32::from(take)}}))
            .unwrap();
        assert_eq!(
            branch.game.public.players[0].supply.wood,
            before.wood - u32::from(take)
        );
        assert_eq!(
            branch.game.public.players[0].supply.food,
            before.food + 2 * u32::from(take)
        );
        assert_session_replay(&mut branch);
    }
}

#[test]
fn e106_actual_web_last_r4_worker_sells_before_manual_feeding() {
    let mut game = e106_true_game(1);
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        super::a129_use_space(&mut game, 1, Space::ClayPit, Detail::None);
        super::a129_use_space(&mut game, 0, Space::Forest, Detail::None);
        super::a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
        if round != 4 {
            super::a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        }
    }
    assert!(game.will_harvest_after_work());
    let before = game.public.players[0].supply.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(
            &json!({"space":Space::Lessons,"detail":Detail::PlayOccupation{card_id:"E106".into()}}),
        )
        .unwrap();
    let id = e106_assert_offer_and_invalid(&mut session);
    for take in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"sell":{"wood":2*u32::from(take)}}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow sale");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            preview.players[0].supply.wood,
            before.wood - 2 * u32::from(take)
        );
        assert_eq!(
            preview.players[0].supply.food,
            before.food + 4 * u32::from(take)
        );
        assert!(preview.players[0]
            .played_cards
            .iter()
            .any(|card| card == "E106"));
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
        assert_session_replay(&mut branch);
    }
}

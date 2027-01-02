use super::*;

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

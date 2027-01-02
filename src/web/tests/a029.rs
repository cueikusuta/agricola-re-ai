use super::*;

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
            points + if accept { 1 } else { 0 }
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

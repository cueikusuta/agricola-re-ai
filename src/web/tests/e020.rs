use super::*;

#[test]
fn e020_last_seed_space_reaches_genuine_web_returning_home_without_c098() {
    use crate::cards::{card_set_for_game, CardKind};

    let mut set = card_set_for_game(2, true);
    // Neither C098 nor the independent D130 probe may hide the E020 gate.
    set.definitions
        .retain(|card| card.id != "C098" && card.id != "D130");
    let mut hands = vec![vec!["E020".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E020")
            .map(|card| card.id.clone());
        let reserved = usize::from(kind == CardKind::MinorImprovement);
        hands[0].extend(pool.by_ref().take(7 - reserved));
        hands[1].extend(pool.take(7));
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
    for round in 1..=8 {
        let (first, second, second_detail, last) = if round == 1 {
            (
                Space::Forest,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E020".into(),
                },
                Space::ReedBank,
            )
        } else {
            (
                Space::DayLaborer,
                Space::ClayPit,
                Detail::None,
                if round == 8 {
                    Space::MeetingPlace
                } else {
                    Space::Forest
                },
            )
        };
        for (space, detail) in [
            (first, Detail::None),
            (Space::Fishing, Detail::None),
            (second, second_detail),
            (last, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
    }
    assert_eq!(game.public.round, 9);
    assert_eq!(game.public.active_player, 1);
    for space in [Space::Forest, Space::GrainSeeds, Space::Fishing] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    assert!(crate::returning_home::free_farmland_effects(&game).is_empty());
    assert!(crate::returning_home::may_open_pre_harvest_offer(&game));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(!session.has_cube_cutter_rule());
    session
        .queue_or_apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "steam_plow");
    assert!(session.game.pending().is_some_and(|pending| {
        crate::returning_home::is_paid_farmland_offer(pending)
            && pending.player == 0
            && matches!(&pending.kind,PendingKind::Custom {source_card,..} if source_card == "E020")
    }));
    let id = offer["decision_id"].as_u64().unwrap();
    let wood = session.game.public.players[0].supply.wood;
    let saved = session.export_save().unwrap();
    for cells in [Value::Null, json!([4])] {
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        restored
            .resolve_decision(&json!({"decision_id":id,"steam_plow":cells}))
            .unwrap();
        assert_eq!(restored.game.public.players[0].supply.wood, wood);
        assert_eq!(
            restored.game.public.players[0].farm_fields(),
            usize::from(!cells.is_null())
        );
        assert_eq!(restored.view()["harvest"]["phase"], "feeding");
        restored
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let breeding = BreedingPlan::simple(&restored.game.public.players[0]);
        restored.harvest(&json!({"breeding":breeding})).unwrap();
        assert_eq!(restored.game.public.round, 10);
        assert_eq!(
            Game::load_json(&restored.game.save_json().unwrap())
                .unwrap()
                .public,
            restored.game.public
        );
    }
}

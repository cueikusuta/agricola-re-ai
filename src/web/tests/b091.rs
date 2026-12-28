use super::*;

#[test]
fn last_human_b091_c080_purchase_keeps_manual_feeding_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(2, true);
    let named = ["B091", "C080"];
    set.definitions
        .sort_by_key(|card| !named.contains(&card.id.as_str()));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3600,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C080".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    let plow = session.view()["decision"].clone();
    assert_eq!(plow["type"], "farmland_plow");
    assert_eq!(plow["source_card"], "B091");
    let mut no_field = session.clone();
    no_field
        .resolve_decision(&json!({"decision_id":plow["decision_id"],"cell":null}))
        .unwrap();
    assert!(matches!(
        &no_field.pending,
        Some(PendingHarvest::Feeding(_))
    ));
    let cell = plow["valid_sites"].as_array().unwrap()[0].clone();
    session
        .resolve_decision(&json!({"decision_id":plow["decision_id"],"cell":cell}))
        .unwrap();
    let choice = session.view()["decision"].clone();
    assert_eq!(choice["type"], "c080_purchase");
    assert_eq!(choice["source_card"], "C080");
    assert_ne!(choice["decision_id"], plow["decision_id"]);
    assert!(session
        .resolve_decision(&json!({"decision_id":plow["decision_id"],"option_index":0}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":choice["decision_id"],"option_index":999}))
        .is_err());
    assert_eq!(session.game.public, before);
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":choice["decision_id"],
                "option_index":if accepted {json!(0)} else {Value::Null}
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("C080 answer precedes manual feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(branch.game.public, before);
        assert_eq!(projected.workers_placed, vec![2, 2]);
        assert_eq!(
            projected.players[0].farm_fields(),
            before.players[0].farm_fields() + 1
        );
        assert_eq!(
            projected.players[0].supply.stone,
            before.players[0].supply.stone + u32::from(accepted)
        );
        assert_eq!(
            projected.players[0].supply.food,
            before.players[0].supply.food + 2 - u32::from(accepted)
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("C080 answer preserves breeding");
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

use super::*;

// D159 owner entry and genuine buyer queue are live ordinary Web decisions,
// not a direct resource exchange or a staged work placement.
#[test]
fn d159_ordinary_web_reed_sale_owner_choice_and_logged_cpu_responses() {
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(4, true);
    set.definitions.sort_by_key(|card| card.id != "D159");
    let mut hands = vec![Vec::new(); 4];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 159,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ReedBank, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "D159".into(),
            },
        ),
        (Space::DayLaborer, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Copse, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.players[1].supply.food >= 2);
    let before = game.public.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let action = session.view()["free_action_hints"]["d159_sale"].clone();
    assert!(!action.is_null());
    assert_eq!(
        session
            .preview_action(&json!({"kind":"free","action":action}))
            .unwrap()["legal"],
        true
    );
    assert_eq!(session.game.public, before);
    session.free(&json!({"action":action})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d159_sale");
    assert_eq!(offer["phase"], "offer_reed");
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"d159_sale":{"action":"offer_reed"}}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"d159_sale":{"action":"offer_reed","buyer":1}}))
        .is_err());
    assert_eq!(session.game.public, before);
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch.resolve_decision(&json!({"decision_id":id,"d159_sale":{"action":if accepted {"offer_reed"}else{"decline"}}})).unwrap();
        assert!(!branch.game.has_pending());
        assert_eq!(branch.game.public.active_player, 0);
        assert_eq!(branch.game.public.workers_placed, before.workers_placed);
        let owner = &branch.game.public.players[0];
        assert_eq!(
            owner.supply.reed,
            before.players[0].supply.reed - u32::from(accepted)
        );
        assert_eq!(
            owner.supply.food,
            before.players[0].supply.food + 3 * u32::from(accepted)
        );
        assert_eq!(branch.game.public.players[1..], before.players[1..]);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

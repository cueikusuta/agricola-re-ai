use super::*;

/// The Web's single human seat must not resolve a choice owned by a CPU seat.
/// The pending decision itself is produced by the engine's normal pause path;
/// the browser scenario separately covers C056's ordinary human deal and play.
#[test]
fn c056_web_rejects_another_seats_pending_choice() {
    let mut definitions = crate::cards::verified_basic_card_set(2)
        .unwrap()
        .definitions;
    definitions.extend(
        crate::cards::verified_band_c_cards()
            .into_iter()
            .filter(|card| card.id == "C056"),
    );
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 202,
            additional_action_space_enabled: false,
        },
        crate::cards::CardSet { definitions },
    )
    .unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C056");
    }
    game.cards.undealt.retain(|id| id != "C056");
    game.public.players[1].played_cards.push("C056".into());
    game.public.players[1].supply.clay = 1;
    game.public.players[1].supply.wood = 2;
    game.public.active_player = 1;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![1],
            },
        })
        .unwrap();
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    let pending = game.pending().expect("C056 must pause before payment");
    assert_eq!(pending.player, 1);
    let id = pending.id;

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.save_json().unwrap();
    let error = session
        .resolve_decision(&json!({"decision_id": id, "use_clay": true}))
        .unwrap_err();
    assert!(
        error.contains("human player"),
        "the rejection must be the owner guard, got: {error}"
    );
    assert_eq!(session.game.save_json().unwrap(), before);
    assert_eq!(session.game.pending().unwrap().player, 1);
}

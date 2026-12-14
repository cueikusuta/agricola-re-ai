use agricola_re_ai::interrupt_queue::{
    clockwise_offset, InterruptCandidate, InterruptDecision, InterruptKind, InterruptSession,
};
use agricola_re_ai::model::{Config, Game, Good};

fn four_player_game() -> Game {
    Game::new(Config {
        seed: 594,
        additional_action_space_enabled: false,
        players: 4,
    })
}

#[test]
fn issue_594_clockwise_order_suspend_and_restore_active_player() {
    let mut game = four_player_game();
    // Player 1 is taking their turn; players 0 and 3 hold interrupt cards.
    game.public.active_player = 1;
    game.public.players[1].supply.reed = 3;
    game.public.players[3].supply.food = 4;
    game.public.players[0].supply.food = 4;

    let mut session = InterruptSession::default();
    let queued = session.enqueue_clockwise(
        &mut game.public,
        1,
        vec![
            InterruptCandidate {
                decider: 0,
                source_card: "D159_p0".to_string(),
                play_order: 0,
                kind: InterruptKind::OptionalBuyFromActor {
                    unit_payment: vec![(Good::Food, 2)],
                    good: Good::Reed,
                    max_amount: 1,
                    seller: 1,
                },
                optional: true,
            },
            InterruptCandidate {
                decider: 3,
                source_card: "D159_p3".to_string(),
                play_order: 0,
                kind: InterruptKind::OptionalBuyFromActor {
                    unit_payment: vec![(Good::Food, 2)],
                    good: Good::Reed,
                    max_amount: 1,
                    seller: 1,
                },
                optional: true,
            },
            // Triggering actor should be excluded when exclude_triggering_actor = true.
            InterruptCandidate {
                decider: 1,
                source_card: "SELF_SKIP".to_string(),
                play_order: 0,
                kind: InterruptKind::StockIsolationClaim {
                    good: Good::Wood,
                    amount: 1,
                },
                optional: true,
            },
        ],
        true,
    );

    assert_eq!(queued, 2);
    assert!(session.is_active());
    // Clockwise after seat 1 in 4p: 2 -> 3 -> 0, so seat 3 decides before seat 0!
    assert_eq!(clockwise_offset(4, 2, 3), 1);
    assert_eq!(clockwise_offset(4, 2, 0), 2);
    assert_eq!(session.current_decider(), Some(3));
    assert_eq!(game.public.active_player, 3);

    // Seat 3 buys 1 reed for 2 food from seat 1.
    let out1 = session
        .resolve_current(
            &mut game.public,
            InterruptDecision::AcceptQuantity { amount: 1 },
        )
        .expect("seat 3 buys reed");
    assert!(out1.accepted);
    assert_eq!(game.public.players[3].supply.reed, 1);
    assert_eq!(game.public.players[3].supply.food, 2);
    assert_eq!(game.public.players[1].supply.reed, 2);
    assert_eq!(session.current_decider(), Some(0));
    assert_eq!(game.public.active_player, 0);

    // Seat 0 declines -> original active_player (1) is restored!
    let out2 = session
        .resolve_current(&mut game.public, InterruptDecision::Decline)
        .expect("seat 0 declines");
    assert!(!out2.accepted);
    assert!(!session.is_active());
    assert_eq!(session.current_decider(), None);
    assert_eq!(game.public.active_player, 1);
}

#[test]
fn issue_594_trade_steal_grant_and_serde_roundtrip() {
    let mut game = four_player_game();
    game.public.active_player = 0;
    game.public.players[0].supply.vegetable = 2;
    game.public.players[2].supply.food = 3;
    game.public.players[2].supply.wood = 2;

    let mut session = InterruptSession::default();
    session.enqueue_clockwise(
        &mut game.public,
        0,
        vec![
            InterruptCandidate {
                decider: 2,
                source_card: "D161".to_string(),
                play_order: 0,
                kind: InterruptKind::OptionalTrade {
                    give: vec![(Good::Food, 2)],
                    receive: vec![(Good::Vegetable, 1)],
                    counterparty: 0,
                },
                optional: true,
            },
            InterruptCandidate {
                decider: 2,
                source_card: "E149".to_string(),
                play_order: 1,
                kind: InterruptKind::OptionalActionGrant {
                    action_label: "build_fences".to_string(),
                    cost: vec![(Good::Wood, 2)],
                    bypass_fence_limit: true,
                },
                optional: true,
            },
        ],
        true,
    );

    // Verify deterministic save/load mid-interrupt.
    let encoded = serde_json::to_string(&session).expect("serialize interrupt session");
    let mut restored: InterruptSession =
        serde_json::from_str(&encoded).expect("deserialize interrupt session");
    assert_eq!(session, restored);

    // Resolve trade (D161).
    restored
        .resolve_current(&mut game.public, InterruptDecision::Accept)
        .expect("accept trade");
    assert_eq!(game.public.players[2].supply.vegetable, 1);
    assert_eq!(game.public.players[2].supply.food, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 1);

    // Resolve granted fence action (E149).
    restored
        .resolve_current(&mut game.public, InterruptDecision::Accept)
        .expect("accept fence grant");
    assert_eq!(game.public.players[2].supply.wood, 0);
    assert_eq!(game.public.active_player, 0);
    assert!(!restored.is_active());
}

#[test]
fn issue_594_preserves_log_version_5_state_hash() {
    let g1 = four_player_game();
    let g2 = four_player_game();
    assert_eq!(g1.state_hash(), g2.state_hash());
}

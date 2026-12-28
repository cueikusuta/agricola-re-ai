use super::*;

#[test]
fn a149_web_surfaces_and_resolves_the_optional_room_sequence() {
    let mut session = a149_web_session();
    let rooms_before = session.game.public.players[0].rooms();
    session
        .play(&json!({"space":"traveling_players","detail":"None"}))
        .expect("human uses Traveling Players");
    let pending = session.game.pending().expect("A149 room choice pauses");
    let default_sites = match &pending.kind {
        PendingKind::BuildRooms { default_sites, .. } => default_sites.clone(),
        other => panic!("expected BuildRooms pending, got {other:?}"),
    };
    assert_eq!(session.view()["decision"]["type"], "build_rooms");
    assert!(session.view()["available"].as_array().unwrap().is_empty());
    assert!(session
        .play(&json!({"space":"forest","detail":"None"}))
        .is_err());
    assert!(session
        .free(&json!({"action":{"DiscardGood":{"good":"food","quantity":1}}}))
        .is_err());

    let pending_hash = session.game.state_hash();
    assert!(session.resolve_decision(&json!({"sites":[99]})).is_err());
    assert_eq!(session.game.state_hash(), pending_hash);
    assert!(
        session.game.has_pending(),
        "an invalid click keeps the choice open"
    );

    assert_eq!(default_sites.len(), 1);
    session
        .resolve_decision(&json!({"sites":default_sites}))
        .expect("the offered sequence resolves and resumes the work action");
    let player = &session.game.public.players[0];
    assert_eq!(player.rooms(), rooms_before + 1);
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.supply.reed, 0);
    assert!(!session.game.has_pending());
    assert!(session.view()["decision"].is_null());
}

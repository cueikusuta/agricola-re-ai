use super::{Game, Session};

pub(super) fn assert_session_replay(session: &mut Session) {
    let before = session.game.public.clone();
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.game.public, before);
    let replay = Game::replay_with_setup_and_start_player(
        session.game.config.clone(),
        (*session.game.card_set).clone(),
        session.game.log.initial_hands.clone(),
        session.game.log.initial_start_player_override,
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(session.game.public, replay.public);
}

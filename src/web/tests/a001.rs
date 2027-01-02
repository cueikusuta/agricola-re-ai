use super::*;

#[test]
fn a001_shelter_web_validates_the_offer_before_building() {
    use crate::on_play_real_actions::tests::{fenced_shelter_game, shelter_action};
    let mut session = Session {
        game: fenced_shelter_game(false),
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock: crate::game_clock::GameClock::from_preset(
            3,
            crate::game_clock::ClockPreset::Unlimited,
            crate::game_clock::TimeoutPolicy::default(),
            now_millis(),
        )
        .unwrap(),
        clock_match_id: next_clock_match_id(),
        harvest_spend_done: Vec::new(),
        harvest_spend_choices: Vec::new(),
    };
    session
        .play(&serde_json::to_value(shelter_action()).unwrap())
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "shelter_stable");
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "site_index": 0}))
        .is_err());
    assert_eq!(session.view()["decision"], decision);
    session
        .resolve_decision(&json!({"decision_id": id, "site_index": 1}))
        .unwrap();
    assert!(!session.game.public.players[0].farm[2].stable);
    assert!(session.game.public.players[0].farm[3].stable);
}

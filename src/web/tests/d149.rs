//! Web (Session) tests for the live D149 臨時労働者 (Casual Worker) owner
//! offer: another player's Quarry use lets the human owner take 1 food, build
//! 1 stable without paying wood on a legal farm cell, or decline.
//!
//! D149 stays out of the ordinary deal pool, so these sessions start from the
//! explicit-hand fixture in `crate::d149_test_fixture` (a real four-player
//! game that reaches another seat's round-five WesternQuarry use).

use super::replay::assert_session_replay;
use super::*;

fn d149_decision(session: &Session) -> Value {
    session.view()["decision"].clone()
}

#[test]
fn d149_web_owner_offer_food_stable_and_decline_with_save_reload() {
    let (game, actor) = crate::d149_test_fixture::game_before_quarry(0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let owner_food = session.game.public.players[0].supply.get(Good::Food);
    let owner_wood = session.game.public.players[0].supply.get(Good::Wood);
    let cells = crate::other_player_interrupt_t3_ops::d149_stable_sites(
        &session.game.public.players[0],
    );
    let cell = *cells.last().expect("a legal stable cell exists");

    session
        .queue_or_apply(crate::d149_test_fixture::quarry_action())
        .expect("the rival Quarry use must pause for the human owner");
    let offer = d149_decision(&session);
    assert_eq!(offer["type"], "d149_casual_worker");
    assert_eq!(offer["player"], 0);
    assert_eq!(offer["source_card"], "D149");
    assert_eq!(offer["actor"], actor as u64);
    assert_eq!(offer["space"], json!(Space::WesternQuarry));
    let options = offer["options"].as_array().expect("offer options");
    assert_eq!(options[0]["choice"], "food");
    assert_eq!(options[0]["food"], 1);
    assert_eq!(options[1]["choice"], "stable");
    assert_eq!(
        options[1]["cells"],
        json!(cells),
        "the browser sees exactly the legal stable cells"
    );
    let id = offer["decision_id"].as_u64().unwrap();

    // Save/reload keeps the same owner decision (the human is not the actor).
    let saved = session.export_save().unwrap();
    let hash = session.game.state_hash();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(d149_decision(&restored), offer);

    // Strict validation: one branch, an offered cell, no stray fields.
    for invalid in [
        json!({"decision_id":id + 1,"choice":"food"}),
        json!({"decision_id":id,"choice":"cattle"}),
        json!({"decision_id":id,"choice":"stable"}),
        json!({"decision_id":id,"choice":"stable","cell":cell + 99}),
        json!({"decision_id":id,"choice":"food","cell":cell}),
        json!({"decision_id":id,"choice":"food","cell":null}),
        json!({"decision_id":id,"choice":"stable","cell":cell,"accept":true}),
    ] {
        assert!(
            session.resolve_decision(&invalid).is_err(),
            "accepted invalid D149 answer {invalid}"
        );
        assert_eq!(session.game.state_hash(), hash);
    }

    // Decline: the printed 「できる」 is not taken.
    let mut declined = restored.clone();
    declined
        .resolve_decision(&json!({"decision_id":id,"choice":null}))
        .expect("decline the printed may");
    assert_eq!(
        declined.game.public.players[0].supply.get(Good::Food),
        owner_food
    );
    assert_eq!(
        declined.game.public.players[0].supply.get(Good::Wood),
        owner_wood
    );
    assert_eq!(
        declined.game.public.players[0].farm,
        restored.game.public.players[0].farm
    );
    assert!(!declined.game.has_pending());

    // Food branch.
    let mut food = restored.clone();
    food.resolve_decision(&json!({"decision_id":id,"choice":"food"}))
        .expect("take the 1 food");
    assert_eq!(
        food.game.public.players[0].supply.get(Good::Food),
        owner_food + 1
    );
    assert_eq!(
        food.game.public.players[0].supply.get(Good::Wood),
        owner_wood,
        "the food branch pays nothing"
    );
    assert!(!food.game.has_pending());

    // Stable branch on the named cell.
    let mut stable = restored.clone();
    stable
        .resolve_decision(&json!({"decision_id":id,"choice":"stable","cell":cell}))
        .expect("build the printed free stable");
    assert!(stable.game.public.players[0].farm[cell].stable);
    assert_eq!(
        stable.game.public.players[0].supply.get(Good::Wood),
        owner_wood,
        "the printed stable costs no wood"
    );
    assert_eq!(
        stable.game.public.players[0].supply.get(Good::Food),
        owner_food,
        "the exclusive choice does not also pay food"
    );
    assert!(!stable.game.has_pending());
    assert_session_replay(&mut stable);
}

#[test]
fn d149_web_cpu_owner_uses_decline_default_without_a_human_offer() {
    let (game, _actor) = crate::d149_test_fixture::game_before_quarry(1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.players[1].clone();
    session
        .queue_or_apply(crate::d149_test_fixture::quarry_action())
        .expect("the CPU owner declines through the deterministic default");
    assert!(!session.game.has_pending());
    assert_eq!(session.game.public.players[1].supply, before.supply);
    assert_eq!(session.game.public.players[1].farm, before.farm);
    assert_session_replay(&mut session);
}

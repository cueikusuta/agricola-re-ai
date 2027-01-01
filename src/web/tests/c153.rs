use super::*;
use crate::pending::{PendingDecision, PendingKind, PendingResolution};
use serde_json::json;

fn c153_decision(player: usize) -> PendingDecision {
    PendingDecision::new(
        7,
        player,
        PendingKind::Custom {
            source_card: "C153".into(),
            payload: json!({
                "type": "c153_pattern_maker_exchange",
                "actor_seat": 2,
                "from_house": "wood",
                "to_house": "clay"
            }),
        },
        "hash".into(),
        json!({}),
    )
}

#[test]
fn c153_web_answer_validates_owner_and_decision_id() {
    let pending = c153_decision(0);
    let id = pending.id;
    let accepted = c153_answer(
        &json!({"decision_id": id, "confirmed": true}),
        &pending,
        id,
    )
    .expect("the owner can accept");
    assert_eq!(
        accepted,
        PendingResolution::Custom {
            payload: json!({"confirmed": true}),
        }
    );
    let declined = c153_answer(
        &json!({"decision_id": id, "confirmed": false}),
        &pending,
        id,
    )
    .expect("the owner can decline");
    assert_eq!(
        declined,
        PendingResolution::Custom {
            payload: json!({"confirmed": false}),
        }
    );
    assert!(c153_answer(
        &json!({"decision_id": id + 1, "confirmed": true}),
        &pending,
        id,
    )
    .is_err());
    assert!(c153_answer(
        &json!({"decision_id": id, "confirmed": true, "extra": 1}),
        &pending,
        id,
    )
    .is_err());

    let cpu = c153_decision(1);
    assert!(c153_offer(&cpu, cpu.id).is_none());
    assert!(c153_answer(
        &json!({"decision_id": cpu.id, "confirmed": true}),
        &cpu,
        cpu.id,
    )
    .is_err());
}

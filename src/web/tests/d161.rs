use super::*;
use crate::pending::{PendingDecision, PendingKind, PendingResolution};
use serde_json::json;

fn d161_decision(player: usize) -> PendingDecision {
    PendingDecision::new(
        9,
        player,
        PendingKind::Custom {
            source_card: "D161".into(),
            payload: json!({
                "type": "d161_cabbage_buyer",
                "actor_seat": 2,
                "from_house": "wood",
                "to_house": "clay",
                "improvement_size": "None",
                "price": 3
            }),
        },
        "hash".into(),
        json!({}),
    )
}

#[test]
fn d161_web_answer_validates_owner_decision_id_and_shape() {
    let pending = d161_decision(0);
    let id = pending.id;
    let view = d161_offer(&pending, id).expect("the owner sees the offer");
    assert_eq!(view["price"], json!(3));
    assert_eq!(view["vegetable"], json!(1));

    let bought = d161_answer(&json!({"decision_id": id, "accept": true}), &pending, id)
        .expect("the owner can buy");
    assert_eq!(
        bought,
        PendingResolution::Custom {
            payload: json!({"accept": true}),
        }
    );
    let declined = d161_answer(&json!({"decision_id": id, "accept": false}), &pending, id)
        .expect("the owner can decline");
    assert_eq!(
        declined,
        PendingResolution::Custom {
            payload: json!({"accept": false}),
        }
    );
    assert!(d161_answer(
        &json!({"decision_id": id + 1, "accept": true}),
        &pending,
        id
    )
    .is_err());
    assert!(d161_answer(
        &json!({"decision_id": id, "accept": true, "extra": 1}),
        &pending,
        id
    )
    .is_err());

    // Another seat never sees or answers the owner's purchase.
    let other = d161_decision(1);
    assert!(d161_offer(&other, other.id).is_none());
    assert!(d161_answer(
        &json!({"decision_id": other.id, "accept": true}),
        &other,
        other.id
    )
    .is_err());
}

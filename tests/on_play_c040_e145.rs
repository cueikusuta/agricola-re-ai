use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::on_play_immediate_ops::{
    apply_canvas_sack_on_play, apply_parvenu_on_play, CanvasSackError, CanvasSackPayment,
    ParvenuResource,
};

#[test]
fn c040_canvas_sack_requires_zero_occupations_and_handles_both_payments() {
    let mut supply = Supply::default();
    supply.set(Good::Grain, 1);
    supply.set(Good::Reed, 1);

    assert_eq!(
        apply_canvas_sack_on_play(&mut supply, 1, CanvasSackPayment::Grain),
        Err(CanvasSackError::PrerequisiteNotMet {
            played_occupations: 1,
        })
    );

    let gained = apply_canvas_sack_on_play(&mut supply, 0, CanvasSackPayment::Grain)
        .expect("pay 1 grain -> +1 veg");
    assert_eq!(gained, (Good::Vegetable, 1));
    assert_eq!(supply.get(Good::Grain), 0);
    assert_eq!(supply.get(Good::Vegetable), 1);

    let gained_wood = apply_canvas_sack_on_play(&mut supply, 0, CanvasSackPayment::Reed)
        .expect("pay 1 reed -> +4 wood");
    assert_eq!(gained_wood, (Good::Wood, 4));
    assert_eq!(supply.get(Good::Reed), 0);
    assert_eq!(supply.get(Good::Wood), 4);

    assert_eq!(
        apply_canvas_sack_on_play(&mut supply, 0, CanvasSackPayment::Reed),
        Err(CanvasSackError::InsufficientResource { good: Good::Reed })
    );
}

#[test]
fn e145_parvenu_doubles_clay_or_reed_up_to_round_seven_only() {
    let mut supply = Supply::default();
    supply.set(Good::Clay, 3);
    supply.set(Good::Reed, 2);

    assert!(apply_parvenu_on_play(&mut supply, 0, ParvenuResource::Clay).is_err());
    assert!(apply_parvenu_on_play(&mut supply, 15, ParvenuResource::Clay).is_err());

    let gained_clay =
        apply_parvenu_on_play(&mut supply, 7, ParvenuResource::Clay).expect("round 7 doubles clay");
    assert_eq!(gained_clay, 3);
    assert_eq!(supply.get(Good::Clay), 6);

    let gained_reed =
        apply_parvenu_on_play(&mut supply, 1, ParvenuResource::Reed).expect("round 1 doubles reed");
    assert_eq!(gained_reed, 2);
    assert_eq!(supply.get(Good::Reed), 4);

    // Round 8+ plays with 0 gain.
    let late = apply_parvenu_on_play(&mut supply, 8, ParvenuResource::Clay).expect("round 8 no-op");
    assert_eq!(late, 0);
    assert_eq!(supply.get(Good::Clay), 6);
}

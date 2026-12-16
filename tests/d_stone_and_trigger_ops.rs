use agricola_re_ai::d_stone_and_trigger_ops::{
    apply_brick_burner_on_play, apply_brick_burner_trade, apply_public_assistance_post_feeding,
    apply_recycled_clay_on_stone_renovation, apply_traveling_mason_on_play,
    apply_traveling_mason_trigger, BrickBurnerTrade, StoneHouseEvent,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn d076_public_assistance_grants_wood_and_clay_only_when_zero_food_remains() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 1);
    assert!(!apply_public_assistance_post_feeding(&mut supply));
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Clay), 0);

    supply.set(Good::Food, 0);
    assert!(apply_public_assistance_post_feeding(&mut supply));
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 1);
}

#[test]
fn d077_recycled_clay_grants_clay_equal_to_renovated_stone_rooms() {
    let mut owner = Supply::default();
    assert_eq!(
        apply_recycled_clay_on_stone_renovation(&mut owner, false, 4),
        0
    );
    assert_eq!(owner.get(Good::Clay), 0);

    assert_eq!(
        apply_recycled_clay_on_stone_renovation(&mut owner, true, 3),
        3
    );
    assert_eq!(owner.get(Good::Clay), 3);
}

#[test]
fn d162_brick_burner_gives_two_clay_and_trades_clay_for_stone() {
    let mut supply = Supply::default();
    assert_eq!(apply_brick_burner_on_play(&mut supply), 2);
    assert_eq!(supply.get(Good::Clay), 2);

    assert_eq!(
        apply_brick_burner_trade(&mut supply, BrickBurnerTrade::TwoClayForOneStone)
            .expect("2 clay -> 1 stone"),
        1
    );
    assert_eq!(supply.get(Good::Clay), 0);
    assert_eq!(supply.get(Good::Stone), 1);

    supply.set(Good::Clay, 3);
    assert_eq!(
        apply_brick_burner_trade(&mut supply, BrickBurnerTrade::ThreeClayForTwoStone)
            .expect("3 clay -> 2 stone"),
        2
    );
    assert_eq!(supply.get(Good::Clay), 0);
    assert_eq!(supply.get(Good::Stone), 3);

    assert!(apply_brick_burner_trade(&mut supply, BrickBurnerTrade::TwoClayForOneStone).is_err());
}

#[test]
fn d163_traveling_mason_gives_two_stone_and_triggers_on_other_players_stone_builds() {
    let mut owner = Supply::default();
    assert_eq!(apply_traveling_mason_on_play(&mut owner), 2);
    assert_eq!(owner.get(Good::Stone), 2);

    assert_eq!(
        apply_traveling_mason_trigger(0, 0, StoneHouseEvent::RenovateToStone, &mut owner),
        0
    );
    assert_eq!(
        apply_traveling_mason_trigger(0, 1, StoneHouseEvent::Other, &mut owner),
        0
    );
    assert_eq!(
        apply_traveling_mason_trigger(0, 1, StoneHouseEvent::RenovateToStone, &mut owner),
        1
    );
    assert_eq!(
        apply_traveling_mason_trigger(0, 2, StoneHouseEvent::BuildStoneRoom, &mut owner),
        1
    );
    assert_eq!(owner.get(Good::Stone), 4);
}

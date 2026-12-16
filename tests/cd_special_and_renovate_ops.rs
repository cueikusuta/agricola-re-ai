use agricola_re_ai::cd_special_and_renovate_ops::{
    apply_skilled_renovator_after_renovation, apply_skilled_renovator_on_play,
    apply_winter_caretaker_harvest_end, apply_winter_caretaker_on_play, can_play_sculpture,
    pioneer_spirit_can_use, pioneer_spirit_mode, unplayed_rounds, PioneerSpiritMode,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn c113_winter_caretaker_gives_grain_on_play_and_buys_vegetable_at_harvest_end() {
    let mut supply = Supply::default();
    assert_eq!(apply_winter_caretaker_on_play(&mut supply), 1);
    assert_eq!(supply.get(Good::Grain), 1);

    assert_eq!(
        apply_winter_caretaker_harvest_end(&mut supply, false).expect("skip buy"),
        0
    );
    assert!(apply_winter_caretaker_harvest_end(&mut supply, true).is_err());

    supply.set(Good::Food, 3);
    assert_eq!(
        apply_winter_caretaker_harvest_end(&mut supply, true).expect("buy vegetable"),
        1
    );
    assert_eq!(supply.get(Good::Food), 1);
    assert_eq!(supply.get(Good::Vegetable), 1);
}

#[test]
fn c119_skilled_renovator_gives_wood_and_clay_and_scales_wood_by_placed_family() {
    let mut supply = Supply::default();
    apply_skilled_renovator_on_play(&mut supply);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 1);

    assert_eq!(apply_skilled_renovator_after_renovation(&mut supply, 3), 3);
    assert_eq!(supply.get(Good::Wood), 4);
}

#[test]
fn d023_pioneer_spirit_is_owner_only_and_switches_modes_by_round() {
    assert_eq!(pioneer_spirit_mode(2), PioneerSpiritMode::Inactive);
    assert_eq!(pioneer_spirit_mode(3), PioneerSpiritMode::Renovate);
    assert_eq!(pioneer_spirit_mode(5), PioneerSpiritMode::Renovate);
    assert_eq!(
        pioneer_spirit_mode(6),
        PioneerSpiritMode::ChooseVegetableBoarOrCattle
    );
    assert_eq!(
        pioneer_spirit_mode(8),
        PioneerSpiritMode::ChooseVegetableBoarOrCattle
    );
    assert_eq!(pioneer_spirit_mode(9), PioneerSpiritMode::Inactive);

    assert!(pioneer_spirit_can_use(1, 1, 4));
    assert!(!pioneer_spirit_can_use(1, 0, 4));
    assert!(pioneer_spirit_can_use(1, 1, 7));
    assert!(!pioneer_spirit_can_use(1, 1, 2));
    assert!(!pioneer_spirit_can_use(1, 1, 9));
}

#[test]
fn d037_sculpture_requires_unplayed_rounds_strictly_greater_than_unused_spaces() {
    assert_eq!(unplayed_rounds(6), 8);
    assert!(can_play_sculpture(6, 7));
    assert!(!can_play_sculpture(6, 8));
    assert!(!can_play_sculpture(6, 9));
    assert!(!can_play_sculpture(14, 0));
}

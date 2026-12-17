use agricola_re_ai::c_cooking_and_bundle_ops::{
    apply_basket_carrier_harvest_purchase, baker_can_bake, granary_unstarted_rounds,
    BakerTriggerWindow, KitchenExtensionTracker,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn c062_kitchen_extension_doubles_once_per_cooking_improvement_per_harvest() {
    let mut tracker = KitchenExtensionTracker::default();
    assert!(tracker.can_double("MI_FIREPLACE_2"));

    assert_eq!(tracker.apply_double_cooking("MI_FIREPLACE_2", 3), 6);
    assert!(!tracker.can_double("MI_FIREPLACE_2"));
    assert_eq!(tracker.apply_double_cooking("MI_FIREPLACE_2", 3), 3);

    // A second distinct cooking improvement still gets its own once-per-harvest doubling.
    assert!(tracker.can_double("MI_COOKING_HEARTH_4"));
    assert_eq!(tracker.apply_double_cooking("MI_COOKING_HEARTH_4", 4), 8);

    // Next harvest resets both improvements.
    tracker.reset_for_harvest();
    assert!(tracker.can_double("MI_FIREPLACE_2"));
    assert_eq!(tracker.apply_double_cooking("MI_FIREPLACE_2", 2), 4);
}

#[test]
fn c065_granary_places_grain_only_on_unstarted_rounds_8_10_12() {
    assert_eq!(granary_unstarted_rounds(1), vec![8, 10, 12]);
    assert_eq!(granary_unstarted_rounds(7), vec![8, 10, 12]);
    assert_eq!(granary_unstarted_rounds(8), vec![10, 12]);
    assert_eq!(granary_unstarted_rounds(10), vec![12]);
    assert!(granary_unstarted_rounds(12).is_empty());
}

#[test]
fn c105_basket_carrier_buys_wood_reed_grain_once_per_harvest_for_two_food() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 3);

    assert!(apply_basket_carrier_harvest_purchase(&mut supply, true).is_err());
    assert_eq!(supply.get(Good::Food), 3);

    apply_basket_carrier_harvest_purchase(&mut supply, false)
        .expect("basket carrier harvest purchase should succeed");
    assert_eq!(supply.get(Good::Food), 1);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Reed), 1);
    assert_eq!(supply.get(Good::Grain), 1);

    assert!(apply_basket_carrier_harvest_purchase(&mut supply, false).is_err());
}

#[test]
fn c107_baker_allows_baking_on_play_and_feeding_phase_start_with_baking_improvement() {
    assert!(baker_can_bake(BakerTriggerWindow::OnPlay, true));
    assert!(baker_can_bake(BakerTriggerWindow::FeedingPhaseStart, true));
    assert!(!baker_can_bake(BakerTriggerWindow::OnPlay, false));
    assert!(!baker_can_bake(
        BakerTriggerWindow::FeedingPhaseStart,
        false
    ));
    assert!(!baker_can_bake(BakerTriggerWindow::Other, true));
}

use agricola_re_ai::harvest_and_trigger_ops::{
    apply_asset_value_purchase, apply_simpleton_room_build, apply_unloading_basket_trigger,
    grain_silo_rounds, AssetValuePurchase, GrainSiloPayment, RoomBuildEvent, SimpletonReward,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn b065_grain_silo_schedules_2_3_or_4_future_rounds_clamped_at_14() {
    assert_eq!(grain_silo_rounds(5, GrainSiloPayment::Wood), vec![6, 7]);
    assert_eq!(grain_silo_rounds(5, GrainSiloPayment::Clay), vec![6, 7, 8]);
    assert_eq!(
        grain_silo_rounds(5, GrainSiloPayment::Stone),
        vec![6, 7, 8, 9]
    );
    assert_eq!(grain_silo_rounds(12, GrainSiloPayment::Stone), vec![13, 14]);
    assert!(grain_silo_rounds(14, GrainSiloPayment::Wood).is_empty());
}

#[test]
fn b079_unloading_basket_grants_one_stone_when_at_least_three_stone_taken() {
    let mut supply = Supply::default();
    assert_eq!(apply_unloading_basket_trigger(&mut supply, 0), 0);
    assert_eq!(apply_unloading_basket_trigger(&mut supply, 2), 0);
    assert_eq!(supply.get(Good::Stone), 0);

    assert_eq!(apply_unloading_basket_trigger(&mut supply, 3), 1);
    assert_eq!(apply_unloading_basket_trigger(&mut supply, 5), 1);
    assert_eq!(supply.get(Good::Stone), 2);
}

#[test]
fn b082_asset_value_purchases_single_building_resource_after_harvest() {
    let mut supply = Supply::default();
    supply.set(Good::Food, 6);

    assert_eq!(
        apply_asset_value_purchase(&mut supply, AssetValuePurchase::Wood).expect("buy wood"),
        Good::Wood
    );
    assert_eq!(
        apply_asset_value_purchase(&mut supply, AssetValuePurchase::Clay).expect("buy clay"),
        Good::Clay
    );
    assert_eq!(
        apply_asset_value_purchase(&mut supply, AssetValuePurchase::Reed).expect("buy reed"),
        Good::Reed
    );
    assert_eq!(
        apply_asset_value_purchase(&mut supply, AssetValuePurchase::Stone).expect("buy stone"),
        Good::Stone
    );
    assert_eq!(supply.get(Good::Food), 0);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 1);
    assert_eq!(supply.get(Good::Reed), 1);
    assert_eq!(supply.get(Good::Stone), 1);

    assert!(apply_asset_value_purchase(&mut supply, AssetValuePurchase::Wood).is_err());
}

#[test]
fn b111_simpleton_triggers_only_for_newly_built_clay_rooms() {
    let mut supply = Supply::default();

    for ignored in [
        RoomBuildEvent::NewWoodRoom,
        RoomBuildEvent::NewStoneRoom,
        RoomBuildEvent::RenovateWoodToClay,
        RoomBuildEvent::RenovateClayToStone,
    ] {
        assert_eq!(
            apply_simpleton_room_build(&mut supply, ignored, 2),
            SimpletonReward::default()
        );
    }
    assert_eq!(supply.get(Good::Food), 0);

    assert_eq!(
        apply_simpleton_room_build(&mut supply, RoomBuildEvent::NewClayRoom, 2),
        SimpletonReward {
            food_gained: 4,
            bonus_points: 2,
        }
    );
    assert_eq!(supply.get(Good::Food), 4);
}

#[test]
fn failed_asset_value_payment_allows_retry_or_decline() {
    use agricola_re_ai::harvest_and_trigger_ops::{
        PostHarvestPurchaseChoice, PostHarvestPurchaseTrigger,
    };
    use agricola_re_ai::model::Good;

    for retry in [
        PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Wood),
        PostHarvestPurchaseChoice::Decline,
    ] {
        let mut supply = Supply::default();
        supply.set(Good::Food, 1);
        let mut trigger = PostHarvestPurchaseTrigger::new();
        assert!(trigger
            .offer(
                &mut supply,
                PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Stone)
            )
            .is_err());
        assert_eq!(supply.get(Good::Food), 1);
        assert_eq!(supply.get(Good::Stone), 0);
        assert!(!trigger.is_offered());
        let purchased = retry == PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Wood);
        assert_eq!(
            trigger.offer(&mut supply, retry).unwrap(),
            purchased.then_some(Good::Wood)
        );
        assert!(trigger.is_offered());
        assert_eq!(supply.get(Good::Wood), u32::from(purchased));
        assert_eq!(supply.get(Good::Food), u32::from(!purchased));
        assert!(trigger.offer(&mut supply, retry).is_err());
    }
}

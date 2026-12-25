use super::*;

/// Exact pending-continuation feeding-plan shape of the D099 browser
/// fixture (pre-A061/pre-A059 save, key order normalized away).
const PRE_A061_PLAN_JSON: &str = r#"{
    "a062_grain": 0,
    "a118_wood_buys": 0,
    "c034_reed_exchange": false,
    "c055_convert": null,
    "c059_cook": false,
    "c063_brew": false,
    "c066_take_food_instead": false,
    "c105_basket_carrier_purchase": false,
    "c109_cook": false,
    "d062_grain": 0,
    "d084_animal": null,
    "d108_exchange": false,
    "e153_stone_exchange": false,
    "extra_crafting": [],
    "preserve_pairs_first": true,
    "priorities": ["stored_food", "joinery", "pottery", "basketry",
                   "vegetables", "grain", "sheep", "boar", "cattle"]
}"#;

#[test]
fn declined_plan_flags_stay_out_of_the_serialization() {
    let value = serde_json::to_value(FeedingPlan::default()).unwrap();
    let object = value.as_object().unwrap();
    assert!(
        !object.contains_key("a061_bake"),
        "a declined A061 bake must not appear in save JSON"
    );
    assert!(
        !object.contains_key("a059_exchange"),
        "a declined A059 exchange must not appear in save JSON"
    );
    assert!(
        !object.contains_key("e039_paintbrush"),
        "a declined E039 paintbrush choice must not appear in save JSON"
    );
}

#[test]
fn pre_a061_fixture_plan_round_trips_field_identically() {
    let plan: FeedingPlan = serde_json::from_str(PRE_A061_PLAN_JSON).unwrap();
    assert!(!plan.a061_bake);
    assert!(!plan.a059_exchange);
    assert_eq!(
        plan.e039_paintbrush,
        crate::threshold_and_cache_ops::PaintbrushChoice::Skip,
        "a plan stamped before E039 existed declines by default"
    );
    let resaved = serde_json::to_value(&plan).unwrap();
    let original: serde_json::Value = serde_json::from_str(PRE_A061_PLAN_JSON).unwrap();
    assert_eq!(
        resaved, original,
        "re-serializing a pre-A061 plan must not gain or lose fields"
    );
}

#[test]
fn exercised_plan_flags_still_serialize() {
    let plan = FeedingPlan {
        a061_bake: true,
        a059_exchange: true,
        ..FeedingPlan::default()
    };
    let value = serde_json::to_value(&plan).unwrap();
    assert_eq!(value["a061_bake"], true);
    assert_eq!(value["a059_exchange"], true);
}

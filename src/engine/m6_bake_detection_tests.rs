use super::*;
#[test]
fn detects_only_real_bake_bread_choices() {
    assert!(!is_bake_bread_detail(&Detail::None));
    assert!(!is_bake_bread_detail(&Detail::Sow {
        plantings: vec![],
        bake: 0
    }));
    assert!(is_bake_bread_detail(&Detail::Sow {
        plantings: vec![],
        bake: 1
    }));
    assert!(is_bake_bread_detail(&Detail::SowDetailed {
        plantings: vec![],
        baking: vec![BakeAllocation {
            improvement: Improvement::ClayOven,
            grain: 1
        }],
    }));
    assert!(!is_bake_bread_detail(&Detail::BuyDetailed {
        improvement: Improvement::ClayOven,
        instant_baking: vec![],
    }));
}

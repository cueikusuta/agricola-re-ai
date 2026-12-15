use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::on_play_immediate_ops::{
    apply_clay_kneader_after_seeds_space, apply_clay_kneader_on_play,
    apply_credit_non_harvest_round_end, apply_credit_on_play, ClayKneaderTriggerSpace,
    CreditRoundEndOutcome,
};

#[test]
fn a054_credit_gains_five_food_and_charges_one_food_on_non_harvest_rounds() {
    let mut supply = Supply::default();
    apply_credit_on_play(&mut supply);
    assert_eq!(supply.get(Good::Food), 5);

    assert!(apply_credit_non_harvest_round_end(&mut supply, 0).is_err());
    assert!(apply_credit_non_harvest_round_end(&mut supply, 15).is_err());

    // Harvest round (round 4) is exempt.
    assert_eq!(
        apply_credit_non_harvest_round_end(&mut supply, 4).expect("round 4"),
        CreditRoundEndOutcome::HarvestRoundExempt
    );
    assert_eq!(supply.get(Good::Food), 5);

    // Non-harvest round (round 5) pays 1 food.
    assert_eq!(
        apply_credit_non_harvest_round_end(&mut supply, 5).expect("round 5"),
        CreditRoundEndOutcome::PaidOneFood
    );
    assert_eq!(supply.get(Good::Food), 4);

    // Non-harvest round with 0 food yields a begging marker.
    supply.set(Good::Food, 0);
    assert_eq!(
        apply_credit_non_harvest_round_end(&mut supply, 6).expect("round 6"),
        CreditRoundEndOutcome::TookBeggingMarker
    );
    assert_eq!(supply.get(Good::Food), 0);
}

#[test]
fn c121_clay_kneader_gains_wood_and_clay_on_play_and_clay_on_seeds_spaces() {
    let mut supply = Supply::default();
    apply_clay_kneader_on_play(&mut supply);
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 2);

    assert_eq!(
        apply_clay_kneader_after_seeds_space(&mut supply, ClayKneaderTriggerSpace::GrainSeeds),
        1
    );
    assert_eq!(
        apply_clay_kneader_after_seeds_space(&mut supply, ClayKneaderTriggerSpace::VegetableSeeds),
        1
    );
    assert_eq!(supply.get(Good::Wood), 1);
    assert_eq!(supply.get(Good::Clay), 4);
}

use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::stone_house_and_alt_ops::{
    apply_d119_wood_barterer_before_action, apply_e109_braid_maker_harvest,
    apply_e126_tax_collector_round_start, apply_e154_margrave_on_any_renovation,
    e109_basketmakers_workshop_alt_build, pay_e109_basketmakers_workshop_via_minor,
    score_e154_margrave_bonus, BuildSpaceActionKind, HouseMaterial, TaxCollectorChoice,
    WoodBartererChoice,
};

#[test]
fn e126_tax_collector_only_fires_in_stone_house_and_grants_chosen_good() {
    let mut supply = Supply::default();

    // Wood / Clay house -> no trigger.
    assert_eq!(
        apply_e126_tax_collector_round_start(
            HouseMaterial::Wood,
            Some(TaxCollectorChoice::Wood2),
            &mut supply,
        ),
        None
    );
    assert_eq!(
        apply_e126_tax_collector_round_start(
            HouseMaterial::Clay,
            Some(TaxCollectorChoice::Stone1),
            &mut supply,
        ),
        None
    );
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Stone), 0);

    // Stone house -> all 4 options work.
    assert_eq!(
        apply_e126_tax_collector_round_start(
            HouseMaterial::Stone,
            Some(TaxCollectorChoice::Wood2),
            &mut supply,
        ),
        Some((Good::Wood, 2))
    );
    assert_eq!(
        apply_e126_tax_collector_round_start(
            HouseMaterial::Stone,
            Some(TaxCollectorChoice::Clay2),
            &mut supply,
        ),
        Some((Good::Clay, 2))
    );
    assert_eq!(
        apply_e126_tax_collector_round_start(
            HouseMaterial::Stone,
            Some(TaxCollectorChoice::Reed1),
            &mut supply,
        ),
        Some((Good::Reed, 1))
    );
    assert_eq!(
        apply_e126_tax_collector_round_start(
            HouseMaterial::Stone,
            Some(TaxCollectorChoice::Stone1),
            &mut supply,
        ),
        Some((Good::Stone, 1))
    );
    assert_eq!(supply.get(Good::Wood), 2);
    assert_eq!(supply.get(Good::Clay), 2);
    assert_eq!(supply.get(Good::Reed), 1);
    assert_eq!(supply.get(Good::Stone), 1);
}

#[test]
fn e154_margrave_renovation_food_and_end_scoring_gated_by_stone_house() {
    let mut supply = Supply::default();
    let houses = [
        HouseMaterial::Stone,
        HouseMaterial::Wood,
        HouseMaterial::Clay,
        HouseMaterial::Stone,
    ];

    // Before Stone house -> neither trigger nor bonus score applies.
    assert_eq!(
        apply_e154_margrave_on_any_renovation(HouseMaterial::Clay, &mut supply),
        0
    );
    assert_eq!(score_e154_margrave_bonus(HouseMaterial::Clay, &houses), 0);

    // In Stone house -> 2 food per renovation (self or other), +1 pt per Wood/Clay player.
    assert_eq!(
        apply_e154_margrave_on_any_renovation(HouseMaterial::Stone, &mut supply),
        2
    );
    assert_eq!(
        apply_e154_margrave_on_any_renovation(HouseMaterial::Stone, &mut supply),
        2
    );
    assert_eq!(supply.get(Good::Food), 4);
    assert_eq!(score_e154_margrave_bonus(HouseMaterial::Stone, &houses), 2);
}

#[test]
fn e109_braid_maker_harvest_exchange_and_minor_action_basketmakers_workshop() {
    let mut supply = Supply::default();

    // Spec check for Basketmaker's Workshop via Minor Improvement action.
    let spec = e109_basketmakers_workshop_alt_build();
    assert_eq!(spec.major_id, "basketmakers_workshop");
    assert!(spec.allowed_on_minor_action);
    assert_eq!(spec.cost, vec![(Good::Reed, 1), (Good::Stone, 1)]);

    // Harvest conversion fails without reed, succeeds with reed.
    assert!(apply_e109_braid_maker_harvest(true, &mut supply).is_err());
    supply.set(Good::Reed, 2);
    assert!(!apply_e109_braid_maker_harvest(false, &mut supply).unwrap());
    assert!(apply_e109_braid_maker_harvest(true, &mut supply).unwrap());
    assert_eq!(supply.get(Good::Reed), 1);
    assert_eq!(supply.get(Good::Food), 2);

    // Minor-action build of Basketmaker's Workshop requires 1 reed + 1 stone.
    assert!(pay_e109_basketmakers_workshop_via_minor(&mut supply).is_err());
    supply.set(Good::Stone, 1);
    pay_e109_basketmakers_workshop_via_minor(&mut supply).unwrap();
    assert_eq!(supply.get(Good::Reed), 0);
    assert_eq!(supply.get(Good::Stone), 0);
}

#[test]
fn d119_wood_barterer_triggers_before_fences_and_rooms_only() {
    let mut supply = Supply::default();

    // Unrelated action space does not trigger.
    let noop = apply_d119_wood_barterer_before_action(
        BuildSpaceActionKind::Other,
        WoodBartererChoice::Gain2Wood,
        &mut supply,
    )
    .unwrap();
    assert_eq!(noop.wood_gained, 0);
    assert_eq!(supply.get(Good::Wood), 0);

    // BuildRooms -> gain 2 wood.
    let gained = apply_d119_wood_barterer_before_action(
        BuildSpaceActionKind::BuildRooms,
        WoodBartererChoice::Gain2Wood,
        &mut supply,
    )
    .unwrap();
    assert_eq!(gained.wood_gained, 2);
    assert_eq!(supply.get(Good::Wood), 2);

    // BuildFences -> exchange 2 wood for 2 reed.
    let swapped = apply_d119_wood_barterer_before_action(
        BuildSpaceActionKind::BuildFences,
        WoodBartererChoice::ExchangeWoodForReed(2),
        &mut supply,
    )
    .unwrap();
    assert_eq!(swapped.wood_paid, 2);
    assert_eq!(swapped.reed_gained, 2);
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Reed), 2);

    // Exchanging > 2 wood is rejected.
    supply.set(Good::Wood, 3);
    assert!(apply_d119_wood_barterer_before_action(
        BuildSpaceActionKind::BuildFences,
        WoodBartererChoice::ExchangeWoodForReed(3),
        &mut supply,
    )
    .is_err());
}

use agricola_re_ai::accum_and_barter_ops::{
    apply_b146_illusionist_on_building_accum, apply_b147_green_huntsman_after_wood_accum,
    apply_b166_cattlewoman_after_take_grain, apply_e009_barter_hut_on_play, BarterAnimal,
    BarterHutTrade, BuildingResource,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn b146_illusionist_discards_one_hand_card_for_extra_building_resource() {
    let mut supply = Supply::default();
    let mut hand = 0usize;

    // Empty hand cannot trigger.
    assert!(apply_b146_illusionist_on_building_accum(
        BuildingResource::Clay,
        true,
        &mut hand,
        &mut supply
    )
    .is_err());

    hand = 2;
    assert!(!apply_b146_illusionist_on_building_accum(
        BuildingResource::Clay,
        false,
        &mut hand,
        &mut supply
    )
    .unwrap());
    assert_eq!(hand, 2);

    assert!(apply_b146_illusionist_on_building_accum(
        BuildingResource::Reed,
        true,
        &mut hand,
        &mut supply
    )
    .unwrap());
    assert_eq!(hand, 1);
    assert_eq!(supply.get(Good::Reed), 1);
}

#[test]
fn b147_green_huntsman_and_b166_cattlewoman_trade_grain_or_food_for_animals() {
    let mut supply = Supply::default();
    supply.set(Good::Grain, 1);
    supply.set(Good::Food, 1);

    assert_eq!(
        apply_b147_green_huntsman_after_wood_accum(true, &mut supply).unwrap(),
        Some(BarterAnimal::Boar)
    );
    assert_eq!(supply.get(Good::Grain), 0);
    assert!(apply_b147_green_huntsman_after_wood_accum(true, &mut supply).is_err());

    assert_eq!(
        apply_b166_cattlewoman_after_take_grain(true, &mut supply).unwrap(),
        Some(BarterAnimal::Cattle)
    );
    assert_eq!(supply.get(Good::Food), 0);
    assert!(apply_b166_cattlewoman_after_take_grain(true, &mut supply).is_err());
}

#[test]
fn e009_barter_hut_executes_up_to_two_trades_and_passes_left_to_hand() {
    let mut supply = Supply::default();
    supply.set(Good::Wood, 3);
    supply.set(Good::Clay, 2);
    supply.set(Good::Stone, 1);

    // 3 trades rejected.
    let too_many = vec![
        BarterHutTrade {
            target: BarterAnimal::Sheep,
            payment: vec![(BuildingResource::Wood, 2)],
        },
        BarterHutTrade {
            target: BarterAnimal::Sheep,
            payment: vec![(BuildingResource::Clay, 2)],
        },
        BarterHutTrade {
            target: BarterAnimal::Sheep,
            payment: vec![(BuildingResource::Wood, 1), (BuildingResource::Stone, 1)],
        },
    ];
    assert!(apply_e009_barter_hut_on_play(&too_many, &mut supply).is_err());

    // Valid 2 trades: Sheep (2: Wood 2) + Cattle (4: Wood 1 + Clay 2 + Stone 1).
    let valid = vec![
        BarterHutTrade {
            target: BarterAnimal::Sheep,
            payment: vec![(BuildingResource::Wood, 2)],
        },
        BarterHutTrade {
            target: BarterAnimal::Cattle,
            payment: vec![
                (BuildingResource::Wood, 1),
                (BuildingResource::Clay, 2),
                (BuildingResource::Stone, 1),
            ],
        },
    ];
    let out = apply_e009_barter_hut_on_play(&valid, &mut supply).unwrap();
    assert_eq!(
        out.animals_gained,
        vec![BarterAnimal::Sheep, BarterAnimal::Cattle]
    );
    assert!(out.pass_left_to_hand);
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Clay), 0);
    assert_eq!(supply.get(Good::Stone), 0);
}

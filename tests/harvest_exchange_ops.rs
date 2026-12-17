use agricola_re_ai::harvest_exchange_ops::{
    apply_heart_of_stone_growth, apply_napier_grass_post_harvest, can_play_garderobe,
    heart_of_stone_can_grow_family, resolve_livestock_master_on_renovation, LivestockMasterOutcome,
    PastureAnimal, PastureSnapshot,
};
use agricola_re_ai::model::{Good, Supply};

#[test]
fn b168_livestock_master_grants_food_and_animals_for_stabled_occupied_pastures() {
    let mut supply = Supply::default();
    let pastures = [
        PastureSnapshot {
            has_stable: true,
            housed_animal: Some(PastureAnimal::Sheep),
        },
        PastureSnapshot {
            has_stable: false,
            housed_animal: Some(PastureAnimal::Boar),
        },
        PastureSnapshot {
            has_stable: true,
            housed_animal: None,
        },
        PastureSnapshot {
            has_stable: true,
            housed_animal: Some(PastureAnimal::Cattle),
        },
        PastureSnapshot {
            has_stable: true,
            housed_animal: Some(PastureAnimal::Sheep),
        },
    ];

    let outcome = resolve_livestock_master_on_renovation(&mut supply, &pastures);
    assert_eq!(
        outcome,
        LivestockMasterOutcome {
            food_gained: 2,
            extra_sheep: 2,
            extra_boar: 0,
            extra_cattle: 1,
        }
    );
    assert_eq!(supply.get(Good::Food), 2);
}

#[test]
fn c021_heart_of_stone_grows_family_only_on_quarry_reveal_with_empty_room() {
    assert!(!heart_of_stone_can_grow_family(false, 3, 2, 5));
    assert!(!heart_of_stone_can_grow_family(true, 2, 2, 5));
    assert!(!heart_of_stone_can_grow_family(true, 6, 5, 5));
    assert!(heart_of_stone_can_grow_family(true, 3, 2, 5));

    let mut family = 2;
    assert!(!apply_heart_of_stone_growth(true, 3, &mut family, 5, false));
    assert_eq!(family, 2);

    assert!(apply_heart_of_stone_growth(true, 3, &mut family, 5, true));
    assert_eq!(family, 3);

    // No empty room left now.
    assert!(!apply_heart_of_stone_growth(true, 3, &mut family, 5, true));
    assert_eq!(family, 3);
}

#[test]
fn c032_garderobe_blocked_when_any_player_has_five_or_more_cards() {
    assert!(can_play_garderobe(&[0, 2, 4, 4]));
    assert!(!can_play_garderobe(&[0, 5, 2, 1]));
    assert!(!can_play_garderobe(&[6, 0, 0, 0]));
}

#[test]
fn c034_napier_grass_exchanges_one_reed_for_one_bonus_point_after_harvest() {
    let mut supply = Supply::default();
    assert_eq!(
        apply_napier_grass_post_harvest(&mut supply, false).expect("skip exchange"),
        0
    );
    assert!(apply_napier_grass_post_harvest(&mut supply, true).is_err());

    supply.set(Good::Reed, 2);
    assert_eq!(
        apply_napier_grass_post_harvest(&mut supply, true).expect("exchange reed"),
        1
    );
    assert_eq!(supply.get(Good::Reed), 1);
}

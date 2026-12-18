use agricola_re_ai::card_field::{
    register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
};
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::field_crop_batch2_ops::apply_b165_game_catcher;
use agricola_re_ai::future_delivery_ops::{resolve_livestock_delivery, AnimalOverflowPolicy};
use agricola_re_ai::model::{Animal, Crop, Improvement, Player, Tile};

#[test]
fn b165_is_absent_from_all_real_decks_and_its_helper_is_only_a_farm_exchange() {
    for players in 2..=4 {
        assert!(card_set_for_game(players, true)
            .definition("B165")
            .is_none());
    }
    let mut owner = Player::new(0, 0);
    owner.supply.grain = 9;
    for cell in &mut owner.farm[2..=5] {
        cell.tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
    }
    register_card_field(
        &mut owner,
        CardFieldSpec::standard("fixture-existing-declared-field"),
    )
    .unwrap();
    resow_card_field_free(
        &mut owner,
        "fixture-existing-declared-field",
        0,
        CardFieldCrop::Grain,
    )
    .unwrap();
    let initial = owner.clone();
    for wrong in [&[][..], &[2, 3][..], &[2, 2, 3][..], &[2, 3, 99][..]] {
        assert!(apply_b165_game_catcher(&mut owner.farm, wrong).is_err());
        assert_eq!(owner.farm, initial.farm);
    }
    for (fields, boars) in [(&[2][..], 1), (&[2, 3, 4][..], 2), (&[2, 3, 4, 5][..], 3)] {
        let mut branch = initial.clone();
        assert_eq!(
            apply_b165_game_catcher(&mut branch.farm, fields).unwrap(),
            boars
        );
        assert_eq!(branch.supply.grain, 9);
        assert_eq!(
            branch.animal_count(Animal::Boar),
            0,
            "helper returns quantity but does not award livestock"
        );
        assert_eq!(
            branch.card_fields, initial.card_fields,
            "legacy helper cannot access the declared grain field"
        );
        for &i in fields {
            assert_eq!(
                branch.farm[i].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1
                }
            );
        }
    }
}

#[test]
fn if_housing_is_full_boar_can_be_cooked_in_the_normal_delivery_path() {
    let definitions = card_set_for_game(4, true).definitions;
    let mut owner = Player::new(0, 0);
    owner.pet = Some(Animal::Sheep);
    owner.improvements.push(Improvement::Fireplace2);
    let outcome = resolve_livestock_delivery(
        &mut owner,
        Animal::Boar,
        1,
        AnimalOverflowPolicy::CookIfPossibleThenDiscard,
        &definitions,
    )
    .unwrap();
    assert_eq!(
        (outcome.cooked, outcome.discarded, outcome.food_gained),
        (1, 0, 2)
    );
    assert_eq!(owner.pet, Some(Animal::Sheep));
}

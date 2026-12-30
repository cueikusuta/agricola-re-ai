//! Regression tests for E036 ハーブ園 (Herbal Garden).
use agricola_re_ai::breeding::{AnimalRearrangement, BirthChoice, BirthDestination, BreedingPlan};
use agricola_re_ai::cards::{
    card_set_for_game, play, CardEffect, CardKind, CardRequirement, PassiveRule,
};
use agricola_re_ai::engine::{boundary, place_animals, AnimalPlan};
use agricola_re_ai::model::{validate_player_state, Animal, Good, Pasture, Player, Tile};

fn add_pasture(player: &mut Player, id: u8, cells: Vec<usize>, animal: Option<Animal>, qty: u32) {
    player.fences.extend(boundary(&cells));
    for &cell in &cells {
        player.farm[cell].tile = Tile::Pasture { id };
    }
    player.pastures.push(Pasture {
        id,
        cells,
        animal,
        quantity: qty,
    });
}

#[test]
fn e036_is_registered_for_all_player_counts_with_printed_prereq_and_passive() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let card = set
            .definition("E036")
            .unwrap_or_else(|| panic!("E036 missing from {players}p card pool"));
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 2);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCount(1),
                },
                CardEffect::Passive {
                    rule: PassiveRule::RequireEmptyPasture,
                },
            ]
        );
    }
}

#[test]
fn e036_rejects_play_without_pasture_or_empty_pasture_atomically() {
    let set = card_set_for_game(2, true);

    // Zero pastures: rejected without spending wood or removing the card.
    let mut no_pasture = Player::new(0, 0);
    no_pasture.supply.wood = 3;
    let mut hand = vec!["E036".to_owned()];
    assert!(play(
        &set,
        &mut hand,
        &mut no_pasture,
        "E036",
        CardKind::MinorImprovement,
        1,
        0
    )
    .is_err());
    assert_eq!(hand, vec!["E036"]);
    assert_eq!(no_pasture.supply.wood, 3);
    assert_eq!(no_pasture.must_have_empty_pasture, 0);

    // One occupied pasture: rejected without spending wood or removing the card.
    let mut occupied = Player::new(0, 0);
    occupied.supply.wood = 3;
    add_pasture(&mut occupied, 0, vec![2, 3], Some(Animal::Sheep), 1);
    let mut hand = vec!["E036".to_owned()];
    assert!(play(
        &set,
        &mut hand,
        &mut occupied,
        "E036",
        CardKind::MinorImprovement,
        1,
        0
    )
    .is_err());
    assert_eq!(hand, vec!["E036"]);
    assert_eq!(occupied.supply.wood, 3);
    assert_eq!(occupied.must_have_empty_pasture, 0);

    // Two pastures (one occupied, one empty): accepted.
    let mut valid = occupied;
    add_pasture(&mut valid, 1, vec![7, 8], None, 0);
    let mut hand = vec!["E036".to_owned()];
    play(&set, &mut hand, &mut valid, "E036", CardKind::MinorImprovement, 1, 0).unwrap();
    assert!(hand.is_empty());
    assert_eq!(valid.supply.wood, 2);
    assert_eq!(valid.card_points, 2);
    assert_eq!(valid.must_have_empty_pasture, 1);
    validate_player_state(&[0, 0], &[0, 0], 0, &valid).unwrap();
}

#[test]
fn e036_blocks_filling_last_empty_pasture_on_place_and_breeding() {
    let mut player = Player::new(0, 0);
    player.must_have_empty_pasture = 1;
    add_pasture(&mut player, 0, vec![2, 3], Some(Animal::Sheep), 2);
    add_pasture(&mut player, 1, vec![7, 8], None, 0);

    // Market placement into the last empty pasture fails atomically.
    let bad_plan = AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![(1, 1)],
        ..AnimalPlan::discard_all(Animal::Sheep, 0)
    };
    assert!(place_animals(&mut player, &bad_plan, 1, &[]).is_err());
    assert_eq!(player.pastures[0].quantity, 2);
    assert_eq!(player.pastures[1].quantity, 0);
    assert_eq!(player.sheep_gained_excluding_breeding, 0);

    // Placement into the already-occupied pasture keeps pasture 1 empty.
    let ok_plan = AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![(0, 1)],
        ..AnimalPlan::discard_all(Animal::Sheep, 0)
    };
    place_animals(&mut player, &ok_plan, 1, &[]).unwrap();
    assert_eq!(player.pastures[0].quantity, 3);
    assert_eq!(player.pastures[1].quantity, 0);
    validate_player_state(&[0, 0], &[0, 0], 0, &player).unwrap();

    // Breeding birth into the last empty pasture is rejected.
    let bad_birth = BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination: BirthDestination::Pasture(1),
        }],
        before_birth: None,
        e090_plows: 0,
    };
    assert!(bad_birth.apply(&mut player).is_err());

    // Pre-birth rearrangement filling both pastures is rejected.
    let bad_arrange = BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination: BirthDestination::Discard,
        }],
        before_birth: Some(AnimalRearrangement {
            pasture: vec![(0, Some(Animal::Sheep), 2), (1, Some(Animal::Sheep), 1)],
            stables: vec![],
            stable_extras: vec![],
            pet: None,
            cards: vec![],
        }),
        e090_plows: 0,
    };
    assert!(bad_arrange.apply(&mut player).is_err());

    // Swapping all sheep into pasture 1 (leaving pasture 0 empty) and keeping
    // the newborn in pasture 1 (capacity 4) succeeds.
    let good_swap = BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination: BirthDestination::Pasture(1),
        }],
        before_birth: Some(AnimalRearrangement {
            pasture: vec![(0, None, 0), (1, Some(Animal::Sheep), 3)],
            stables: vec![],
            stable_extras: vec![],
            pet: None,
            cards: vec![],
        }),
        e090_plows: 0,
    };
    good_swap.apply(&mut player).unwrap();
    assert_eq!(player.pastures[0].quantity, 0);
    assert_eq!(player.pastures[1].quantity, 4);
    validate_player_state(&[0, 0], &[0, 0], 0, &player).unwrap();

    // Automatic BreedingPlan::simple skips the last empty pasture (0) and
    // places the newborn in the house instead of panicking.
    let simple = BreedingPlan::simple(&player);
    assert_eq!(simple.births.len(), 1);
    assert_eq!(simple.births[0].destination, BirthDestination::Pet);
    simple.apply(&mut player).unwrap();
    assert_eq!(player.pastures[0].quantity, 0);
    assert_eq!(player.pet, Some(Animal::Sheep));
    validate_player_state(&[0, 0], &[0, 0], 0, &player).unwrap();
}

use super::*;

#[test]
fn fence_split_adds_internal_segment_without_removing_outer_fences() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    let original = player.fences.clone();
    assert_eq!(original.len(), 6);
    assert!(split_candidate(&player).is_some());
    build_pastures(&mut player, &[vec![13], vec![14]], None).unwrap();
    assert_eq!(player.pastures.len(), 2);
    assert_eq!(player.fences.len(), 7);
    assert!(original.is_subset(&player.fences));
    assert_eq!(player.supply.wood, 13);
}

#[test]
fn occupied_pasture_split_requires_explicit_conserving_allocation() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    player.pastures[0].animal = Some(Animal::Sheep);
    player.pastures[0].quantity = 3;
    assert!(build_pastures(&mut player, &[vec![13], vec![14]], None).is_err());
    build_pastures(
        &mut player,
        &[vec![13], vec![14]],
        Some(&[
            PastureOccupancy {
                animal: Some(Animal::Sheep),
                quantity: 2,
            },
            PastureOccupancy {
                animal: Some(Animal::Sheep),
                quantity: 1,
            },
        ]),
    )
    .unwrap();
    assert_eq!(player.animal_count(Animal::Sheep), 3);
    assert_eq!(player.fences.len(), 7);
}

#[test]
fn removing_old_fence_during_pasture_extension_is_illegal() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    assert!(build_pastures(&mut player, &[vec![12, 13, 14]], None).is_err());
    // Adjacent new pastures *without* removing fences remain legal.
    build_pastures(&mut player, &[vec![12]], None).unwrap();
    assert_eq!(player.pastures.len(), 2);
}

/// B030 棒杭柵: a perimeter fence spot accepts 2 wood from stock instead
/// of a fence piece and is worth 1 bonus point each (cells 13/14 border 2
/// perimeter edges and 2 ordinary edges).
#[test]
fn b030_palisade_perimeter_fences_cost_two_wood_and_score() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    player.palisade_perimeter_fences = true;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    assert_eq!(player.supply.wood, 11, "3 perimeter x 2 wood + 3 x 1 wood");
    assert_eq!(player.perimeter_fence_wood_substitutions, 3);
}

/// E016 茨の垣根: outer-perimeter fences cost no wood (cells 13/14 keep
/// only their two ordinary edges chargeable).
#[test]
fn e016_free_outer_edge_fences_skip_perimeter_cost() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    player.free_outer_edge_fences = true;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    assert_eq!(
        player.supply.wood, 17,
        "only the 3 non-perimeter edges cost"
    );
    assert_eq!(player.perimeter_fence_wood_substitutions, 0);
}

/// C016 畑の柵: the one-shot flag makes fences bordering a field tile
/// free and is consumed by that fencing action.
#[test]
fn c016_free_field_fences_are_one_shot() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    player.farm[12].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    player.free_field_fences_once = true;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    // Border of the two cells: (15,16)/(16,17)/(15,21) ordinary and
    // (21,22)/(22,23)/(17,23) perimeter; (15,21) borders the field at cell
    // 12 and is free, so 5 of the 6 edges are paid.
    assert_eq!(player.supply.wood, 15);
    assert!(!player.free_field_fences_once, "flag is consumed");
}

/// B038 建設予定地: house-adjacent unused spaces stay locked while any
/// other farm space is unused; non-adjacent spaces stay usable.
#[test]
fn b038_locks_house_adjacent_unused_spaces() {
    let mut player = Player::new(0, 0);
    player.supply.reed = 10;
    player.supply.stone = 10;
    player.supply.wood = 10;
    player.future_building_site = true;
    assert!(crate::cards::future_site_locked(&player, 1));
    assert!(crate::cards::future_site_locked(&player, 6));
    assert!(!crate::cards::future_site_locked(&player, 2));
    assert!(
        plow(&mut player, 1).is_err(),
        "locked space cannot be plowed"
    );
    assert!(
        build_room(&mut player, 1).is_err(),
        "locked space cannot be built"
    );
    build_room(&mut player, 2).unwrap_err();
    // Rooms at 0/5 plus cells 1/6/2/... used: once every other space is
    // used, the last adjacent space unlocks.
    player.future_building_site = false;
    build_room(&mut player, 1).unwrap();
    player.future_building_site = true;
    for cell in player.farm.iter_mut() {
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    assert!(
        !crate::cards::future_site_locked(&player, 6),
        "the last unused adjacent space unlocks when all others are used"
    );
}

/// A040 陶工の中庭: the clay on a space is taken when the space is used.
#[test]
fn a040_clay_is_taken_when_the_space_is_used() {
    let mut player = Player::new(0, 0);
    player.farm[13].clay_tokens = 1;
    plow(&mut player, 13).unwrap();
    assert_eq!(player.supply.clay, 1);
    assert_eq!(player.farm[13].clay_tokens, 0);
}

/// B149 屋外飼育人 pasture helper: exactly 2 spaces, flat 2 wood, and the
/// resulting state passes the state validator.
#[test]
fn b149_build_specified_pasture_charges_flat_two_wood() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 5;
    build_specified_pasture(&mut player, &[13, 14], 2).unwrap();
    assert_eq!(player.supply.wood, 3);
    assert_eq!(player.pastures.len(), 1);
    assert_eq!(player.pastures[0].cells, vec![13, 14]);
    assert_eq!(player.fences.len(), 6);
    crate::model::validate_player_state(&[0u8, 0], &[0u8, 0], 0, &player).unwrap();
}

/// E036 ハーブ園: the state validator rejects an animal placement that
/// leaves no empty pasture while the constraint is active.
#[test]
fn e036_empty_pasture_constraint_is_validated() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    player.must_have_empty_pasture = 1;
    build_pastures(&mut player, &[vec![13, 14]], None).unwrap();
    player.pastures[0].animal = Some(Animal::Sheep);
    player.pastures[0].quantity = 2;
    assert!(
        crate::model::validate_player_state(&[0u8, 0], &[0u8, 0], 0, &player).is_err(),
        "filling the only pasture must violate the herbal garden constraint"
    );
    player.must_have_empty_pasture = 0;
    crate::model::validate_player_state(&[0u8, 0], &[0u8, 0], 0, &player).unwrap();
}

#[test]
fn baking_allocations_reject_duplicate_or_over_cap_ovens() {
    let mut player = Player::new(0, 0);
    player.improvements = [
        Improvement::ClayOven,
        Improvement::StoneOven,
        Improvement::Hearth4,
    ]
    .to_vec();
    player.supply.grain = 6;
    assert!(bake_allocated(
        &mut player,
        &[BakeAllocation {
            improvement: Improvement::ClayOven,
            grain: 2
        }]
    )
    .is_err());
    assert!(bake_allocated(
        &mut player,
        &[
            BakeAllocation {
                improvement: Improvement::ClayOven,
                grain: 1
            },
            BakeAllocation {
                improvement: Improvement::ClayOven,
                grain: 1
            },
        ]
    )
    .is_err());
    assert_eq!(player.supply.grain, 6);
    bake_allocated(
        &mut player,
        &[
            BakeAllocation {
                improvement: Improvement::ClayOven,
                grain: 1,
            },
            BakeAllocation {
                improvement: Improvement::StoneOven,
                grain: 2,
            },
            BakeAllocation {
                improvement: Improvement::Hearth4,
                grain: 3,
            },
        ],
    )
    .unwrap();
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.food, 22);
}

#[test]
fn e165_major_purchase_and_same_count_exchange_award_only_the_owner() {
    for players in 2..=4 {
        let cards = crate::cards::card_set_for_game(players, true);
        let definition = cards.definition("E165").expect("E165 in the standard deal");
        assert!(matches!(
            definition.effects.first(),
            Some(crate::cards::CardEffect::OnPlayGainAnimal {
                animal: Animal::Boar,
                amount: 1
            })
        ));
        for owns_card in [false, true] {
            let mut player = Player::new(0, 0);
            if owns_card {
                player.played_cards.push("E165".into());
            }
            player.supply.clay = 2;
            // Two separate legal housing sites so both grants can be kept.
            player.farm[6].stable = true;
            player.farm[7].stable = true;
            let mut market = vec![Improvement::Fireplace2, Improvement::Hearth4];
            let mut delayed_well = BTreeMap::new();
            let mut well_food = BTreeMap::new();
            for (index, item, mode) in [
                (1, Improvement::Fireplace2, PurchaseMode::Pay),
                (
                    2,
                    Improvement::Hearth4,
                    PurchaseMode::Exchange(Improvement::Fireplace2),
                ),
            ] {
                buy_improvement(
                    &mut player,
                    &mut market,
                    &mut delayed_well,
                    &mut well_food,
                    4,
                    item,
                    PurchaseArgs {
                        instant_bake: 0,
                        allocation: None,
                        mode,
                        substitution_plan: None,
                        card_defs: &cards.definitions,
                        via_minor: false,
                    },
                )
                .unwrap();
                assert_eq!(player.improvements, vec![item]);
                assert_eq!(
                    player.animal_count(Animal::Boar),
                    if owns_card { index } else { 0 }
                );
            }
        }
    }
}

#[test]
fn e165_uses_the_new_fireplace_for_overflow_without_discarding_the_pet() {
    let cards = crate::cards::card_set_for_game(2, true);
    let mut market = vec![
        Improvement::ClayOven,
        Improvement::Fireplace2,
        Improvement::Hearth4,
    ];
    let mut player = Player::new(0, 0);
    player.played_cards.push("E165".into());
    player.pet = Some(Animal::Boar);
    player.supply.clay = 5;
    player.supply.stone = 1;
    let mut delayed_well = BTreeMap::new();
    let mut well_food = BTreeMap::new();
    let outcomes = [
        (Improvement::ClayOven, PurchaseMode::Pay, 0),
        (Improvement::Fireplace2, PurchaseMode::Pay, 2),
        (
            Improvement::Hearth4,
            PurchaseMode::Exchange(Improvement::Fireplace2),
            5,
        ),
    ];
    for (improvement, mode, expected_food) in outcomes {
        buy_improvement(
            &mut player,
            &mut market,
            &mut delayed_well,
            &mut well_food,
            4,
            improvement,
            PurchaseArgs {
                instant_bake: 0,
                allocation: None,
                mode,
                substitution_plan: None,
                card_defs: &cards.definitions,
                via_minor: false,
            },
        )
        .unwrap();
        assert_eq!(player.pet, Some(Animal::Boar));
        assert_eq!(player.animal_count(Animal::Boar), 1);
        assert_eq!(player.supply.food, expected_food);
    }
}

#[test]
fn e165_play_and_major_purchase_share_the_overflow_rule() {
    use crate::cards::CardKind;
    for fire in [false, true] {
        let set = crate::cards::card_set_for_game(2, true);
        let mut occupations = vec!["E165".to_owned()];
        occupations.extend(
            set.definitions
                .iter()
                .filter(|c| c.kind == CardKind::Occupation && c.id != "E165")
                .map(|c| c.id.clone())
                .take(13),
        );
        let minors: Vec<_> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .take(14)
            .collect();
        let hands = (0..2)
            .map(|seat| {
                occupations[seat * 7..(seat + 1) * 7]
                    .iter()
                    .chain(&minors[seat * 7..(seat + 1) * 7])
                    .cloned()
                    .collect()
            })
            .collect();
        let config = crate::model::Config {
            players: 2,
            seed: 2,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
        let player = &mut game.public.players[0];
        player.pet = Some(Animal::Boar);
        player.supply.food = 3;
        if fire {
            player.improvements.push(Improvement::Fireplace2);
            game.public
                .improvement_market
                .retain(|&item| item != Improvement::Fireplace2);
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E165".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
        assert_eq!(game.public.players[0].supply.food, if fire { 5 } else { 3 });
    }
}

#[test]
fn c043_triggers_for_each_purchase_including_fireplace_exchange() {
    let definitions = crate::cards::verified_band_c_cards();
    let card = definitions.iter().find(|card| card.id == "C043").unwrap();
    assert_eq!(card.cost, vec![(Good::Clay, 1), (Good::Reed, 1)]);
    assert_eq!(card.points, 1);
    for owns_card in [false, true] {
        let mut player = Player::new(0, 0);
        if owns_card {
            player.played_cards.push("C043".into());
        }
        player.supply.clay = 2;
        let mut market = vec![Improvement::Fireplace2, Improvement::Hearth4];
        let mut delayed_well = BTreeMap::new();
        let mut well_food = BTreeMap::new();
        for (item, mode) in [
            (Improvement::Fireplace2, PurchaseMode::Pay),
            (
                Improvement::Hearth4,
                PurchaseMode::Exchange(Improvement::Fireplace2),
            ),
        ] {
            buy_improvement(
                &mut player,
                &mut market,
                &mut delayed_well,
                &mut well_food,
                12,
                item,
                PurchaseArgs {
                    instant_bake: 0,
                    allocation: None,
                    mode,
                    substitution_plan: None,
                    card_defs: &definitions,
                    via_minor: false,
                },
            )
            .unwrap();
        }
        if owns_card {
            assert_eq!(player.round_space_deliveries.len(), 2);
            for round in [13, 14] {
                let deliveries = &player.round_space_deliveries[&round];
                assert_eq!(deliveries.len(), 2);
                assert!(deliveries.iter().all(|delivery| {
                    delivery.card_id == "C043"
                        && delivery.payload
                            == crate::model::RoundSpacePayload::Good {
                                good: Good::Food,
                                amount: 1,
                            }
                }));
            }
        } else {
            assert!(player.round_space_deliveries.is_empty());
        }
    }
}

#[test]
fn c043_deliveries_begin_next_round_and_stop_at_game_end() {
    let definitions = crate::cards::verified_band_c_cards();
    let mut player = Player::new(0, 0);
    player.played_cards.push("C043".into());
    schedule_after_major_improvement(&mut player, &definitions, 4);
    assert_eq!(
        player
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![5, 6, 7]
    );
    player.round_space_deliveries.clear();
    schedule_after_major_improvement(&mut player, &definitions, 14);
    assert!(player.round_space_deliveries.is_empty());
}

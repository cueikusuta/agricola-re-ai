use super::*;
use crate::cards::{
    CardDefinition, CardEffect, CardKind, FeedingExchangeOption, PostPlayDestination,
};
use crate::model::{Animal, Cell, Crop, Good, Pasture, Player, Tile};

fn make_player_with_cards(cards: &[&str]) -> Player {
    let mut player = Player::new(0, 0);
    for c in cards {
        player.played_cards.push(c.to_string());
    }
    player
}

fn card_defs() -> Vec<CardDefinition> {
    vec![
        CardDefinition {
            use_limit: None,
            id: "A062".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 1)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 2)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 1,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 3)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 2,
                        receive_animal: false,
                    },
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C055".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Wood, 1)],
                        take_field_grain: false,
                        receive_food: 2,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Clay, 1)],
                        take_field_grain: false,
                        receive_food: 2,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Stone, 1)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 0,
                        receive_animal: false,
                    },
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C059".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 2), (Good::Vegetable, 1)],
            points: 2,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Vegetable, 1)],
                    take_field_grain: false,
                    receive_food: 5,
                    receive_points: 0,
                    receive_animal: false,
                }],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C063".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2), (Good::Clay, 1)],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Grain, 1)],
                    take_field_grain: true,
                    receive_food: 4,
                    receive_points: 2,
                    receive_animal: false,
                }],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "D012".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingGain {
                good: Some(Good::Food),
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "D062".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Grain, 1)],
            points: 1,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 2)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 3)],
                        take_field_grain: false,
                        receive_food: 6,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 4)],
                        take_field_grain: false,
                        receive_food: 9,
                        receive_points: 0,
                        receive_animal: false,
                    },
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "D084".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Vegetable, 1)],
                    take_field_grain: false,
                    receive_food: 0,
                    receive_points: 0,
                    receive_animal: true,
                }],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E153".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Stone, 1)],
                    take_field_grain: false,
                    receive_food: 1,
                    receive_points: 1,
                    receive_animal: false,
                }],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
    ]
}

#[test]
fn a062_exchanges_grain_for_food_and_points() {
    let mut player = make_player_with_cards(&["A062"]);
    player.supply.grain = 3;
    let plan = FeedingPlan {
        a062_grain: 3,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 3);
    assert_eq!(p.card_points, 0);
    assert_eq!(p.bonus_points, 2);
}

#[test]
fn a062_two_grain_exchange_pays_one_point_during_feeding() {
    let mut player = make_player_with_cards(&["A062"]);
    player.supply.grain = 2;
    let plan = FeedingPlan {
        a062_grain: 2,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 3);
    assert_eq!(p.bonus_points, 1);
}

#[test]
fn a062_declines_when_zero() {
    let mut player = make_player_with_cards(&["A062"]);
    player.supply.grain = 3;
    let plan = FeedingPlan {
        a062_grain: 0,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 3);
    assert_eq!(p.supply.food, 0);
}

#[test]
fn a062_fails_when_not_enough_grain() {
    let mut player = make_player_with_cards(&["A062"]);
    player.supply.grain = 1;
    let plan = FeedingPlan {
        a062_grain: 3,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 1);
    assert_eq!(p.supply.food, 0);
}

#[test]
fn a062_fails_when_not_owned() {
    let mut player = make_player_with_cards(&[]);
    player.supply.grain = 3;
    let plan = FeedingPlan {
        a062_grain: 2,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 3);
    assert_eq!(p.supply.food, 0);
}

#[test]
fn c055_converts_wood_clay_stone_to_food() {
    for (give, expected_food) in [(Good::Wood, 2), (Good::Clay, 2), (Good::Stone, 3)] {
        let mut player = make_player_with_cards(&["C055"]);
        player.supply.set(give, 1);
        let plan = FeedingPlan {
            c055_convert: Some(give),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.get(give), 0);
        assert_eq!(p.supply.food, expected_food);
    }
}

#[test]
fn c055_fails_when_not_enough_resource() {
    let mut player = make_player_with_cards(&["C055"]);
    player.supply.wood = 0;
    let plan = FeedingPlan {
        c055_convert: Some(Good::Wood),
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.food, 0);
}

#[test]
fn c059_cooks_vegetable_to_food() {
    let mut player = make_player_with_cards(&["C059"]);
    player.supply.vegetable = 1;
    let plan = FeedingPlan {
        c059_cook: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.supply.food, 5);
}

#[test]
fn c059_fails_when_no_vegetable() {
    let mut player = make_player_with_cards(&["C059"]);
    player.supply.vegetable = 0;
    let plan = FeedingPlan {
        c059_cook: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.supply.food, 0);
}

#[test]
fn c063_indivisible_exchange_succeeds_with_both_grains() {
    let mut player = make_player_with_cards(&["C063"]);
    player.supply.grain = 1;
    player.farm[0] = Cell {
        tile: Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        },
        stable: false,
        stable_animal: None,
        field_stones: 0,
        stable_extra: 0,
        clay_tokens: 0,
        wood_on_room: 0,
    };
    let c063_field_cell = [Some(0)];
    let plan = FeedingPlan {
        c063_brew: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &c063_field_cell, &card_defs())
        .unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 4);
    assert_eq!(p.card_points, 0);
    assert_eq!(p.bonus_points, 2);
}

#[test]
fn c063_indivisible_exchange_restores_field_grain_when_supply_missing() {
    let mut player = make_player_with_cards(&["C063"]);
    player.supply.grain = 0;
    player.farm[0] = Cell {
        tile: Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        },
        stable: false,
        stable_animal: None,
        field_stones: 0,
        stable_extra: 0,
        clay_tokens: 0,
        wood_on_room: 0,
    };
    let c063_field_cell = [Some(0)];
    let plan = FeedingPlan {
        c063_brew: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &c063_field_cell, &card_defs())
        .unwrap();
    let p = &mut players[0];
    // Supply grain missing -> field grain restored, no food/points
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.card_points, 0);
    assert_eq!(
        p.farm[0].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
}

#[test]
fn c063_indivisible_exchange_restores_emptied_field_grain_when_supply_missing() {
    // The field phase took the last grain from the field, clearing its crop to None.
    // When supply grain is missing at feeding, the indivisible exchange fails and the
    // field grain must be restored (crop back to Some(Grain), remaining 1).
    let mut player = make_player_with_cards(&["C063"]);
    player.supply.grain = 0;
    player.farm[0] = Cell {
        tile: Tile::Field {
            crop: None,
            remaining: 0,
        },
        stable: false,
        stable_animal: None,
        field_stones: 0,
        stable_extra: 0,
        clay_tokens: 0,
        wood_on_room: 0,
    };
    let c063_field_cell = [Some(0)];
    let plan = FeedingPlan {
        c063_brew: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &c063_field_cell, &card_defs())
        .unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.card_points, 0);
    assert_eq!(
        p.farm[0].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }
    );
}

#[test]
fn d012_automatic_food_gain() {
    let player = make_player_with_cards(&["D012"]);
    let plan = FeedingPlan::default();
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.food, 1);
}

#[test]
fn d012_preview_and_feeding_preserve_the_same_breeding_pair() {
    let mut actual = Game::new(Config::default());
    actual.replace_card_set(crate::cards::CardSet::new(card_defs()));
    let owner = &mut actual.public.players[0];
    owner.played_cards.push("D012".to_owned());
    owner.supply.food = 3;
    owner.improvements.push(Improvement::Hearth4);
    owner.pet = Some(Animal::Sheep);
    owner.farm[14].stable = true;
    owner.farm[14].stable_animal = Some(Animal::Sheep);
    actual.public.players[1].supply.food = 3;
    let plans = vec![FeedingPlan::default(); 2];
    let mut preview = actual.clone();
    preview.feed_after_fields(&plans).unwrap();
    actual
        .finish_harvest_feeding(&plans, &[None, None])
        .unwrap();
    assert_eq!(preview.public.players, actual.public.players);
    let after = &preview.public.players[0];
    assert_eq!(after.supply.food, 0);
    assert_eq!(after.begging, 0);
    assert_eq!(after.animal_count(Animal::Sheep), 2);
    assert_eq!(BreedingPlan::simple(after).births.len(), 1);
    assert_eq!(preview.public.players[1].begging, 1);
}

#[test]
fn d062_exchanges_grain_for_food() {
    let mut player = make_player_with_cards(&["D062"]);
    player.supply.grain = 4;
    let plan = FeedingPlan {
        d062_grain: 4,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 9);
}

#[test]
fn d062_fails_when_not_enough_grain() {
    let mut player = make_player_with_cards(&["D062"]);
    player.supply.grain = 2;
    let plan = FeedingPlan {
        d062_grain: 3,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.grain, 2);
    assert_eq!(p.supply.food, 0);
}

#[test]
fn d084_converts_vegetable_to_owned_animal() {
    let mut player = make_player_with_cards(&["D084"]);
    player.supply.vegetable = 1;
    // Add a farm cell and pasture with capacity for 2 animals
    player.farm.push(Cell::default());
    let cell_idx = player.farm.len() - 1;
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![cell_idx],
        animal: Some(Animal::Sheep),
        quantity: 1,
    });
    let plan = FeedingPlan {
        d084_animal: Some(Animal::Sheep),
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.pastures[0].quantity, 2);
}

#[test]
fn d084_fails_when_animal_type_not_owned() {
    let mut player = make_player_with_cards(&["D084"]);
    player.supply.vegetable = 1;
    player.farm.push(Cell::default());
    let cell_idx = player.farm.len() - 1;
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![cell_idx],
        animal: Some(Animal::Sheep),
        quantity: 1,
    });
    // Request cow but only own sheep
    let plan = FeedingPlan {
        d084_animal: Some(Animal::Cattle),
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.vegetable, 1); // not consumed
    assert_eq!(p.pastures[0].quantity, 1);
}

#[test]
fn d084_fails_when_no_pasture_room() {
    let mut player = make_player_with_cards(&["D084"]);
    player.supply.vegetable = 1;
    player.farm.push(Cell::default());
    let cell_idx = player.farm.len() - 1;
    // Capacity is 2 for 1 cell, so quantity=2 is at capacity
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![cell_idx],
        animal: Some(Animal::Sheep),
        quantity: 2,
    }); // at capacity
    let plan = FeedingPlan {
        d084_animal: Some(Animal::Sheep),
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.vegetable, 1); // not consumed
}

#[test]
fn d084_e012_uses_compatible_occupied_stable_capacity() {
    let plan = FeedingPlan {
        d084_animal: Some(Animal::Sheep),
        ..Default::default()
    };
    for (bedding, extra, stable_species, expected) in [
        (true, 0, Animal::Sheep, true),
        (false, 0, Animal::Sheep, false),
        (true, 1, Animal::Sheep, false),
        (true, 0, Animal::Boar, false),
    ] {
        let mut player = make_player_with_cards(&["D084"]);
        if bedding {
            player.played_cards.push("E012".to_owned());
        }
        player.supply.vegetable = 1;
        player.pet = Some(Animal::Sheep);
        player.farm[3].stable = true;
        player.farm[3].stable_animal = Some(stable_species);
        player.farm[3].stable_extra = extra;
        let before = player.animal_count(Animal::Sheep);
        let mut players = [player];
        execute_harvest_feeding_exchanges(
            &mut players,
            std::slice::from_ref(&plan),
            &[None],
            &card_defs(),
        )
        .unwrap();
        let owner = &players[0];
        assert_eq!(owner.supply.vegetable, 1 - u32::from(expected));
        assert_eq!(
            owner.animal_count(Animal::Sheep),
            before + u32::from(expected)
        );
        assert_eq!(owner.farm[3].stable_animal, Some(stable_species));
        assert_eq!(owner.farm[3].stable_extra, extra + u32::from(expected));
    }
}

#[test]
fn d084_e012_preserves_existing_empty_stable_priority() {
    let mut player = make_player_with_cards(&["D084", "E012"]);
    player.supply.vegetable = 1;
    player.farm[3].stable = true;
    player.farm[3].stable_animal = Some(Animal::Sheep);
    player.farm[4].stable = true;
    let plan = FeedingPlan {
        d084_animal: Some(Animal::Sheep),
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let owner = &players[0];
    assert_eq!(owner.supply.vegetable, 0);
    assert_eq!(owner.farm[3].stable_extra, 0);
    assert_eq!(owner.farm[4].stable_animal, Some(Animal::Sheep));
    assert_eq!(owner.animal_count(Animal::Sheep), 2);
}

/// E153 石の彫刻家: 1 stone -> 1 food + 1 bonus point, exactly once per
/// harvest (spec case E153-normal: stone -1, food +1, bonus_points +1).
#[test]
fn e153_exchanges_one_stone_for_food_and_bonus_point() {
    let mut player = make_player_with_cards(&["E153"]);
    player.supply.stone = 2;
    let plan = FeedingPlan {
        e153_stone_exchange: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.stone, 1, "exactly one stone is paid");
    assert_eq!(p.supply.food, 1, "the exchange grants 1 food");
    assert_eq!(p.bonus_points, 1, "the exchange grants 1 bonus point");
    assert_eq!(p.card_points, 0, "E153 grants no card points");
}

/// E153 declined (spec case E153-declined): nothing is paid or granted.
#[test]
fn e153_declined_changes_nothing() {
    let mut player = make_player_with_cards(&["E153"]);
    player.supply.stone = 2;
    let plan = FeedingPlan::default();
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.stone, 2);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.bonus_points, 0);
}

// ---------------- E085 皮なめし職人 (Master Tanner) gameplay ----------------

/// Builds a feeding scenario: `rooms` physical rooms, `family` adults,
/// a Hearth4 (boar -> 3 food, cattle -> 4 food) and `boars`/`cattle` in
/// one unfenced pasture each (Hearth4 has no upper bound on herd size
/// feeding, and pastures with a single species keep the counts simple).
fn e085_player(rooms: usize, family: usize, boars: u32, cattle: u32) -> Player {
    let mut player = make_player_with_cards(&["E085"]);
    player.improvements.push(Improvement::Hearth4);
    player.family = family as u8;
    // Player::new pre-builds rooms at cells 0 and 5; reset every tile so
    // the room count is exactly `rooms`.
    for cell in player.farm.iter_mut() {
        cell.tile = Tile::Empty;
    }
    for cell in player.farm.iter_mut().take(rooms) {
        cell.tile = Tile::Room;
    }
    if boars > 0 {
        player.pastures.push(Pasture {
            id: 1,
            cells: vec![10],
            animal: Some(Animal::Boar),
            quantity: boars,
        });
    }
    if cattle > 0 {
        player.pastures.push(Pasture {
            id: 2,
            cells: vec![11],
            animal: Some(Animal::Cattle),
            quantity: cattle,
        });
    }
    player
}

/// Spec case E085-normal: rooms=2, one boar conversion places 1 food on
/// the card; 1 != 2 so the card is not a room yet.
#[test]
fn e085_normal_places_one_food_per_boar_conversion() {
    // family 1 owes 2; Hearth4 converts the single boar into 3 food, of
    // which 1 goes onto the card and 2 pay the meals.
    let mut player = e085_player(2, 1, 1, 0);
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.e085_food_on_card, 1, "one conversion, one food");
    assert_eq!(player.supply.food, 0, "the remaining yield paid the meals");
    assert_eq!(player.begging, 0);
    assert!(!player.e085_counts_as_room(), "1 food != 2 rooms");
    assert_eq!(
        player.housing_capacity(),
        2,
        "no card room below the threshold"
    );
    assert_eq!(player.animal_count(Animal::Boar), 0);
}

/// Spec case E085-becomes-room: with 1 food already on the card, one
/// cattle conversion reaches 2 == rooms and the card becomes a room for
/// 1 person.
#[test]
fn e085_becomes_room_when_food_reaches_the_room_count() {
    let mut player = e085_player(2, 1, 0, 1);
    player.e085_food_on_card = 1;
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(
        player.e085_food_on_card, 2,
        "setup 1 + one cattle conversion"
    );
    assert!(player.e085_counts_as_room(), "2 food == 2 rooms");
    assert_eq!(
        player.housing_capacity(),
        3,
        "the card adds one person slot to the two rooms"
    );
}

/// Spec case E085-boar-only: rooms=3 and two boar conversions leave the
/// card at 2 food — still below the threshold.
#[test]
fn e085_boar_only_stays_below_a_three_room_threshold() {
    // family 2 owes 4; each Hearth4 boar yields 3, of which 1 goes onto
    // the card, so both boars are consumed (the pair is eaten in the
    // non-preserve pass).
    let mut player = e085_player(3, 2, 2, 0);
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.e085_food_on_card, 2, "two conversions, two food");
    assert_eq!(player.supply.food, 0);
    assert_eq!(player.begging, 0);
    assert!(!player.e085_counts_as_room(), "2 food != 3 rooms");
    assert_eq!(player.housing_capacity(), 3);
}

/// Spec case E085-cattle-only: rooms=1, one cattle conversion places 1
/// food and the card immediately becomes the room for a second person.
#[test]
fn e085_cattle_only_reaches_a_one_room_threshold() {
    let mut player = e085_player(1, 1, 0, 1);
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.e085_food_on_card, 1);
    assert!(player.e085_counts_as_room(), "1 food == 1 room");
    assert_eq!(player.housing_capacity(), 2, "one room + the card room");
}

/// Sheep conversions are not printed on E085: they place nothing.
#[test]
fn e085_ignores_sheep_conversions() {
    let mut player = make_player_with_cards(&["E085"]);
    player.improvements.push(Improvement::Hearth4);
    player.family = 2;
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![10],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.e085_food_on_card, 0, "sheep are not boar/cattle");
    assert!(!player.e085_counts_as_room());
}

/// Placements stop at the threshold: with the card already at the room
/// count, further conversions place nothing, and building more rooms
/// re-opens the allowance (the BGA wiki reading) while the live room
/// check drops the card out of the housing count until it re-reaches.
#[test]
fn e085_placements_cap_at_the_threshold_and_resume_after_building() {
    // family 3 owes 6 per feed so both boars convert every time and the
    // StoredFood pass never shorts the second conversion.
    let mut player = e085_player(2, 3, 2, 0);
    player.e085_food_on_card = 2;
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(
        player.e085_food_on_card, 2,
        "at the threshold nothing more is placed"
    );
    assert!(player.e085_counts_as_room());

    // Two more physical rooms: food (2) != rooms (4), the card stops
    // being a room, and the next two conversions may place again.
    player.farm[2].tile = Tile::Room;
    player.farm[3].tile = Tile::Room;
    assert!(!player.e085_counts_as_room(), "2 food != 4 rooms");
    assert_eq!(player.housing_capacity(), 4, "only the four rooms count");
    player.pastures.push(Pasture {
        id: 3,
        cells: vec![12],
        animal: Some(Animal::Boar),
        quantity: 2,
    });
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(
        player.e085_food_on_card, 4,
        "the allowance reopened up to the new room count"
    );
    assert!(player.e085_counts_as_room(), "4 food == 4 rooms");
    assert_eq!(player.housing_capacity(), 5);
}

/// Without E085 in play the conversions place nothing anywhere.
#[test]
fn e085_without_the_card_no_food_is_tracked() {
    let mut player = make_player_with_cards(&[]);
    player.improvements.push(Improvement::Hearth4);
    player.family = 1;
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![10],
        animal: Some(Animal::Boar),
        quantity: 1,
    });
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.e085_food_on_card, 0);
    assert_eq!(
        player.supply.food, 1,
        "3 food yield - 2 owed stays in supply"
    );
    assert_eq!(player.begging, 0);
}

fn e142_game(owner: bool, wood: u32, grain: u32) -> Game {
    let mut game =
        Game::with_cards(Config::default(), crate::cards::card_set_for_game(2, true)).unwrap();
    game.public.round = 4;
    let player = &mut game.public.players[0];
    if owner {
        player.played_cards.push("E142".into());
    }
    player.supply.wood = wood;
    player.supply.grain = grain;
    game
}

#[test]
fn e142_harvest_exchange_types_caps_and_ownership() {
    use crate::harvest_conversion_ops::SmugglerExchange::{GrainForStone, WoodForGrain};
    for (choices, expect) in [
        (vec![WoodForGrain, GrainForStone], (1, 1, 1)),
        (vec![WoodForGrain, WoodForGrain], (0, 3, 0)),
        (vec![GrainForStone], (2, 0, 1)),
    ] {
        let mut game = e142_game(true, 2, 1);
        game.apply_e142_feeding_choices(&[
            FeedingPlan {
                e142_exchanges: choices,
                ..Default::default()
            },
            FeedingPlan::default(),
        ])
        .unwrap();
        let stock = &game.public.players[0].supply;
        assert_eq!((stock.wood, stock.grain, stock.stone), expect);
    }

    for (owner, choices) in [
        (false, vec![WoodForGrain]),
        (true, vec![GrainForStone, WoodForGrain]),
        (true, vec![WoodForGrain; 3]),
    ] {
        let mut game = e142_game(owner, 1, 0);
        let stock = game.public.players[0].supply.clone();
        let plan = FeedingPlan {
            e142_exchanges: choices,
            ..Default::default()
        };
        if plan.e142_exchanges.len() == 3 {
            assert!(plan.validate().is_err());
        }
        assert!(game
            .apply_e142_feeding_choices(&[plan, FeedingPlan::default()])
            .is_err());
        assert_eq!(game.public.players[0].supply, stock);
    }
}

/// E153 without the stone (spec case E153-no-stone): the request resolves
/// to nothing — never a partial exchange (no food, no point), and still no
/// error, matching the best-effort contract of every feeding exchange.
#[test]
fn e153_without_stone_is_a_no_op() {
    let mut player = make_player_with_cards(&["E153"]);
    player.supply.stone = 0;
    let plan = FeedingPlan {
        e153_stone_exchange: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.bonus_points, 0);
}

/// E153 is owner-only: the flag does nothing for a player who does not
/// have the card in play.
#[test]
fn e153_requires_the_card() {
    let mut player = make_player_with_cards(&[]);
    player.supply.stone = 2;
    let plan = FeedingPlan {
        e153_stone_exchange: true,
        ..Default::default()
    };
    let mut players = [player];
    execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
    let p = &mut players[0];
    assert_eq!(p.supply.stone, 2);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.bonus_points, 0);
}

/// C034 ナピアグラス培養機 (spec case C034-harvest-exchange-reed): the
/// owner pays exactly 1 reed for 1 earned bonus point, at most once per
/// harvest (「ちょうど葦1」…「ボーナス1点」).
#[test]
fn c034_exchanges_one_reed_for_one_bonus_point_after_the_harvest() {
    let plan = FeedingPlan {
        c034_reed_exchange: true,
        ..Default::default()
    };
    let mut players = [make_player_with_cards(&["C034"])];
    players[0].supply.reed = 2;
    apply_c034_post_harvest_exchange(&mut players, std::slice::from_ref(&plan)).unwrap();
    let p = &players[0];
    assert_eq!(p.supply.reed, 1);
    assert_eq!(p.card_points, 0, "C034 grants no printed points");
    assert_eq!(p.bonus_points, 1);

    // Frequency per_harvest: the NEXT harvest may exchange again.
    let mut players = [make_player_with_cards(&["C034"])];
    players[0].supply.reed = 2;
    players[0].bonus_points = 1;
    apply_c034_post_harvest_exchange(&mut players, &[plan]).unwrap();
    assert_eq!(players[0].supply.reed, 1);
    assert_eq!(players[0].bonus_points, 2);
}

/// Spec case C034-harvest-no-reed: without the reed the request resolves
/// to nothing, never a partial payment.
#[test]
fn c034_without_reed_resolves_to_nothing() {
    let plan = FeedingPlan {
        c034_reed_exchange: true,
        ..Default::default()
    };
    let mut players = [make_player_with_cards(&["C034"])];
    apply_c034_post_harvest_exchange(&mut players, &[plan]).unwrap();
    assert_eq!(players[0].supply.reed, 0);
    assert_eq!(players[0].bonus_points, 0);
}

/// A declined plan (the default) and a plan for a non-owner both resolve
/// to nothing.
#[test]
fn c034_declined_plan_and_non_owner_change_nothing() {
    let mut players = [make_player_with_cards(&["C034"])];
    players[0].supply.reed = 2;
    apply_c034_post_harvest_exchange(&mut players, &[FeedingPlan::default()]).unwrap();
    assert_eq!(players[0].supply.reed, 2);
    assert_eq!(players[0].bonus_points, 0);

    let plan = FeedingPlan {
        c034_reed_exchange: true,
        ..Default::default()
    };
    let mut players = [make_player_with_cards(&[])];
    players[0].supply.reed = 2;
    apply_c034_post_harvest_exchange(&mut players, &[plan]).unwrap();
    assert_eq!(players[0].supply.reed, 2);
    assert_eq!(players[0].bonus_points, 0);
}

/// The exchange is wired to the printed 「収穫の後すぐに」 window: a full
/// harvest run resolves it after the end-of-harvest tail, for every
/// owner who asked, without pausing the harvest window.
#[test]
fn c034_plan_fires_after_the_harvest_tail_in_a_full_game_harvest() {
    let mut game = Game::new(Config::default());
    game.public.players[0].played_cards.push("C034".to_owned());
    game.public.players[0].supply.reed = 2;
    game.public.players[1].played_cards.push("C034".to_owned());
    game.public.players[1].supply.reed = 1;
    let plan = FeedingPlan {
        c034_reed_exchange: true,
        ..Default::default()
    };
    let plans = vec![plan, FeedingPlan::default()];
    let breeding: Vec<BreedingPlan> = game
        .public
        .players
        .iter()
        .map(BreedingPlan::simple)
        .collect();
    game.run_harvest_from_stage(
        crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
        &plans,
        &breeding,
        None,
        false,
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.reed, 1);
    assert_eq!(game.public.players[0].bonus_points, 1);
    // Seat 1 declined (default plan).
    assert_eq!(game.public.players[1].supply.reed, 1);
    assert_eq!(game.public.players[1].bonus_points, 0);
    assert!(
        game.pending.is_none(),
        "the C034 exchange must not pause the harvest window"
    );
}

/// C108 居候 (Layabout): the armed owner takes no part in the feeding
/// phase — no D012 automatic gain and no A062 exchange — while the other
/// player's feeding phase resolves normally.
#[test]
fn c108_skipped_owner_is_out_of_feeding_exchanges_and_automatic_gains() {
    let mut skipped = make_player_with_cards(&["D012", "A062"]);
    skipped.c108_next_harvest_skip.arm();
    skipped.supply.grain = 3;
    let mut other = make_player_with_cards(&["D012", "A062"]);
    other.supply.grain = 2;
    let plans = vec![
        FeedingPlan {
            a062_grain: 3,
            ..Default::default()
        },
        FeedingPlan {
            a062_grain: 2,
            ..Default::default()
        },
    ];
    let mut players = [skipped, other];
    execute_harvest_feeding_exchanges(&mut players, &plans, &[None, None], &card_defs()).unwrap();
    let p = &players[0];
    assert_eq!(
        p.supply.food, 0,
        "no D012 automatic gain may fire during a skipped harvest"
    );
    assert_eq!(
        p.supply.grain, 3,
        "no A062 exchange may run during a skipped harvest"
    );
    assert_eq!(p.bonus_points, 0);
    let q = &players[1];
    assert_eq!(
        q.supply.food, 4,
        "the other player's feeding phase resolves normally: D012 grants 1 food and the A062 exchange adds 3"
    );
    assert_eq!(q.supply.grain, 0);
    assert_eq!(q.bonus_points, 1);
}

/// C108 居候: the feeding preview (`feed_after_fields`) must also keep the
/// armed owner out of the automatic gains — the preview feeds breeding
/// decisions, and granting D012 food to a player whose harvest is skipped
/// would corrupt them.
#[test]
fn c108_skipped_owner_is_out_of_the_feeding_preview_automatic_gains() {
    let mut game = Game::new(Config::default());
    game.replace_card_set(crate::cards::CardSet::new(card_defs()));
    let owner = &mut game.public.players[0];
    owner.played_cards.push("D012".to_owned());
    owner.c108_next_harvest_skip.arm();
    owner.supply.food = 3;
    owner.improvements.push(Improvement::Hearth4);
    owner.pet = Some(Animal::Sheep);
    owner.farm[14].stable = true;
    owner.farm[14].stable_animal = Some(Animal::Sheep);
    game.public.players[1].supply.food = 3;
    let plans = vec![FeedingPlan::default(); 2];
    let mut preview = game.clone();
    preview.feed_after_fields(&plans).unwrap();
    let after = &preview.public.players[0];
    assert_eq!(
        after.supply.food, 3,
        "the skipped owner neither gains D012 food nor pays for meals"
    );
    assert_eq!(after.begging, 0);
    let other = &preview.public.players[1];
    assert_eq!(
        other.supply.food, 0,
        "the other player's preview feeding runs normally"
    );
    assert_eq!(other.begging, 1);
}

/// C108 居候: a skipped harvest has no breeding phase for the owner, so
/// the E083 牧人の笛 breeding-phase-start grant is not judged for them
/// while the other player still gains their sheep; the flag is consumed
/// and the next harvest grants normally again.
#[test]
fn c108_skips_the_breeding_phase_start_grant_then_recovers() {
    let defs = vec![CardDefinition {
        use_limit: None,
        id: "E083".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                animal: Animal::Sheep,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }];
    let mut game = Game::new(Config::default());
    game.replace_card_set(crate::cards::CardSet::new(defs));
    let owner = &mut game.public.players[0];
    owner.played_cards.push("E083".to_owned());
    // An unfenced stable (a stable on an Empty cell) without an animal.
    owner.farm[14].stable = true;
    owner.c108_next_harvest_skip.arm();
    let other = &mut game.public.players[1];
    other.played_cards.push("E083".to_owned());
    other.farm[14].stable = true;

    let mut breeding = Vec::new();
    for player in &game.public.players {
        breeding.push(BreedingPlan::simple(player));
    }
    game.run_harvest_from_stage(
        crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
        &[FeedingPlan::default(), FeedingPlan::default()],
        &breeding,
        None,
        false,
    )
    .unwrap();
    assert_eq!(
        game.public.players[0].animal_count(Animal::Sheep),
        0,
        "C108 skips the owner's breeding phase, so no E083 grant may be judged"
    );
    assert_eq!(
        game.public.players[1].farm[14].stable_animal,
        Some(Animal::Sheep),
        "the other player's breeding-phase-start grant resolves normally"
    );
    assert!(
        !game.public.players[0].c108_next_harvest_skip.armed,
        "the skip must be consumed by the harvest"
    );

    // Subsequent harvest: the owner participates normally again and the
    // E083 grant resolves for them.
    let mut breeding = Vec::new();
    for player in &game.public.players {
        breeding.push(BreedingPlan::simple(player));
    }
    game.run_harvest_from_stage(
        crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
        &[FeedingPlan::default(), FeedingPlan::default()],
        &breeding,
        None,
        false,
    )
    .unwrap();
    assert_eq!(
        game.public.players[0].farm[14].stable_animal,
        Some(Animal::Sheep),
        "the next harvest is not skipped: the E083 grant resolves for the owner"
    );
}

#[test]
fn d084_real_feeding_exchange_uses_c089_same_species_residual_capacity() {
    use crate::breeding::{BirthChoice, BirthDestination};
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::Space;

    let set = card_set_for_game(2, true);
    let mut game = (1..=20000)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: true,
                },
                set.clone(),
            )
            .unwrap();
            (game.public.start_player == 0
                && game.cards.hands[0].iter().any(|id| id == "C089")
                && game.cards.hands[0].iter().any(|id| id == "D084"))
            .then_some(game)
        })
        .expect("ordinary two-player starting hand with C089 and D084");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C089".into(),
        },
    );
    work(&mut game, 1, Space::ClayPit, Detail::None);
    let stable = game.public.players[0]
        .farm
        .iter()
        .position(|cell| cell.stable)
        .unwrap();
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D084".into(),
        },
    );
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(
        game.public.players[0].farm[stable].stable_animal,
        Some(Animal::Sheep)
    );
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);

    for round in 3..=7 {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.round, 8);

    // Actual acquired sheep leave a slot or fill the C089 stable. The
    // feeding exchange must spend exactly one vegetable only if accepted
    // and the selected species can legally be housed.
    for (market_sheep, choice, expected_paid) in [
        (1, Some(Animal::Sheep), true),
        (1, None, false),
        (2, Some(Animal::Sheep), false),
        (1, Some(Animal::Boar), false),
    ] {
        let mut branch = game.clone();
        let pile = branch.public.animal_accumulations[&Space::SheepMarket];
        assert!(pile >= market_sheep);
        let mut plan = AnimalPlan::discard_all(Animal::Sheep, pile - market_sheep);
        plan.to_stables = vec![stable; market_sheep as usize];
        work(&mut branch, 0, Space::SheepMarket, Detail::Animals(plan));
        work(&mut branch, 1, Space::Fishing, Detail::None);
        work(&mut branch, 0, Space::DayLaborer, Detail::None);
        work(&mut branch, 1, Space::ClayPit, Detail::None);
        assert_eq!(branch.public.round, 9);
        work(&mut branch, 0, Space::VegetableSeeds, Detail::None);
        work(&mut branch, 1, Space::Fishing, Detail::None);
        work(&mut branch, 0, Space::DayLaborer, Detail::None);

        let owner = &branch.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == "D084"));
        assert!(owner.supply.food >= 4);
        assert_eq!(owner.supply.vegetable, 1);
        assert_eq!(owner.farm[stable].stable_extra, market_sheep);
        assert_eq!(
            d084_placeable_animals(owner),
            if market_sheep == 1 {
                vec![Animal::Sheep]
            } else {
                vec![]
            }
        );
        let feeding = vec![
            FeedingPlan {
                d084_animal: choice,
                ..FeedingPlan::default()
            },
            FeedingPlan::default(),
        ];
        let breeding = vec![
            BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Discard,
                }],
                before_birth: None,
                e090_plows: 0,
            },
            BreedingPlan::simple(&branch.public.players[1]),
        ];
        branch
            .apply_with_plans(
                Action {
                    space: Space::ClayPit,
                    detail: Detail::None,
                },
                Some(feeding),
                Some(breeding),
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert_eq!(branch.public.round, 10);
        let owner = &branch.public.players[0];
        assert_eq!(owner.supply.vegetable, 1 - u32::from(expected_paid));
        assert_eq!(
            owner.animal_count(Animal::Sheep),
            1 + market_sheep + u32::from(expected_paid)
        );
        assert_eq!(
            owner.farm[stable].stable_extra,
            market_sheep + u32::from(expected_paid)
        );
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        assert!(owner.pet.is_none());
        let loaded = Game::load_json(&branch.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, branch.public);
        assert_eq!(loaded.state_hash(), branch.state_hash());
    }
}

//! Scenario tests for the card-stacking & heterogeneous token placement/retrieval
//! shared foundation and its 9 applied cards:
//! A102 (Grocer), A144 (Sequestrator), B083 (Muddy Puddles), C081 (Material Hub),
//! D114 (Seed Trader), D124 (Emissary), D126 (Field Cultivator),
//! D156 (Retail Dealer), and E040 (Bee Statue).

use agricola_re_ai::card_stack::{CardStackKey, CardStackToken};
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardDefinition, CardSet,
};
use agricola_re_ai::engine::{Action, Detail, FreeAction};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Good, Space, Tile};

fn all_stack_cards() -> Vec<CardDefinition> {
    let mut defs = Vec::new();
    defs.extend(verified_band_a_cards());
    defs.extend(verified_band_b_cards());
    defs.extend(verified_band_c_cards());
    defs.extend(verified_band_d_cards());
    defs.extend(verified_band_e_cards());
    defs
}

fn reveal_round_card(game: &mut Game, card: agricola_re_ai::model::RoundCard) {
    if !game.public.revealed.contains(&card) {
        if let Some(pos) = game.hidden_round_deck.iter().position(|c| *c == card) {
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
    }
}

fn reset_round_spaces(game: &mut Game) {
    game.public.used.clear();
    game.public.space_occupants.clear();
    game.public.space_occupant_owner.clear();
    game.public.first_non_accum_space_used = None;
    game.public.workers_placed.fill(0);
}

fn game_with_card(players: usize, card_id: &str) -> Game {
    let def = all_stack_cards()
        .into_iter()
        .find(|d| d.id == card_id)
        .unwrap_or_else(|| panic!("card {card_id} not found in verified band cards"));
    let mut definitions = vec![def];
    for i in 0..(players * 7) {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("FILLER_OCC_{i}"),
            kind: agricola_re_ai::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("FILLER_MIN_{i}"),
            kind: agricola_re_ai::cards::CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
        });
    }
    let card_set = CardSet { definitions };
    let config = Config {
        seed: 42,
        additional_action_space_enabled: false,
        players,
    };
    let mut game = Game::with_cards(config, card_set).expect("game creation");
    // Put the target card into player 0's hand cleanly while preserving hand counts.
    if !game.cards.hands[0].iter().any(|id| id == card_id) {
        let mut removed = false;
        let (first, rest) = game.cards.hands.split_at_mut(1);
        for hand in rest {
            if let Some(pos) = hand.iter().position(|id| id == card_id) {
                hand.remove(pos);
                let swap = first[0].pop().unwrap();
                hand.push(swap);
                removed = true;
                break;
            }
        }
        if !removed {
            if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
                game.cards.undealt.remove(pos);
                let swap = game.cards.hands[0].pop().unwrap();
                game.cards.undealt.push(swap);
            }
        }
        game.cards.hands[0].push(card_id.to_owned());
    }
    game.public.active_player = 0;
    game
}

#[test]
fn a102_grocer_lifo_buy_order_and_exhaustion() {
    let mut game = game_with_card(2, "A102");
    game.public.players[0].supply.food = 10;

    // Play A102 via Lessons.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A102".to_owned(),
        },
    })
    .expect("play A102");

    let key = CardStackKey::new(0, "A102");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(8));
    assert_eq!(
        game.public
            .card_stacks
            .get(&key)
            .and_then(|s| s.peek().ok()),
        Some(&CardStackToken::Good(Good::Wood))
    );

    // Expected top-to-bottom consumption order:
    // wood, grain, reed, stone, vegetable, clay, reed, vegetable.
    let expected = [
        Good::Wood,
        Good::Grain,
        Good::Reed,
        Good::Stone,
        Good::Vegetable,
        Good::Clay,
        Good::Reed,
        Good::Vegetable,
    ];
    for good in expected {
        let before_food = game.public.players[0].supply.food;
        let before_good = game.public.players[0].supply.get(good);
        game.apply_free(
            0,
            FreeAction::TakeTopFromCardStack {
                card_id: "A102".to_owned(),
            },
        )
        .expect("buy top good from A102");
        assert_eq!(game.public.players[0].supply.food, before_food - 1);
        assert_eq!(game.public.players[0].supply.get(good), before_good + 1);
    }

    // Stack should be removed once exhausted, and further purchases fail.
    assert!(!game.public.card_stacks.contains_key(&key));
    assert!(game
        .apply_free(
            0,
            FreeAction::TakeTopFromCardStack {
                card_id: "A102".to_owned(),
            },
        )
        .is_err());
    game.validate().expect("valid state after A102 exhaustion");
}

#[test]
fn b083_muddy_puddles_animal_and_food_lifo() {
    let mut game = game_with_card(2, "B083");
    game.public.players[0].supply.clay = 7; // 2 to play + 5 to pop all 5 items
    game.public.players[0].supply.wood = 12;

    // Build 3 separate 1-cell pastures on player 0's farm so sheep, cattle, and boar
    // can all be accommodated when popped.
    reveal_round_card(&mut game, agricola_re_ai::model::RoundCard::Fencing);
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2], vec![3], vec![4]],
        },
    })
    .expect("fence 3 pastures");

    // Advance back to player 0 and play B083 via MeetingPlace.
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B083".to_owned(),
        },
    })
    .expect("play B083");

    let key = CardStackKey::new(0, "B083");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(5));

    // Pop 1: Sheep
    let sheep_before = game.public.players[0].animal_count(Animal::Sheep);
    game.apply_free(
        0,
        FreeAction::TakeTopFromCardStack {
            card_id: "B083".to_owned(),
        },
    )
    .expect("pop sheep");
    assert_eq!(
        game.public.players[0].animal_count(Animal::Sheep),
        sheep_before + 1
    );

    // Pop 2: Food
    let food_before = game.public.players[0].supply.food;
    game.apply_free(
        0,
        FreeAction::TakeTopFromCardStack {
            card_id: "B083".to_owned(),
        },
    )
    .expect("pop food 1");
    assert_eq!(game.public.players[0].supply.food, food_before + 1);

    // Pop 3: Cattle
    let cattle_before = game.public.players[0].animal_count(Animal::Cattle);
    game.apply_free(
        0,
        FreeAction::TakeTopFromCardStack {
            card_id: "B083".to_owned(),
        },
    )
    .expect("pop cattle");
    assert_eq!(
        game.public.players[0].animal_count(Animal::Cattle),
        cattle_before + 1
    );

    // Pop 4: Food
    let food_before = game.public.players[0].supply.food;
    game.apply_free(
        0,
        FreeAction::TakeTopFromCardStack {
            card_id: "B083".to_owned(),
        },
    )
    .expect("pop food 2");
    assert_eq!(game.public.players[0].supply.food, food_before + 1);

    // Pop 5: Boar
    let boar_before = game.public.players[0].animal_count(Animal::Boar);
    game.apply_free(
        0,
        FreeAction::TakeTopFromCardStack {
            card_id: "B083".to_owned(),
        },
    )
    .expect("pop boar");
    assert_eq!(
        game.public.players[0].animal_count(Animal::Boar),
        boar_before + 1
    );

    assert!(!game.public.card_stacks.contains_key(&key));
    game.validate().expect("valid state after B083 exhaustion");
}

#[test]
fn e040_bee_statue_day_laborer_lifo_pops() {
    let mut game = game_with_card(2, "E040");
    game.public.players[0].supply.clay = 2;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E040".to_owned(),
        },
    })
    .expect("play E040");

    let key = CardStackKey::new(0, "E040");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(5));

    // Using a non-DayLaborer space must not pop the stack.
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("use GrainSeeds");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(5));

    // Using DayLaborer pops top-to-bottom: grain, stone, grain, stone, vegetable.
    let expected = [
        Good::Grain,
        Good::Stone,
        Good::Grain,
        Good::Stone,
        Good::Vegetable,
    ];
    for good in expected {
        reset_round_spaces(&mut game);
        game.public.active_player = 0;
        let before = game.public.players[0].supply.get(good);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("use DayLaborer");
        assert_eq!(game.public.players[0].supply.get(good), before + 1);
    }

    assert!(!game.public.card_stacks.contains_key(&key));
    game.validate().expect("valid state after E040 exhaustion");
}

#[test]
fn d126_field_cultivator_harvest_field_pops_lifo() {
    let mut game = game_with_card(2, "D126");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D126".to_owned(),
        },
    })
    .expect("play D126");

    let key = CardStackKey::new(0, "D126");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(7));

    // Give player 0 two planted fields (1 grain, 1 vegetable).
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };

    let wood_before = game.public.players[0].supply.wood;
    let clay_before = game.public.players[0].supply.clay;

    // Trigger harvest field phase for 2 harvested field tiles -> pops top 2: Wood, Clay.
    agricola_re_ai::card_events::dispatch_harvest_field_card_stacks(
        &game.card_set,
        0,
        2,
        &mut game.public.players,
        &mut game.public.card_stacks,
    )
    .expect("dispatch harvest field card stacks");

    assert_eq!(game.public.players[0].supply.wood, wood_before + 1);
    assert_eq!(game.public.players[0].supply.clay, clay_before + 1);
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(5));

    // Zero harvested fields pops nothing.
    agricola_re_ai::card_events::dispatch_harvest_field_card_stacks(
        &game.card_set,
        0,
        0,
        &mut game.public.players,
        &mut game.public.card_stacks,
    )
    .expect("zero harvested fields");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(5));

    // Harvesting 10 fields drains the remaining 5 (Reed, Stone, Reed, Clay, Wood) and removes the stack.
    let reed_before = game.public.players[0].supply.reed;
    let stone_before = game.public.players[0].supply.stone;
    let clay_mid = game.public.players[0].supply.clay;
    let wood_mid = game.public.players[0].supply.wood;
    agricola_re_ai::card_events::dispatch_harvest_field_card_stacks(
        &game.card_set,
        0,
        10,
        &mut game.public.players,
        &mut game.public.card_stacks,
    )
    .expect("drain remaining 5");
    assert_eq!(game.public.players[0].supply.reed, reed_before + 2);
    assert_eq!(game.public.players[0].supply.stone, stone_before + 1);
    assert_eq!(game.public.players[0].supply.clay, clay_mid + 1);
    assert_eq!(game.public.players[0].supply.wood, wood_mid + 1);
    assert!(!game.public.card_stacks.contains_key(&key));
    game.validate().expect("valid state after D126 exhaustion");
}

#[test]
fn a144_sequestrator_non_retroactive_and_cross_player_claim() {
    let mut game = game_with_card(3, "A144");
    // Player 1 already has 3 pastures BEFORE A144 is played (must NOT retroactively claim).
    game.public.players[1].supply.wood = 12;
    reveal_round_card(&mut game, agricola_re_ai::model::RoundCard::Fencing);
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2], vec![3], vec![4]],
        },
    })
    .expect("P1 fences 3 pastures before A144");

    let p1_reed_before = game.public.players[1].supply.reed;

    // Player 0 plays A144.
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A144".to_owned(),
        },
    })
    .expect("P0 plays A144");

    let key = CardStackKey::new(0, "A144");
    assert_eq!(
        game.public
            .card_stacks
            .get(&key)
            .map(|s| s.count(&CardStackToken::Good(Good::Reed))),
        Some(3)
    );
    assert_eq!(
        game.public
            .card_stacks
            .get(&key)
            .map(|s| s.count(&CardStackToken::Good(Good::Clay))),
        Some(4)
    );
    // P1 did NOT retroactively receive 3 reed.
    assert_eq!(game.public.players[1].supply.reed, p1_reed_before);

    // Player 2 fences 3 pastures -> P2 crosses 3 pastures and claims the 3 reed!
    reset_round_spaces(&mut game);
    game.public.players[2].supply.wood = 12;
    game.public.active_player = 2;
    let p2_reed_before = game.public.players[2].supply.reed;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2], vec![3], vec![4]],
        },
    })
    .expect("P2 fences 3 pastures");
    assert_eq!(game.public.players[2].supply.reed, p2_reed_before + 3);
    assert_eq!(
        game.public
            .card_stacks
            .get(&key)
            .map(|s| s.count(&CardStackToken::Good(Good::Reed))),
        Some(0)
    );

    // Player 0 already has 4 fields and plows a 5th -> P0 crosses 5 field tiles and claims 4 clay!
    for idx in [2, 3, 4, 7] {
        game.public.players[0].farm[idx].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    game.public.active_player = 0;
    let p0_clay_before = game.public.players[0].supply.clay;
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 8 },
    })
    .expect("P0 plows 5th field");
    assert_eq!(game.public.players[0].supply.clay, p0_clay_before + 4);
    assert!(!game.public.card_stacks.contains_key(&key));
    game.validate().expect("valid state after A144 exhaustion");
}

#[test]
fn c081_material_hub_prereq_and_cross_player_bulk_take() {
    let mut game = game_with_card(2, "C081");
    // Missing prerequisite (needs 1 reed and 1 stone in supply).
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.clay = 1;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C081".to_owned(),
            },
        })
        .is_err());

    // Satisfy prerequisite and play C081.
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.stone = 1;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C081".to_owned(),
        },
    })
    .expect("play C081");

    let key = CardStackKey::new(0, "C081");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(8));

    // P1 takes 4 wood (< 5) -> no trigger.
    game.public.accumulations.insert(Space::Forest, 4);
    game.public.active_player = 1;
    let p0_wood_before = game.public.players[0].supply.wood;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("P1 takes 4 wood");
    assert_eq!(game.public.players[0].supply.wood, p0_wood_before);

    // P1 takes 5 wood (>= 5) -> P0 gets 1 wood from C081.
    reset_round_spaces(&mut game);
    game.public.accumulations.insert(Space::Forest, 5);
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("P1 takes 5 wood");
    assert_eq!(game.public.players[0].supply.wood, p0_wood_before + 1);
    assert_eq!(
        game.public
            .card_stacks
            .get(&key)
            .map(|s| s.count(&CardStackToken::Good(Good::Wood))),
        Some(1)
    );

    // P0 (owner) takes 3 reed (>= 3) -> P0 gets 3 + 1 = 4 reed total!
    game.public.accumulations.insert(Space::ReedBank, 3);
    game.public.active_player = 0;
    let p0_reed_before = game.public.players[0].supply.reed;
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("P0 takes 3 reed");
    assert_eq!(game.public.players[0].supply.reed, p0_reed_before + 4);
    assert_eq!(
        game.public
            .card_stacks
            .get(&key)
            .map(|s| s.count(&CardStackToken::Good(Good::Reed))),
        Some(1)
    );
    game.validate().expect("valid state after C081");
}

#[test]
fn d114_seed_trader_multiset_free_buy_and_exhaustion() {
    let mut game = game_with_card(2, "D114");
    game.public.players[0].supply.food = 10;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D114".to_owned(),
        },
    })
    .expect("play D114");

    let key = CardStackKey::new(0, "D114");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(4));

    // Buy 2 grain (2 food each) and 2 vegetables (3 food each) = 10 food total.
    for _ in 0..2 {
        game.apply_free(
            0,
            FreeAction::BuyFromCardStack {
                card_id: "D114".to_owned(),
                token: CardStackToken::Good(Good::Grain),
            },
        )
        .expect("buy grain");
    }
    for _ in 0..2 {
        game.apply_free(
            0,
            FreeAction::BuyFromCardStack {
                card_id: "D114".to_owned(),
                token: CardStackToken::Good(Good::Vegetable),
            },
        )
        .expect("buy veg");
    }

    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 2);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert!(!game.public.card_stacks.contains_key(&key));

    // Further purchase fails.
    game.public.players[0].supply.food = 5;
    assert!(game
        .apply_free(
            0,
            FreeAction::BuyFromCardStack {
                card_id: "D114".to_owned(),
                token: CardStackToken::Good(Good::Grain),
            },
        )
        .is_err());
    game.validate().expect("valid state after D114 exhaustion");
}

#[test]
fn d124_emissary_unique_deposit_including_food_for_stone() {
    let mut game = game_with_card(2, "D124");
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.clay = 1;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D124".to_owned(),
        },
    })
    .expect("play D124");

    // Place Wood -> +1 stone.
    game.apply_free(
        0,
        FreeAction::DepositUniqueToCardStack {
            card_id: "D124".to_owned(),
            good: Good::Wood,
        },
    )
    .expect("deposit wood");
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.stone, 1);

    // Duplicate Wood must be rejected.
    assert!(game
        .apply_free(
            0,
            FreeAction::DepositUniqueToCardStack {
                card_id: "D124".to_owned(),
                good: Good::Wood,
            },
        )
        .is_err());

    // Place Food (food counts as a good) -> +1 stone.
    game.apply_free(
        0,
        FreeAction::DepositUniqueToCardStack {
            card_id: "D124".to_owned(),
            good: Good::Food,
        },
    )
    .expect("deposit food");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.stone, 2);

    let key = CardStackKey::new(0, "D124");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(2));
    game.validate().expect("valid state after D124");
}

#[test]
fn d156_retail_dealer_resource_market_4p() {
    let mut game = game_with_card(4, "D156");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D156".to_owned(),
        },
    })
    .expect("play D156");

    let key = CardStackKey::new(0, "D156");
    assert_eq!(game.public.card_stacks.get(&key).map(|s| s.len()), Some(6));

    // Use ResourceMarket 3 times -> +1 grain and +1 food from D156 each time.
    for _ in 0..3 {
        reset_round_spaces(&mut game);
        game.public.active_player = 0;
        let grain_before = game.public.players[0].supply.grain;
        let food_before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::ResourceMarket,
            detail: Detail::None,
        })
        .expect("use ResourceMarket");
        // ResourceMarket (4p) gives 1 reed, 1 stone, 1 food; D156 adds 1 grain + 1 food.
        assert_eq!(game.public.players[0].supply.grain, grain_before + 1);
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
    }

    assert!(!game.public.card_stacks.contains_key(&key));
    game.validate().expect("valid state after D156 exhaustion");
}

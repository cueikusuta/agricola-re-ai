//! End-to-end integration tests for the 17 V08/V04 solo cards and the unified
//! `cost_exchange` engine (`CostExpr`, `CostModifier`, `RateTable`,
//! `CookingBakingModifier`).

use agricola_re_ai::cards::{
    can_play, verified_basic_card_set, verified_v04_v08_cards, CardSet, CardState,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, House, Improvement, Observation, Pasture, RoundCard, Space, Tile,
};

struct FixedHarvestPolicy {
    p0_plan: FeedingPlan,
}

impl HarvestDetailPolicy for FixedHarvestPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == 0 {
            self.p0_plan.clone()
        } else {
            FeedingPlan::default()
        }
    }
}

fn add_two_cell_pasture(
    player: &mut agricola_re_ai::model::Player,
    cells: [usize; 2],
    animal: Animal,
    quantity: u32,
) {
    let id = player
        .pastures
        .iter()
        .map(|p| p.id)
        .max()
        .map_or(0, |n| n + 1);
    let mut edges = std::collections::BTreeSet::new();
    for &c in &cells {
        player.farm[c].tile = Tile::Pasture { id };
        let x = (c % 5) as u8;
        let y = (c / 5) as u8;
        let pts = [
            y * 6 + x,
            y * 6 + x + 1,
            (y + 1) * 6 + x,
            (y + 1) * 6 + x + 1,
        ];
        for e in [
            (pts[0], pts[1]),
            (pts[2], pts[3]),
            (pts[0], pts[2]),
            (pts[1], pts[3]),
        ] {
            if !edges.insert(e) {
                edges.remove(&e);
            }
        }
    }
    player.fences.extend(edges);
    player.pastures.push(Pasture {
        id,
        cells: cells.to_vec(),
        animal: Some(animal),
        quantity,
    });
}

fn setup_game(cards_p0: &[&str], round: u8) -> Game {
    let mut game = Game::new(Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    });
    let mut defs = verified_basic_card_set(2).unwrap().definitions;
    defs.extend(verified_v04_v08_cards());
    game.card_set = CardSet { definitions: defs }.into();
    let hand0: Vec<String> = cards_p0.iter().map(|s| (*s).to_string()).collect();
    let undealt: Vec<String> = game
        .card_set
        .definitions
        .iter()
        .map(|d| d.id.clone())
        .filter(|id| !hand0.contains(id))
        .collect();
    game.cards = CardState {
        hands: vec![hand0, vec![]],
        undealt,
    };
    fn ensure_revealed(game: &mut Game, round: u8, needed: &[RoundCard]) {
        let mut pool: Vec<RoundCard> = game
            .public
            .revealed
            .iter()
            .chain(game.hidden_round_deck.iter())
            .copied()
            .collect();
        for (slot, &card) in needed.iter().enumerate() {
            if let Some(pos) = pool.iter().position(|&c| c == card) {
                pool.swap(slot, pos);
            }
        }
        let r = usize::from(round);
        game.public.round = round;
        game.public.revealed = pool[..r].to_vec();
        game.hidden_round_deck = pool[r..].to_vec();
    }
    ensure_revealed(&mut game, round, &[RoundCard::MajorImprovement]);
    game
}

/// Trigger the round's harvest by setting P0 to 1 remaining worker and P1 to 0,
/// then having P0 take `Space::Fishing` (or `Space::TravelingPlayers` / `Space::DayLaborer`).
/// Note: we use `Space::ClayPit` (no food change!) so P0's food assertions stay exact!
fn trigger_harvest(game: &mut Game, p0_plan: FeedingPlan) -> Result<(), String> {
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.workers_placed[0].saturating_sub(1);
    let policy = FixedHarvestPolicy { p0_plan };
    game.apply_with_harvest_policy(
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
        &policy,
    )
    .map(|_| ())
}

#[test]
fn a004_baseboards_or_cost_room_bonus_and_pass_left() {
    let mut game = setup_game(&["A004"], 1);
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.grain = 1;
    // Plain PlayMinor must fail closed on OR-cost cards.
    assert!(game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A004".into(),
            },
        })
        .is_err());

    // Option 1: pay 1 grain; 2 rooms == 2 family -> +2 wood, passed to P1.
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "A004".into(),
            option: 1,
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert!(game.cards.hands[1].contains(&"A004".to_string()));

    // Test option 0 (2 food) + excess room bonus (3 rooms > 2 family -> 3 + 1 = 4 wood).
    let mut game2 = setup_game(&["A004"], 1);
    game2.public.players[0].supply.food = 2;
    game2.public.players[0].farm[1].tile = Tile::Room; // now 3 rooms, 2 family (adjacent to room 0)
    game2
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "A004".into(),
                option: 0,
            },
        })
        .unwrap();
    assert_eq!(game2.public.players[0].supply.food, 1);
    assert_eq!(game2.public.players[0].supply.wood, 4);
}

#[test]
fn a009_young_animal_market_pays_sheep_gains_cattle_and_passes_left() {
    let mut game = setup_game(&["A009"], 1);
    game.public.players[0].pet = Some(Animal::Sheep);
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A009".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
    assert!(game.cards.hands[1].contains(&"A009".to_string()));
}

#[test]
fn a020_double_turn_plow_round_dynamic_cost_and_plows_two_fields() {
    // Round 3: costs 1 grain only.
    let mut g3 = setup_game(&["A020"], 3);
    g3.public.players[0].supply.grain = 1;
    g3.public.players[0].supply.food = 0;
    g3.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A020".into(),
        },
    })
    .unwrap();
    assert_eq!(g3.public.players[0].supply.grain, 0);
    let fields = g3.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();
    assert_eq!(fields, 2);

    // Round 5: costs 1 grain + 1 food.
    let mut g5 = setup_game(&["A020"], 5);
    g5.public.players[0].supply.grain = 1;
    g5.public.players[0].supply.food = 0;
    let a020 = g5.card_set.definition("A020").unwrap();
    assert!(!can_play(&g5.card_set, a020, &g5.public.players[0], 5, 0));
    g5.public.players[0].supply.food = 1;
    g5.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A020".into(),
        },
    })
    .unwrap();
    assert_eq!(g5.public.players[0].supply.grain, 0);
    assert_eq!(g5.public.players[0].supply.food, 0);

    // Round 6: unplayable regardless of resources.
    let mut g6 = setup_game(&["A020"], 6);
    g6.public.players[0].supply.grain = 5;
    g6.public.players[0].supply.food = 5;
    let a020 = g6.card_set.definition("A020").unwrap();
    assert!(!can_play(&g6.card_set, a020, &g6.public.players[0], 6, 0));
}

#[test]
fn a064_barley_mill_or_cost_and_harvest_grain_field_food() {
    let mut game = setup_game(&["A064"], 4);
    game.public.players[0].supply.stone = 2;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "A064".into(),
            option: 1, // 2 stone
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].card_points, 1);

    // Plant 2 grain fields and 1 vegetable field; harvest grants +2 food from A064.
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    game.public.players[0].supply.food = 4; // 4 + 2 (A064) - 4 feeding = 2 remaining
    game.public.players[1].supply.food = 4;
    trigger_harvest(&mut game, FeedingPlan::default()).unwrap();
    assert_eq!(game.public.players[0].supply.food, 2);
}

#[test]
fn b036_bottles_dynamic_family_cost_and_points() {
    let mut game = setup_game(&["B036"], 1);
    game.public.players[0].family = 3;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 3;
    let b036 = game.card_set.definition("B036").unwrap();
    assert!(!can_play(
        &game.card_set,
        b036,
        &game.public.players[0],
        1,
        0
    ));

    game.public.players[0].supply.clay = 3;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "B036".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].card_points, 4);
    assert!(game.public.players[0]
        .played_cards
        .contains(&"B036".to_string()));
}

#[test]
fn c040_canvas_sack_prereq_and_cost_option_dependent_reward() {
    // Option 0: pay 1 grain -> +1 vegetable
    let mut g0 = setup_game(&["C040"], 1);
    g0.public.players[0].supply.grain = 1;
    g0.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "C040".into(),
            option: 0,
        },
    })
    .unwrap();
    assert_eq!(g0.public.players[0].supply.grain, 0);
    assert_eq!(g0.public.players[0].supply.vegetable, 1);
    assert_eq!(g0.public.players[0].card_points, 1);

    // Option 1: pay 1 reed -> +4 wood
    let mut g1 = setup_game(&["C040"], 1);
    g1.public.players[0].supply.reed = 1;
    g1.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "C040".into(),
            option: 1,
        },
    })
    .unwrap();
    assert_eq!(g1.public.players[0].supply.reed, 0);
    assert_eq!(g1.public.players[0].supply.wood, 4);

    // Fails prereq if an occupation is already played.
    let mut g_occ = setup_game(&["C040", "D088"], 1);
    g_occ.public.players[0].supply.grain = 1;
    g_occ.public.players[0].played_cards.push("D088".into());
    let c040 = g_occ.card_set.definition("C040").unwrap();
    assert!(!can_play(
        &g_occ.card_set,
        c040,
        &g_occ.public.players[0],
        1,
        0,
    ));
}

#[test]
fn c044_chicken_coop_compound_or_cost_and_round_space_deliveries() {
    let mut game = setup_game(&["C044"], 1);
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;
    // Option 1: 2 clay + 1 reed
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "C044".into(),
            option: 1,
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(game.public.players[0].card_points, 1);
    let scheduled_rounds: Vec<u8> = game.public.players[0]
        .round_space_deliveries
        .iter()
        .filter(|(_, ds)| ds.iter().any(|d| d.card_id == "C044"))
        .map(|(&r, _)| r)
        .collect();
    assert_eq!(scheduled_rounds, vec![2, 3, 4, 5, 6, 7, 8, 9]);
}

#[test]
fn c062_cooking_hearth_extension_doubles_once_per_cooking_improvement() {
    let mut game = setup_game(&["C062"], 4);
    game.public.players[0].supply.clay = 2;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C062".into(),
        },
    })
    .unwrap();
    // 1 cooking improvement (Fireplace2: sheep=2) + 2 sheep in pasture.
    game.public
        .improvement_market
        .retain(|i| *i != Improvement::Fireplace2);
    game.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    add_two_cell_pasture(&mut game.public.players[0], [2, 3], Animal::Sheep, 2);
    // Family of 3 needs 6 food: 1st sheep doubled (4) + 2nd sheep normal (2) = 6 -> 0 begging.
    game.public.players[0].family = 3;
    game.public.players[0].supply.food = 0;
    game.public.players[1].supply.food = 4;
    let plan = FeedingPlan {
        preserve_pairs_first: false,
        ..Default::default()
    };
    trigger_harvest(&mut game, plan).unwrap();
    assert_eq!(game.public.players[0].begging, 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);

    // 2 cooking improvements (Fireplace2 + Hearth4): 2 sheep both double (4 + 4 = 8 food)!
    let mut g2 = setup_game(&["C062"], 4);
    g2.public.players[0].supply.clay = 2;
    g2.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C062".into(),
        },
    })
    .unwrap();
    g2.public
        .improvement_market
        .retain(|i| *i != Improvement::Fireplace2 && *i != Improvement::Hearth4);
    g2.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    g2.public.players[0].improvements.push(Improvement::Hearth4);
    add_two_cell_pasture(&mut g2.public.players[0], [2, 3], Animal::Sheep, 2);
    g2.public.players[0].family = 4; // needs 8 food
    g2.public.players[0].supply.food = 0;
    g2.public.players[1].supply.food = 4;
    let plan2 = FeedingPlan {
        preserve_pairs_first: false,
        ..Default::default()
    };
    trigger_harvest(&mut g2, plan2).unwrap();
    assert_eq!(g2.public.players[0].begging, 0);
    assert_eq!(g2.public.players[0].animal_count(Animal::Sheep), 0);
}

#[test]
fn d083_pigswill_or_cost_and_boar_after_fencing() {
    let mut game = setup_game(&["D083"], 1);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.wood = 4;
    {
        let mut pool: Vec<RoundCard> = game
            .public
            .revealed
            .iter()
            .chain(game.hidden_round_deck.iter())
            .copied()
            .collect();
        for (slot, card) in [RoundCard::MajorImprovement, RoundCard::Fencing]
            .into_iter()
            .enumerate()
        {
            if let Some(pos) = pool.iter().position(|&c| c == card) {
                pool.swap(slot, pos);
            }
        }
        game.public.round = 2;
        game.public.revealed = pool[..2].to_vec();
        game.hidden_round_deck = pool[2..].to_vec();
    }
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "D083".into(),
            option: 1, // 1 grain
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, 0);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // P0 fences a 1-cell pasture -> D083 triggers AfterWorkerGainAnimal (raises pending placement for 1 boar).
    let res = game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2]],
        },
    });
    assert!(
        res.is_err() && res.unwrap_err().contains("pending decision"),
        "D083 should trigger AfterWorkerGainAnimal on Fencing"
    );
}

#[test]
fn d088_millwright_substitutes_up_to_two_building_resources_with_grain() {
    let mut game = setup_game(&["D088"], 1);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D088".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, 1);

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Stable build (costs 2 wood): 0 wood + 2 grain succeeds via D088!
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.grain = 2;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![2],
        },
    })
    .unwrap();
    assert!(game.public.players[0].farm[2].stable);
    assert_eq!(game.public.players[0].supply.grain, 0);

    // Renovation (2-room wood -> clay costs 2 clay + 1 reed):
    // 1 clay + 0 reed + 2 grain succeeds (substitutes 1 clay + 1 reed)!
    let mut g2 = setup_game(&["D088"], 4);
    {
        let r = usize::from(g2.public.round);
        let mut pool: Vec<RoundCard> = g2
            .public
            .revealed
            .iter()
            .chain(g2.hidden_round_deck.iter())
            .copied()
            .collect();
        for (slot, card) in [RoundCard::MajorImprovement, RoundCard::HouseRedevelopment]
            .into_iter()
            .enumerate()
        {
            if let Some(pos) = pool.iter().position(|&c| c == card) {
                pool.swap(slot, pos);
            }
        }
        g2.public.revealed = pool[..r].to_vec();
        g2.hidden_round_deck = pool[r..].to_vec();
    }
    g2.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D088".into(),
        },
    })
    .unwrap();
    g2.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    g2.public.players[0].supply.clay = 1;
    g2.public.players[0].supply.reed = 0;
    g2.public.players[0].supply.grain = 2;
    g2.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .unwrap();
    assert_eq!(g2.public.players[0].house, House::Clay);
    assert_eq!(g2.public.players[0].supply.clay, 0);
    assert_eq!(g2.public.players[0].supply.grain, 0);
}

#[test]
fn d113_food_merchant_normal_and_last_grain_pricing_and_cap() {
    let mut game = setup_game(&["D113"], 4);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D113".into(),
        },
    })
    .unwrap();
    // 2 grain fields: cell 2 has remaining=2 (not last), cell 3 has remaining=1 (last grain!)
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    // 9 food: buy 2 vegetables (3 + 2 = 5 food) + 4 food feeding -> 0 food left, 2 vegetables!
    game.public.players[0].supply.food = 9;
    game.public.players[1].supply.food = 4;
    let plan = FeedingPlan {
        priorities: vec![
            FeedSource::StoredFood,
            FeedSource::Joinery,
            FeedSource::Pottery,
            FeedSource::Basketry,
            FeedSource::Grain,
            FeedSource::Sheep,
            FeedSource::Boar,
            FeedSource::Cattle,
            FeedSource::Vegetables,
        ],
        field_exchanges: vec![("D113".into(), vec![(0, 2)])],
        ..Default::default()
    };
    trigger_harvest(&mut game, plan).unwrap();
    assert_eq!(game.public.players[0].supply.vegetable, 2);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].begging, 0);

    // Exceeding harvested grain count (trying to buy 2 when only 1 harvested) must fail.
    let mut g_over = setup_game(&["D113"], 4);
    g_over.public.players[0].played_cards.push("D113".into());
    g_over.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    g_over.public.players[0].supply.food = 20;
    g_over.public.players[1].supply.food = 4;
    let over_plan = FeedingPlan {
        field_exchanges: vec![("D113".into(), vec![(0, 2)])],
        ..Default::default()
    };
    assert!(trigger_harvest(&mut g_over, over_plan).is_err());
}

#[test]
fn e002_renovation_materials_prereq_free_renovate_and_pass_left() {
    let mut game = setup_game(&["E002"], 1);
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.reed = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "E002".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(game.cards.hands[1].contains(&"E002".to_string()));

    // Cannot play when already in clay house.
    let mut g_clay = setup_game(&["E002"], 1);
    g_clay.public.players[0].house = House::Clay;
    g_clay.public.players[0].supply.clay = 3;
    g_clay.public.players[0].supply.reed = 1;
    let e002 = g_clay.card_set.definition("E002").unwrap();
    assert!(!can_play(
        &g_clay.card_set,
        e002,
        &g_clay.public.players[0],
        1,
        0,
    ));
}

#[test]
fn e021_sheep_rug_animal_prereq_and_cost_and_wish_for_children_sharing() {
    let mut game = setup_game(&["E021"], 5);
    {
        let r = usize::from(game.public.round);
        let mut pool: Vec<RoundCard> = game
            .public
            .revealed
            .iter()
            .chain(game.hidden_round_deck.iter())
            .copied()
            .collect();
        for (slot, card) in [RoundCard::MajorImprovement, RoundCard::FamilyGrowthWithRoom]
            .into_iter()
            .enumerate()
        {
            if let Some(pos) = pool.iter().position(|&c| c == card) {
                pool.swap(slot, pos);
            }
        }
        game.public.revealed = pool[..r].to_vec();
        game.hidden_round_deck = pool[r..].to_vec();
    }
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[1].farm[1].tile = Tile::Room;
    add_two_cell_pasture(&mut game.public.players[0], [3, 4], Animal::Sheep, 3);
    let e021 = game.card_set.definition("E021").unwrap();
    assert!(!can_play(
        &game.card_set,
        e021,
        &game.public.players[0],
        5,
        0
    ));

    game.public.players[0].pastures[0].quantity = 4;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "E021".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
    assert_eq!(game.public.players[0].card_points, 1);

    // P1 occupies FamilyGrowthWithRoom
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap();
    // P0 can ALSO use FamilyGrowthWithRoom thanks to E021!
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].family, 3);
}

#[test]
fn e030_childs_toy_adults_only_prereq_or_cost_and_newborn_food_two() {
    let mut game = setup_game(&["E030"], 4);
    game.public.players[0].supply.clay = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: "E030".into(),
            option: 1,
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].card_points, 2);

    // 2 adults + 1 newborn -> 2*2 + 1*2 = 6 food needed (instead of 5) -> 1 begging with 5 food
    game.public.players[0].family = 3;
    game.public.players[0].newborns = 1;
    game.public.players[0].supply.food = 5;
    game.public.players[1].supply.food = 4;
    trigger_harvest(&mut game, FeedingPlan::default()).unwrap();
    assert_eq!(game.public.players[0].begging, 1);

    // Prereq rejects if family != 2.
    let mut g_bad = setup_game(&["E030"], 4);
    g_bad.public.players[0].family = 3;
    g_bad.public.players[0].supply.wood = 1;
    let e030 = g_bad.card_set.definition("E030").unwrap();
    assert!(!can_play(
        &g_bad.card_set,
        e030,
        &g_bad.public.players[0],
        4,
        0,
    ));
}

#[test]
fn e047_syrup_tap_schedules_food_after_wood_action() {
    let mut game = setup_game(&["E047"], 1);
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.stone = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "E047".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].card_points, 1);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // P0 takes wood from Forest in round 1 -> schedules 1 food on round 2.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let scheduled: Vec<u8> = game.public.players[0]
        .round_space_deliveries
        .iter()
        .filter(|(_, ds)| ds.iter().any(|d| d.card_id == "E047"))
        .map(|(&r, _)| r)
        .collect();
    assert_eq!(scheduled, vec![2]);
}

#[test]
fn e048_town_hall_house_based_harvest_feeding_bonus() {
    let mut game = setup_game(&["E048"], 4);
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.clay = 2;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "E048".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].card_points, 2);

    // Stone house -> +2 food in harvest feeding phase (2 + 2 = 4 for family of 2).
    game.public.players[0].house = House::Stone;
    game.public.players[0].supply.food = 2;
    game.public.players[1].supply.food = 4;
    trigger_harvest(&mut game, FeedingPlan::default()).unwrap();
    assert_eq!(game.public.players[0].begging, 0);
    assert_eq!(game.public.players[0].supply.food, 0);
}

#[test]
fn e106_emergency_seller_multi_rate_exchange_capped_by_family() {
    let mut game = setup_game(&["E106"], 1);
    game.public.players[0].family = 3;
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.stone = 2;
    // Exceeding family count (4 > 3) must fail.
    assert!(game
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationExchange {
                card_id: "E106".into(),
                selections: vec![(0, 2), (3, 2)],
            },
        })
        .is_err());
    // Convert 1 wood (2 food) + 2 stone (6 food) = 8 food (total 3 <= family 3).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationExchange {
            card_id: "E106".into(),
            selections: vec![(0, 1), (3, 2)],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].supply.food, 8);
}

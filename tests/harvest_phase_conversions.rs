//! Scenario tests for the harvest-phase feeding / resource-conversion /
//! bonus-point-purchase common foundation (`CardEffect::HarvestExchange`,
//! `CardEffect::HarvestFeedingGainByHouse`, `FeedingPlan::harvest_exchanges`)
//! and all 13 applied cards from Issue #591.

use agricola_re_ai::cards::{
    play, verified_band_a_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy, HarvestExchangeChoice};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Crop, Game, House, Improvement, Observation, Pasture, Player,
    Space, Tile,
};
use agricola_re_ai::score::score;
use std::collections::BTreeSet;

struct FixedFeedingPolicy(FeedingPlan);

impl HarvestDetailPolicy for FixedFeedingPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == 0 {
            self.0.clone()
        } else {
            FeedingPlan::default()
        }
    }
}

fn all_band_definitions() -> Vec<agricola_re_ai::cards::CardDefinition> {
    let mut defs = Vec::new();
    defs.extend(verified_band_a_cards());
    defs.extend(verified_band_c_cards());
    defs.extend(verified_band_d_cards());
    defs.extend(verified_band_e_cards());
    defs
}

fn harvest_fixture(players: usize, played_ids: &[&str]) -> Game {
    let config = Config {
        players,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let extra_pool = all_band_definitions();
    let mut set = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    for id in played_ids {
        if set.definition(id).is_none() {
            let def = extra_pool
                .iter()
                .find(|c| c.id == *id)
                .unwrap_or_else(|| panic!("missing card definition {id}"))
                .clone();
            set.definitions.push(def);
        }
    }
    let mut game = Game::with_cards(config, set).unwrap();
    while game.public.round < 4 {
        game.start_round().unwrap();
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    for p in &mut game.public.players {
        p.supply.food = 10;
    }
    for id in played_ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|h| h != id);
        }
        game.cards.undealt.retain(|h| h != id);
        let pts = game
            .card_set
            .definition(id)
            .map(|c| c.points)
            .expect("card definition must exist");
        game.public.players[0].played_cards.push((*id).to_string());
        game.public.players[0].card_points += pts;
    }
    game
}

fn run_harvest(game: &mut Game, plan: FeedingPlan) {
    // Use Copse/Forest/DayLaborer — DayLaborer gives +2 food to player 0 and triggers harvest.
    let action = Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    };
    game.apply_with_harvest_policy(action, &FixedFeedingPolicy(plan))
        .unwrap();
    game.validate().unwrap();
}

fn plan_with(choices: Vec<HarvestExchangeChoice>) -> FeedingPlan {
    FeedingPlan {
        harvest_exchanges: choices,
        ..FeedingPlan::default()
    }
}

fn choice(card_id: &str, option_index: usize, times: u32) -> HarvestExchangeChoice {
    HarvestExchangeChoice {
        card_id: card_id.to_string(),
        option_index,
        times,
    }
}

// --- A059 じゃがいも畝立て機 (Potato Ridger) ---

#[test]
fn a059_optional_at_three_vegetables_and_mandatory_at_four() {
    // Case 1: harvest 1 veg -> supply becomes 3 veg. Declining leaves 3 veg.
    let mut g = harvest_fixture(2, &["A059"]);
    g.public.players[0].supply.vegetable = 2;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    run_harvest(&mut g, FeedingPlan::default());
    // Started 10 food + 2 DayLaborer - 4 feeding = 8 food; 3 vegetables kept.
    assert_eq!(g.public.players[0].supply.vegetable, 3);
    assert_eq!(g.public.players[0].supply.food, 8);

    // Case 2: harvest 1 veg -> supply becomes 3 veg. Opting in converts 1 veg -> 6 food.
    let mut g = harvest_fixture(2, &["A059"]);
    g.public.players[0].supply.vegetable = 2;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    run_harvest(&mut g, plan_with(vec![choice("A059", 0, 1)]));
    assert_eq!(g.public.players[0].supply.vegetable, 2);
    assert_eq!(g.public.players[0].supply.food, 14);

    // Case 3: harvest 1 veg -> supply becomes 4 veg. Mandatory even with default plan!
    let mut g = harvest_fixture(2, &["A059"]);
    g.public.players[0].supply.vegetable = 3;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    run_harvest(&mut g, FeedingPlan::default());
    assert_eq!(g.public.players[0].supply.vegetable, 3);
    assert_eq!(g.public.players[0].supply.food, 14);

    // Case 4: 0 vegetables harvested even with 5 in supply -> does NOT fire.
    let mut g = harvest_fixture(2, &["A059"]);
    g.public.players[0].supply.vegetable = 5;
    run_harvest(&mut g, plan_with(vec![choice("A059", 0, 1)]));
    assert_eq!(g.public.players[0].supply.vegetable, 5);
    assert_eq!(g.public.players[0].supply.food, 8);
}

// --- A061 箕 (Winnowing Fan) ---

#[test]
fn a061_requires_baking_improvement_and_converts_one_grain_without_bake_trigger() {
    // Play prerequisite check: requires baking improvement.
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let mut hand = vec!["A061".to_string()];
    let mut p = Player::new(0, 0);
    p.supply.reed = 1;
    assert!(
        play(
            &set,
            &mut hand,
            &mut p,
            "A061",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "A061 must reject play without a baking improvement"
    );
    p.improvements.push(Improvement::Fireplace2);
    play(
        &set,
        &mut hand,
        &mut p,
        "A061",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();

    // Harvest conversion: uses best baking improvement (ClayOven = 5 food) and
    // caps at 1 grain even if times=2 is requested.
    let mut g = harvest_fixture(2, &["A061"]);
    g.public
        .improvement_market
        .retain(|i| !matches!(i, Improvement::Fireplace2 | Improvement::ClayOven));
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    g.public.players[0].improvements.push(Improvement::ClayOven);
    g.public.players[0].supply.grain = 2;
    g.public.players[0].supply.food = 0; // DayLaborer +2 + ClayOven +5 - 4 feed = 3
    run_harvest(&mut g, plan_with(vec![choice("A061", 0, 2)]));
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, 3);
    assert_eq!(g.public.players[0].begging, 0);
}

// --- C029 ビアテーブル (Beer Table) ---

#[test]
fn c029_prerequisite_no_grain_and_harvest_bonus_points_plus_others_food() {
    let set = CardSet {
        definitions: verified_band_c_cards(),
    };
    let mut hand = vec!["C029".to_string()];
    let mut p = Player::new(0, 0);
    p.supply.wood = 2;
    p.supply.grain = 1;
    assert!(
        play(
            &set,
            &mut hand,
            &mut p,
            "C029",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "C029 must reject play when grain > 0"
    );
    p.supply.grain = 0;
    play(
        &set,
        &mut hand,
        &mut p,
        "C029",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();

    // Harvest in 3-player game: pay 1 grain -> +2 bonus points, players 1 & 2 each +1 food.
    let mut g = harvest_fixture(3, &["C029"]);
    g.public.players[0].supply.grain = 1;
    run_harvest(&mut g, plan_with(vec![choice("C029", 0, 1)]));
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].bonus_points, 2);
    assert_eq!(g.public.players[0].card_points, 0);
    assert_eq!(score(&g.public.players[0]).categories["bonus_points"], 2);
    // Other players started at 10 food, gained +1 from C029, paid 4 feeding => 7 food.
    assert_eq!(g.public.players[1].supply.food, 7);
    assert_eq!(g.public.players[2].supply.food, 7);
}

// --- C034 ナピアグラス培養機 (Elephantgrass Plant) ---

#[test]
fn c034_after_harvest_reed_for_bonus_point() {
    let mut g = harvest_fixture(2, &["C034"]);
    g.public.players[0].supply.reed = 2;
    run_harvest(&mut g, plan_with(vec![choice("C034", 0, 2)]));
    // Capped at once per harvest: only 1 reed spent -> +1 bonus point.
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(g.public.players[0].bonus_points, 1);
    assert_eq!(score(&g.public.players[0]).categories["bonus_points"], 1);
}

// --- C041 農産店 (Farm Store) ---

#[test]
fn c041_after_feeding_food_for_two_different_resources_or_vegetable() {
    // Option 2: 1 food -> 1 wood + 1 stone (runs AFTER feeding).
    let mut g = harvest_fixture(2, &["C041"]);
    g.public.players[0].supply.food = 3; // +2 DayLaborer = 5; -4 feeding = 1; -1 C041 = 0
    run_harvest(&mut g, plan_with(vec![choice("C041", 2, 1)]));
    assert_eq!(g.public.players[0].begging, 0);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.players[0].supply.stone, 1);

    // If all food was spent feeding (0 left after feeding), C041 cannot execute.
    let mut g = harvest_fixture(2, &["C041"]);
    g.public.players[0].supply.food = 2; // +2 DayLaborer = 4; -4 feeding = 0
    run_harvest(&mut g, plan_with(vec![choice("C041", 6, 1)]));
    assert_eq!(g.public.players[0].begging, 0);
    assert_eq!(g.public.players[0].supply.vegetable, 0);

    // Option 6: 1 food -> 1 vegetable.
    let mut g = harvest_fixture(2, &["C041"]);
    run_harvest(&mut g, plan_with(vec![choice("C041", 6, 1)]));
    assert_eq!(g.public.players[0].supply.vegetable, 1);
    assert_eq!(g.public.players[0].supply.food, 7); // 10 + 2 - 4 - 1
}

// --- C049 ビール屋台 (Beer Stall) ---

#[test]
fn c049_capped_by_empty_unfenced_stables_only() {
    let mut g = harvest_fixture(2, &["C049"]);
    // Cell 2: empty unfenced stable (counts!)
    g.public.players[0].farm[2].stable = true;
    // Cell 3: empty unfenced stable (counts!)
    g.public.players[0].farm[3].stable = true;
    // Cell 4: occupied unfenced stable (does NOT count)
    g.public.players[0].farm[4].stable = true;
    g.public.players[0].farm[4].stable_animal = Some(Animal::Sheep);
    // Cell 6: fenced stable in a pasture (does NOT count)
    g.public.players[0].farm[6].tile = Tile::Pasture { id: 0 };
    g.public.players[0].farm[6].stable = true;
    g.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![6],
        animal: None,
        quantity: 0,
    });
    g.public.players[0].fences = pasture_border(&[6]);
    g.public.players[0].supply.grain = 4;
    g.public.players[0].supply.food = 0;

    // Request 4 conversions, but only 2 empty unfenced stables exist => 2x (1 grain -> 5 food).
    run_harvest(&mut g, plan_with(vec![choice("C049", 0, 4)]));
    assert_eq!(g.public.players[0].supply.grain, 2);
    // 0 + 2 DayLaborer + 10 C049 - 4 feeding = 8 food.
    assert_eq!(g.public.players[0].supply.food, 8);
}

// --- C098 サイコロ彫り (Cube Cutter) ---

#[test]
fn c098_on_play_wood_and_field_phase_bonus_point() {
    let set = CardSet {
        definitions: verified_band_c_cards(),
    };
    let mut hand = vec!["C098".to_string()];
    let mut p = Player::new(0, 0);
    play(&set, &mut hand, &mut p, "C098", CardKind::Occupation, 1, 0).unwrap();
    assert_eq!(p.supply.wood, 1);

    let mut g = harvest_fixture(2, &["C098"]);
    g.public.players[0].supply.wood = 2;
    run_harvest(&mut g, plan_with(vec![choice("C098", 0, 1)]));
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.players[0].supply.food, 7); // 10 + 2 - 1 C098 - 4 feeding
    assert_eq!(g.public.players[0].bonus_points, 1);
}

// --- C105 かご運び (Basket Carrier) ---

#[test]
fn c105_feeding_phase_two_food_for_wood_reed_grain() {
    let mut g = harvest_fixture(2, &["C105"]);
    run_harvest(&mut g, plan_with(vec![choice("C105", 0, 1)]));
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, 6); // 10 + 2 - 2 C105 - 4 feeding
}

// --- C110 自家醸造師 (Home Brewer) ---

#[test]
fn c110_after_field_phase_grain_to_food_or_bonus_point() {
    // Option 0: 1 grain -> 3 food
    let mut g = harvest_fixture(2, &["C110"]);
    g.public.players[0].supply.grain = 2;
    run_harvest(&mut g, plan_with(vec![choice("C110", 0, 1)]));
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, 11); // 10 + 2 + 3 - 4
    assert_eq!(g.public.players[0].bonus_points, 0);

    // Option 1: 1 grain -> 1 bonus point (and cannot also take option 0 in same harvest)
    let mut g = harvest_fixture(2, &["C110"]);
    g.public.players[0].supply.grain = 2;
    run_harvest(
        &mut g,
        plan_with(vec![choice("C110", 1, 1), choice("C110", 0, 1)]),
    );
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, 8);
    assert_eq!(g.public.players[0].bonus_points, 1);
}

// --- D108 石工 (Stone Carver) ---

#[test]
fn d108_stone_to_three_food_once_per_harvest() {
    let mut g = harvest_fixture(2, &["D108"]);
    g.public.players[0].supply.stone = 2;
    g.public.players[0].supply.food = 0;
    run_harvest(&mut g, plan_with(vec![choice("D108", 0, 2)]));
    // Once per harvest: 1 stone -> 3 food. 0 + 2 DayLaborer + 3 D108 - 4 feeding = 1 food.
    assert_eq!(g.public.players[0].supply.stone, 1);
    assert_eq!(g.public.players[0].supply.food, 1);
    assert_eq!(g.public.players[0].begging, 0);
}

// --- D155 黒檀細工職人 (Ebonist) ---

#[test]
fn d155_wood_to_food_and_grain_once_per_harvest() {
    let mut g = harvest_fixture(2, &["D155"]);
    g.public.players[0].supply.wood = 2;
    run_harvest(&mut g, plan_with(vec![choice("D155", 0, 2)]));
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, 9); // 10 + 2 + 1 - 4
}

// --- E039 絵筆 (Paintbrush) ---

#[test]
fn e039_requires_boar_and_converts_clay_to_food_or_bonus_point() {
    let set = CardSet {
        definitions: verified_band_e_cards(),
    };
    let mut hand = vec!["E039".to_string()];
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    assert!(
        play(
            &set,
            &mut hand,
            &mut p,
            "E039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "E039 must reject play without a wild boar"
    );
    p.pet = Some(Animal::Boar);
    play(
        &set,
        &mut hand,
        &mut p,
        "E039",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();

    // Option 0: 1 clay -> 2 food
    let mut g = harvest_fixture(2, &["E039"]);
    g.public.players[0].supply.clay = 2;
    run_harvest(&mut g, plan_with(vec![choice("E039", 0, 1)]));
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.food, 10); // 10 + 2 + 2 - 4

    // Option 1: 1 clay -> 1 bonus point
    let mut g = harvest_fixture(2, &["E039"]);
    g.public.players[0].supply.clay = 2;
    run_harvest(&mut g, plan_with(vec![choice("E039", 1, 1)]));
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].bonus_points, 1);
}

// --- E048 町役場 (Town Hall) ---

#[test]
fn e048_feeding_phase_gain_depends_on_house_material() {
    // Wood house -> +0 food
    let mut g = harvest_fixture(2, &["E048"]);
    g.public.players[0].house = House::Wood;
    run_harvest(&mut g, FeedingPlan::default());
    assert_eq!(g.public.players[0].supply.food, 8);
    assert_eq!(g.public.players[0].card_points, 2);

    // Clay house -> +1 food
    let mut g = harvest_fixture(2, &["E048"]);
    g.public.players[0].house = House::Clay;
    run_harvest(&mut g, FeedingPlan::default());
    assert_eq!(g.public.players[0].supply.food, 9);

    // Stone house -> +2 food
    let mut g = harvest_fixture(2, &["E048"]);
    g.public.players[0].house = House::Stone;
    run_harvest(&mut g, FeedingPlan::default());
    assert_eq!(g.public.players[0].supply.food, 10);
}

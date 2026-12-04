//! Integration tests for the unified B1 (V01 + V02 + V03) event, condition,
//! and space-reference foundation, covering every foundation primitive and
//! all 25 newly implemented V01/V02/V03-only cards.

use agricola_re_ai::cards::{verified_v01_v02_v03_cards, CardKind, CardSet};
use agricola_re_ai::event_foundation::{
    add_good_to_space, dispatch_event_rules, eval_condition, eval_quantity,
    move_good_between_spaces, space_good_amount, take_all_from_spaces, CompareOp, ConditionExpr,
    CountSource, EventPayload, EventTiming, QuantityExpr, SpaceSelector,
};
use agricola_re_ai::model::{
    Animal, Config, Game, Good, House, Improvement, Pasture, RoundCard, Space, Tile,
};
use agricola_re_ai::score::score_with_cards_in_state;

fn test_game(players: usize) -> Game {
    let cfg = Config {
        players,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut g = Game::new(cfg);
    g.card_set = CardSet {
        definitions: verified_v01_v02_v03_cards(),
    }
    .into();
    g.start_round().unwrap();
    g
}

// ---------------------------------------------------------------------------
// Foundation primitive tests (V01 / V02 / V03)
// ---------------------------------------------------------------------------

#[test]
fn v03_space_selector_and_space_movement() {
    let mut g = test_game(4);
    g.public.accumulations.clear();
    g.public.revealed = vec![RoundCard::MajorImprovement, RoundCard::WesternQuarry];
    g.public.accumulations.insert(Space::Forest, 3);
    g.public.accumulations.insert(Space::Grove, 2);
    g.public.accumulations.insert(Space::ClayPit, 1);
    g.public.accumulations.insert(Space::WesternQuarry, 2);
    g.public.accumulations.insert(Space::Fishing, 4);

    assert!(SpaceSelector::AnyWoodAccumulation.matches(Space::Forest, &g.public, None));
    assert!(SpaceSelector::AnyWoodAccumulation.matches(Space::Grove, &g.public, None));
    assert!(!SpaceSelector::AnyWoodAccumulation.matches(Space::ClayPit, &g.public, None));
    assert!(SpaceSelector::MostRecentlyRevealedRoundSpace.matches(
        Space::WesternQuarry,
        &g.public,
        None
    ));
    assert!(!SpaceSelector::MostRecentlyRevealedRoundSpace.matches(
        Space::MajorImprovement,
        &g.public,
        None
    ));
    assert!(SpaceSelector::RoundSlot(2).matches(Space::WesternQuarry, &g.public, None));
    assert!(
        SpaceSelector::OtherOfPair(Space::Grove, Space::Forest).matches(
            Space::Grove,
            &g.public,
            Some(Space::Forest)
        )
    );

    // Add extra good onto a non-accumulation space and move between spaces.
    add_good_to_space(&mut g.public, Space::GrainUtilization, Good::Food, 2);
    assert_eq!(
        space_good_amount(&g.public, Space::GrainUtilization, Some(Good::Food)),
        2
    );
    let moved = move_good_between_spaces(
        &mut g.public,
        Space::GrainUtilization,
        Space::Fishing,
        Good::Food,
        1,
    );
    assert_eq!(moved, 1);
    assert_eq!(
        space_good_amount(&g.public, Space::GrainUtilization, Some(Good::Food)),
        1
    );
    assert_eq!(
        space_good_amount(&g.public, Space::Fishing, Some(Good::Food)),
        5
    );

    // Move native accumulation good between Forest and Grove.
    let moved_wood =
        move_good_between_spaces(&mut g.public, Space::Forest, Space::Grove, Good::Wood, 2);
    assert_eq!(moved_wood, 2);
    assert_eq!(
        space_good_amount(&g.public, Space::Forest, Some(Good::Wood)),
        1
    );
    assert_eq!(
        space_good_amount(&g.public, Space::Grove, Some(Good::Wood)),
        4
    );

    // Take all building resources from accumulations.
    let gained = take_all_from_spaces(
        &mut g.public,
        0,
        &SpaceSelector::AnyBuildingResourceAccumulation,
        &[Good::Wood, Good::Clay, Good::Reed, Good::Stone],
        None,
    );
    assert_eq!(gained.get(&Good::Wood).copied(), Some(5));
    assert_eq!(gained.get(&Good::Clay).copied(), Some(1));
    assert_eq!(gained.get(&Good::Stone).copied(), Some(2));
    assert_eq!(g.public.players[0].supply.wood, 5);
    assert_eq!(g.public.players[0].supply.stone, 2);
}

#[test]
fn v02_quantity_expressions_and_predicates() {
    let mut g = test_game(2);
    g.public.round = 7;
    g.public.accumulations.insert(Space::TravelingPlayers, 5);
    g.public.accumulations.insert(Space::Fishing, 2);
    g.public.players[0].supply.wood = 4;
    g.public.players[1].supply.wood = 2;
    let payload = EventPayload::new(EventTiming::OnPlay, 0);

    // Diff between two accumulation spaces.
    let diff = eval_quantity(
        &QuantityExpr::AccumulationDiff {
            space_a: Space::TravelingPlayers,
            space_b: Space::Fishing,
        },
        &g.card_set,
        &g.public,
        0,
        "TEST",
        &payload,
    );
    assert_eq!(diff, 3);

    // Ratio: floor_div(completed_rounds = 6, 2) == 3; ceil_div(7, 2) == 4.
    let fdiv = eval_quantity(
        &QuantityExpr::FloorDiv(
            Box::new(QuantityExpr::Count(CountSource::CompletedRounds)),
            2,
        ),
        &g.card_set,
        &g.public,
        0,
        "TEST",
        &payload,
    );
    assert_eq!(fdiv, 3);
    let cdiv = eval_quantity(
        &QuantityExpr::CeilDiv(Box::new(QuantityExpr::Count(CountSource::CurrentRound)), 2),
        &g.card_set,
        &g.public,
        0,
        "TEST",
        &payload,
    );
    assert_eq!(cdiv, 4);

    // CompareWithOtherPlayers.
    assert!(eval_condition(
        &ConditionExpr::CompareWithOtherPlayers {
            source: CountSource::Resource(Good::Wood),
            op: CompareOp::Gt,
            all_others: true,
        },
        &g.card_set,
        &g.public,
        0,
        "TEST",
        &payload,
    ));
}

// ---------------------------------------------------------------------------
// All 25 newly implemented V01/V02/V03 cards
// ---------------------------------------------------------------------------

#[test]
fn b004_wood_pile_counts_own_persons_on_accumulation_spaces() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("B004".into());
    g.public
        .space_occupant_players
        .insert(Space::Forest, vec![0]);
    g.public
        .space_occupant_players
        .insert(Space::ClayPit, vec![0]);
    g.public
        .space_occupant_players
        .insert(Space::DayLaborer, vec![0]); // non-accumulation
    g.public
        .space_occupant_players
        .insert(Space::ReedBank, vec![1]); // opponent

    let mut p = EventPayload::new(EventTiming::OnPlay, 0);
    p.played_card_id = Some("B004".into());
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.wood, 2);
}

#[test]
fn b052_growing_farm_prereq_and_round_food() {
    let mut g = test_game(2);
    g.public.round = 4; // completed_rounds = 3
                        // Only 2 pasture spaces -> prereq fails.
    g.public.players[0].farm[2].tile = Tile::Pasture { id: 0 };
    g.public.players[0].farm[3].tile = Tile::Pasture { id: 0 };
    let mut hand = vec!["B052".to_string()];
    g.public.players[0].supply.clay = 2;
    g.public.players[0].supply.reed = 1;
    assert!(agricola_re_ai::cards::play(
        &g.card_set,
        &mut hand,
        &mut g.public.players[0],
        "B052",
        CardKind::MinorImprovement,
        g.public.round,
        0
    )
    .is_err());
    // Add 3rd pasture space -> playable!
    g.public.players[0].farm[4].tile = Tile::Pasture { id: 0 };
    assert!(agricola_re_ai::cards::play(
        &g.card_set,
        &mut hand,
        &mut g.public.players[0],
        "B052",
        CardKind::MinorImprovement,
        g.public.round,
        0
    )
    .is_ok());
    g.public.players[0].played_cards.pop();

    let food_before = g.public.players[0].supply.food;
    g.public.players[0].played_cards.push("B052".into());
    let mut p = EventPayload::new(EventTiming::OnPlay, 0);
    p.played_card_id = Some("B052".into());
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.food, food_before + 4);
}

#[test]
fn b124_trimmer_once_per_work_phase_and_new_pasture_gate() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("B124".into());

    // Subdividing without enclosing new spaces (min_spaces = 0) does NOT fire.
    let mut p0 = EventPayload::new(EventTiming::AfterFenceBuild, 0);
    p0.new_pasture_spaces = 0;
    dispatch_event_rules(&g.card_set, &mut g.public, &p0);
    assert_eq!(g.public.players[0].supply.stone, 0);

    // Enclosing >=1 new pasture space fires once -> +2 stone.
    let mut p1 = EventPayload::new(EventTiming::AfterFenceBuild, 0);
    p1.new_pasture_spaces = 2;
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.stone, 2);

    // Second fence build in same work phase is blocked by OncePerWorkPhase!
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.stone, 2);

    // Next work phase clears card_uses_work_phase -> fires again!
    g.public.card_uses_work_phase.clear();
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.stone, 4);
}

#[test]
fn b140_farmyard_worker_requires_goods_placed_this_phase() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("B140".into());
    let food_before = g.public.players[0].supply.food;

    // 0 goods placed -> does not fire.
    let p = EventPayload::new(EventTiming::AfterWorkPhase, 0);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.food, food_before);

    // >=1 good placed -> fires +2 food.
    g.public.farmyard_goods_placed_this_phase = vec![1];
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
}

#[test]
fn c020_mole_plow_round_9_prereq_and_extra_plow() {
    let mut g = test_game(2);
    g.public.players[0].supply.wood = 3;
    g.public.players[0].supply.food = 1;
    let mut hand = vec!["C020".to_string()];
    assert!(agricola_re_ai::cards::play(
        &g.card_set,
        &mut hand,
        &mut g.public.players[0],
        "C020",
        CardKind::MinorImprovement,
        8,
        0
    )
    .is_err());
    assert!(agricola_re_ai::cards::play(
        &g.card_set,
        &mut hand,
        &mut g.public.players[0],
        "C020",
        CardKind::MinorImprovement,
        9,
        0
    )
    .is_ok());
    g.public.players[0].played_cards.pop();

    g.public.players[0].played_cards.push("C020".into());
    let fields_before = g.public.players[0].fields();
    let mut p = EventPayload::new(EventTiming::AfterWorkerSpace, 0);
    p.used_space = Some(Space::Farmland);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].fields(), fields_before + 1);
}

#[test]
fn c053_gypsys_crock_exact_two_goods_cooking() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("C053".into());
    let food0 = g.public.players[0].supply.food;

    // 1 good -> does not fire.
    let mut p1 = EventPayload::new(EventTiming::AfterCookingConversion, 0);
    p1.cooking_goods_converted = 1;
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.food, food0);

    // Exactly 2 goods -> +1 food.
    let mut p2 = EventPayload::new(EventTiming::AfterCookingConversion, 0);
    p2.cooking_goods_converted = 2;
    dispatch_event_rules(&g.card_set, &mut g.public, &p2);
    assert_eq!(g.public.players[0].supply.food, food0 + 1);
}

#[test]
fn c071_slurry_and_d115_fodder_planter_breeding_phase() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("C071".into());
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 2;

    // Only 1 animal type bred -> C071 does not fire.
    let mut p1 = EventPayload::new(EventTiming::HarvestBreedingPhase, 0);
    p1.animal_types_bred = 1;
    p1.baby_animals_gained = 1;
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.grain, 2);

    // 2 animal types bred -> C071 sows!
    let mut p2 = EventPayload::new(EventTiming::HarvestBreedingPhase, 0);
    p2.animal_types_bred = 2;
    p2.baby_animals_gained = 2;
    dispatch_event_rules(&g.card_set, &mut g.public, &p2);
    assert_eq!(g.public.players[0].supply.grain, 1);

    // D115 Fodder Planter: sows up to baby_animals_gained empty fields.
    g.public.players[1].played_cards.push("D115".into());
    g.public.players[1].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[1].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[1].supply.grain = 2;
    let mut p3 = EventPayload::new(EventTiming::HarvestBreedingPhase, 1);
    p3.baby_animals_gained = 1;
    dispatch_event_rules(&g.card_set, &mut g.public, &p3);
    assert_eq!(g.public.players[1].supply.grain, 1);
}

#[test]
fn c100_butler_end_scoring_round_11_and_rooms_gt_family() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("C100".into());
    g.public.players[0].farm[10].tile = Tile::Room; // 3 rooms > 2 family

    // Played in round 12 -> no bonus.
    g.public
        .card_played_round
        .entry(0)
        .or_default()
        .insert("C100".into(), 12);
    let s12 = score_with_cards_in_state(&g.public, 0, &g.card_set);
    assert_eq!(s12.categories.get("card_bonus").copied(), Some(0));

    // Played in round 11 -> +4 bonus!
    g.public
        .card_played_round
        .entry(0)
        .or_default()
        .insert("C100".into(), 11);
    let s11 = score_with_cards_in_state(&g.public, 0, &g.card_set);
    assert_eq!(s11.categories.get("card_bonus").copied(), Some(4));
}

#[test]
fn c110_home_brewer_after_field_phase_once_per_harvest() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("C110".into());
    g.public.players[0].supply.grain = 2;
    let food0 = g.public.players[0].supply.food;

    let p = EventPayload::new(EventTiming::AfterFieldPhase, 0);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, food0 + 3);

    // Second dispatch in same harvest is capped by OncePerHarvest.
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.grain, 1);
}

#[test]
fn c145_forest_reviewer_pair_occupancy_any_player() {
    let mut g = test_game(4);
    g.public.players[0].played_cards.push("C145".into());
    // Forest used while Grove is NOT occupied -> does not fire.
    let mut p1 = EventPayload::new(EventTiming::AfterWorkerSpace, 1);
    p1.used_space = Some(Space::Forest);
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // Now Grove IS occupied and opponent uses Forest -> owner gains 1 reed!
    g.public.used.insert(Space::Grove);
    dispatch_event_rules(&g.card_set, &mut g.public, &p1);
    assert_eq!(g.public.players[0].supply.reed, 1);
}

#[test]
fn c149_resource_recycler_and_d077_recycled_brick_renovation() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("C149".into());
    g.public.players[0].played_cards.push("D077".into());
    g.public.players[0].house = House::Clay;
    g.public.players[0].supply.food = 2;
    let rooms0 = g.public.players[0].rooms();

    // Another player (1) renovates 3 rooms to Stone -> C149 builds 1 clay room for 2 food, D077 gains 3 clay.
    let mut p = EventPayload::new(EventTiming::AfterRenovation, 1);
    p.renovated_to = Some(House::Stone);
    p.rooms_renovated = 3;
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].rooms(), rooms0 + 1);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert_eq!(g.public.players[0].supply.clay, 3);

    // Owner (0) renovating to Stone triggers D077 (AnyPlayer) but NOT C149 (OtherPlayerOnly).
    g.public.players[0].supply.food = 2;
    let rooms1 = g.public.players[0].rooms();
    let mut p_self = EventPayload::new(EventTiming::AfterRenovation, 0);
    p_self.renovated_to = Some(House::Stone);
    p_self.rooms_renovated = 2;
    dispatch_event_rules(&g.card_set, &mut g.public, &p_self);
    assert_eq!(g.public.players[0].rooms(), rooms1);
    assert_eq!(g.public.players[0].supply.clay, 5);
}

#[test]
fn d076_social_benefits_harvest_feeding_end_zero_food() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("D076".into());
    g.public.players[0].supply.food = 1;

    let p = EventPayload::new(EventTiming::HarvestFeedingEnd, 0);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.wood, 0);

    g.public.players[0].supply.food = 0;
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.players[0].supply.clay, 1);
}

#[test]
fn d098_transactor_before_final_harvest_takes_board_building_resources() {
    let mut g = test_game(2);
    g.public.round = 14;
    g.public.players[0].played_cards.push("D098".into());
    g.public.accumulations.insert(Space::Forest, 3);
    g.public.accumulations.insert(Space::ClayPit, 2);
    g.public.accumulations.insert(Space::ReedBank, 1);
    g.public.accumulations.insert(Space::Fishing, 5); // food, not building resource

    let p = EventPayload::new(EventTiming::BeforeFinalHarvest, 0);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.wood, 3);
    assert_eq!(g.public.players[0].supply.clay, 2);
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(
        g.public.accumulations.get(&Space::Fishing).copied(),
        Some(5)
    );
}

#[test]
fn d101_sugar_baker_places_paid_food_on_grain_utilization() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("D101".into());
    g.public.players[0].supply.food = 2;

    let mut p = EventPayload::new(EventTiming::AfterWorkerSpace, 0);
    p.used_space = Some(Space::GrainUtilization);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.food, 1);
    assert_eq!(g.public.players[0].bonus_points, 1);
    assert_eq!(
        space_good_amount(&g.public, Space::GrainUtilization, Some(Good::Food)),
        1
    );
}

#[test]
fn d110_fish_farmer_per_space_fishing_thresholds() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("D110".into());
    let food0 = g.public.players[0].supply.food;

    // Fishing = 2: ReedBank (>=1) fires, ClayPit (>=2) fires, Forest (>=3) does NOT fire.
    g.public.accumulations.insert(Space::Fishing, 2);
    for (sp, expected_delta) in [
        (Space::ReedBank, 2),
        (Space::ClayPit, 4),
        (Space::Forest, 4),
    ] {
        let mut p = EventPayload::new(EventTiming::AfterWorkerSpace, 0);
        p.used_space = Some(sp);
        dispatch_event_rules(&g.card_set, &mut g.public, &p);
        assert_eq!(g.public.players[0].supply.food, food0 + expected_delta);
    }
}

#[test]
fn d142_potato_planter_mutually_exclusive_space_occupancy() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("D142".into());

    // Owner occupies ClayPit, ReedBank is unoccupied -> +1 vegetable.
    g.public
        .space_occupant_players
        .insert(Space::ClayPit, vec![0]);
    let p = EventPayload::new(EventTiming::AfterWorkPhase, 0);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.vegetable, 1);

    // Next round: both occupied -> does NOT fire.
    g.public.card_uses.clear();
    g.public
        .space_occupant_players
        .insert(Space::ReedBank, vec![1]);
    dispatch_event_rules(&g.card_set, &mut g.public, &p);
    assert_eq!(g.public.players[0].supply.vegetable, 1);
}

#[test]
fn e053_boar_spear_excludes_harvest_breeding() {
    let mut g = test_game(2);
    g.public.players[0].played_cards.push("E053".into());
    g.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: Some(Animal::Boar),
        quantity: 2,
    });
    let food0 = g.public.players[0].supply.food;

    // From harvest breeding -> does NOT fire.
    let mut p_breed = EventPayload::new(EventTiming::AfterGoodGain, 0);
    p_breed.gained_animal = Some(Animal::Boar);
    p_breed.from_harvest_breeding = true;
    dispatch_event_rules(&g.card_set, &mut g.public, &p_breed);
    assert_eq!(g.public.players[0].supply.food, food0);

    // Outside harvest breeding -> converts 1 boar to 4 food!
    let mut p_mkt = EventPayload::new(EventTiming::AfterGoodGain, 0);
    p_mkt.gained_animal = Some(Animal::Boar);
    p_mkt.from_harvest_breeding = false;
    dispatch_event_rules(&g.card_set, &mut g.public, &p_mkt);
    assert_eq!(g.public.players[0].supply.food, food0 + 4);
    assert_eq!(g.public.players[0].animal_count(Animal::Boar), 1);
}

#[test]
fn e065_almsbag_e105_pioneer_e114_shed_builder_e157_e158_e163() {
    let mut g = test_game(4);
    g.public.round = 5; // completed_rounds = 4 -> floor(4/2) = 2 grain
    g.public.accumulations.clear();
    g.public.revealed = vec![RoundCard::MajorImprovement, RoundCard::WesternQuarry];

    // E065 Almsbag
    g.public.players[0].played_cards.push("E065".into());
    let mut p65 = EventPayload::new(EventTiming::OnPlay, 0);
    p65.played_card_id = Some("E065".into());
    dispatch_event_rules(&g.card_set, &mut g.public, &p65);
    assert_eq!(g.public.players[0].supply.grain, 2);

    // E105 Pioneer (on play + before using most recently revealed round space)
    let food0 = g.public.players[0].supply.food;
    let bld0 = g.public.players[0].supply.building_total();
    g.public.players[0].played_cards.push("E105".into());
    let mut p105 = EventPayload::new(EventTiming::OnPlay, 0);
    p105.played_card_id = Some("E105".into());
    dispatch_event_rules(&g.card_set, &mut g.public, &p105);
    assert_eq!(g.public.players[0].supply.food, food0 + 1);
    assert_eq!(g.public.players[0].supply.building_total(), bld0 + 1);

    let mut p105_use = EventPayload::new(EventTiming::BeforeWorkerPlacement, 0);
    p105_use.used_space = Some(Space::WesternQuarry); // most recently revealed
    dispatch_event_rules(&g.card_set, &mut g.public, &p105_use);
    assert_eq!(g.public.players[0].supply.food, food0 + 2);
    assert_eq!(g.public.players[0].supply.building_total(), bld0 + 2);

    // E114 Shed Builder (1st/2nd -> grain, 3rd/4th -> vegetable)
    g.public.players[0].played_cards.push("E114".into());
    let gr0 = g.public.players[0].supply.grain;
    let veg0 = g.public.players[0].supply.vegetable;
    for ord in 1..=4u8 {
        let mut st = EventPayload::new(EventTiming::AfterStableConstruction, 0);
        st.stable_ordinal = Some(ord);
        dispatch_event_rules(&g.card_set, &mut g.public, &st);
    }
    assert_eq!(g.public.players[0].supply.grain, gr0 + 2);
    assert_eq!(g.public.players[0].supply.vegetable, veg0 + 2);

    // E157 Usufructuary (player 1 plays as their 1st occupation while player 0 has 2 occupations)
    let p1_food0 = g.public.players[1].supply.food;
    g.public.players[1].played_cards.push("E157".into());
    let mut p157 = EventPayload::new(EventTiming::OnPlay, 1);
    p157.played_card_id = Some("E157".into());
    dispatch_event_rules(&g.card_set, &mut g.public, &p157);
    assert_eq!(g.public.players[1].supply.food, p1_food0 + 2);

    // E158 Stone Custodian (food per stone accumulation space holding stone)
    g.public.players[1].played_cards.push("E158".into());
    g.public.accumulations.insert(Space::WesternQuarry, 2);
    g.public.accumulations.insert(Space::EasternQuarry, 1);
    let p1_food1 = g.public.players[1].supply.food;
    let p158 = EventPayload::new(EventTiming::AfterWorkPhase, 1);
    dispatch_event_rules(&g.card_set, &mut g.public, &p158);
    assert_eq!(g.public.players[1].supply.food, p1_food1 + 2);

    // E163 Patroness (after playing another occupation from hand)
    g.public.players[2].played_cards.push("E163".into());
    let bld2 = g.public.players[2].supply.building_total();
    // Self-play does not trigger.
    let mut p163_self = EventPayload::new(EventTiming::AfterOccupation, 2);
    p163_self.played_card_id = Some("E163".into());
    p163_self.played_card_kind = Some(CardKind::Occupation);
    dispatch_event_rules(&g.card_set, &mut g.public, &p163_self);
    assert_eq!(g.public.players[2].supply.building_total(), bld2);
    // Subsequent occupation triggers +1 building resource.
    let mut p163_next = EventPayload::new(EventTiming::AfterOccupation, 2);
    p163_next.played_card_id = Some("B124".into());
    p163_next.played_card_kind = Some(CardKind::Occupation);
    dispatch_event_rules(&g.card_set, &mut g.public, &p163_next);
    assert_eq!(g.public.players[2].supply.building_total(), bld2 + 1);
}

#[test]
fn cooking_improvement_predicate_works_with_event_foundation() {
    let mut g = test_game(2);
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    let mut p = EventPayload::new(EventTiming::AfterImprovement, 0);
    p.played_improvement = Some(Improvement::Fireplace2);
    assert!(eval_condition(
        &ConditionExpr::ImprovementMatches {
            is_major: Some(true),
            is_cooking: Some(true),
            is_baking: Some(true),
        },
        &g.card_set,
        &g.public,
        0,
        "TEST",
        &p,
    ));
}

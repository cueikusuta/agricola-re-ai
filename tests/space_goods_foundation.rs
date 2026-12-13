//! Common space-goods foundation & 18-card scenario tests (t_f888c449):
//! A056, A082, A108, A137, A164, B028, B081, C036, C093, C102, C114, C130,
//! D019, D068, D098, D101, D138, E166.

use agricola_re_ai::breeding::BreedingPlan;
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::pending::{
    PendingKind, PendingResolution, SpaceGoodsPendingAction, Transition,
};
use agricola_re_ai::registry::build_default_registry;

fn simple_action(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn all_space_goods_defs() -> Vec<CardDefinition> {
    let mut defs = Vec::new();
    defs.extend(verified_band_a_cards());
    defs.extend(verified_band_b_cards());
    defs.extend(verified_band_c_cards());
    defs.extend(verified_band_d_cards());
    defs.extend(verified_band_e_cards());
    defs
}

fn dummy_card(id: String, kind: CardKind) -> CardDefinition {
    CardDefinition {
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn ensure_revealed(g: &mut Game, card: RoundCard) {
    if !g.public.revealed.contains(&card) {
        g.hidden_round_deck.retain(|c| *c != card);
        g.public.revealed.push(card);
    }
    g.public.round = g.public.revealed.len() as u8;
}

fn game_with_played_card(players: usize, owner: usize, card_id: &str) -> Game {
    let target = all_space_goods_defs()
        .into_iter()
        .find(|c| c.id == card_id)
        .unwrap_or_else(|| panic!("target card {card_id} not found"));
    let mut defs = Vec::new();
    let mut hands = Vec::with_capacity(players);
    for seat in 0..players {
        let mut h = Vec::with_capacity(14);
        for i in 0..7 {
            let oid = format!("DUMMY_OCC_{seat}_{i}");
            defs.push(dummy_card(oid.clone(), CardKind::Occupation));
            h.push(oid);
        }
        for i in 0..7 {
            let mid = format!("DUMMY_MIN_{seat}_{i}");
            defs.push(dummy_card(mid.clone(), CardKind::MinorImprovement));
            h.push(mid);
        }
        hands.push(h);
    }
    defs.push(target);
    let set = CardSet { definitions: defs };
    let cfg = Config {
        players,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut g =
        Game::with_cards_and_hands_with_start_player(cfg, set, hands, owner).expect("game init");
    for h in &mut g.cards.hands {
        h.retain(|c| c != card_id);
    }
    g.cards.undealt.retain(|c| c != card_id);
    g.public.players[owner]
        .played_cards
        .push(card_id.to_owned());
    g.public.active_player = owner;
    g.public.start_player = owner;
    g
}

fn accept_space_goods(g: &mut Game, idx: usize) {
    let res = g
        .resolve_pending_and_resume(PendingResolution::SpaceGoodsChoice {
            selected: Some(idx),
        })
        .expect("resolve accept");
    assert!(matches!(res, Transition::Completed));
}

fn decline_space_goods(g: &mut Game) {
    let res = g
        .resolve_pending_and_resume(PendingResolution::SpaceGoodsChoice { selected: None })
        .expect("resolve decline");
    assert!(matches!(res, Transition::Completed));
}

#[test]
fn registry_contains_all_18_space_goods_cards() {
    let reg = build_default_registry().expect("default registry builds");
    let expected = [
        "A056", "A082", "A108", "A137", "A164", "B028", "B081", "C036", "C093", "C102", "C114",
        "C130", "C156", "D019", "D068", "D098", "D101", "D138", "E166",
    ];
    for id in expected {
        assert!(
            reg.card_id(id).is_some(),
            "card {id} must be registered in build_default_registry"
        );
    }
}

#[test]
fn foundation_heterogeneous_extra_goods_and_serialization_roundtrip() {
    let mut g = game_with_played_card(2, 0, "A056");
    // Empty space_extra_goods must be omitted from JSON (LOG_VERSION=5 compatibility).
    let json_clean = serde_json::to_string(&g.public).expect("serialize");
    assert!(!json_clean.contains("space_extra_goods"));
    assert!(!json_clean.contains("consecutive_turn_player"));

    // Place heterogeneous stone on Forest and food on non-accumulation GrainUtilization.
    g.public
        .place_good_on_space(Space::Forest, Good::Stone, 2, 2);
    g.public
        .place_good_on_space(Space::GrainUtilization, Good::Food, 3, 2);
    assert_eq!(g.public.space_good_count(Space::Forest, Good::Stone, 2), 2);
    assert_eq!(
        g.public
            .space_good_count(Space::GrainUtilization, Good::Food, 2),
        3
    );

    // Roundtrip serialization preserves space_extra_goods.
    let saved = serde_json::to_string(&g).expect("save");
    let mut loaded: Game = serde_json::from_str(&saved).expect("load");
    assert_eq!(
        loaded
            .public
            .space_good_count(Space::Forest, Good::Stone, 2),
        2
    );

    // Player 1 visits Forest (no A056): takes both native wood and extra stone.
    loaded.public.active_player = 1;
    let stone_before = loaded.public.players[1].supply.stone;
    let wood_before = loaded.public.players[1].supply.wood;
    let forest_wood = loaded
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    loaded
        .apply(simple_action(Space::Forest))
        .expect("visit forest");
    assert_eq!(
        loaded.public.players[1].supply.wood,
        wood_before + forest_wood
    );
    assert_eq!(loaded.public.players[1].supply.stone, stone_before + 2);
    assert!(!loaded.public.space_extra_goods.contains_key(&Space::Forest));
}

#[test]
fn a056_basket_accept_and_decline() {
    // Accept path: use Forest (3 wood) -> exchange 2 wood for 3 food, 2 wood placed on Forest.
    let mut g = game_with_played_card(2, 0, "A056");
    let food0 = g.public.players[0].supply.food;
    let t = g
        .apply_with_plans(
            simple_action(Space::Forest),
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("use forest");
    assert!(matches!(
        t,
        Transition::Paused(ref p)
            if matches!(p.kind, PendingKind::SpaceGoodsChoice { ref source_card, .. } if source_card == "A056")
    ));
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.wood, 1); // 3 - 2
    assert_eq!(g.public.players[0].supply.food, food0 + 3);
    assert_eq!(g.public.accumulations.get(&Space::Forest).copied(), Some(2));

    // Decline path: keep all 3 wood, Forest remains empty.
    let mut g2 = game_with_played_card(2, 0, "A056");
    let food2 = g2.public.players[0].supply.food;
    g2.apply_with_plans(
        simple_action(Space::Forest),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use forest");
    decline_space_goods(&mut g2);
    assert_eq!(g2.public.players[0].supply.wood, 3);
    assert_eq!(g2.public.players[0].supply.food, food2);
    assert_eq!(g2.public.accumulations.get(&Space::Forest).copied(), None);
}

#[test]
fn a082_work_certificate_takes_from_4_plus_space_only() {
    let mut g = game_with_played_card(2, 0, "A082");
    g.public.accumulations.insert(Space::Forest, 6);
    g.public.accumulations.insert(Space::ClayPit, 4);
    g.public.accumulations.insert(Space::ReedBank, 3); // below 4

    // Using Forest empties Forest, so only ClayPit (>= 4) qualifies after action!
    let t = g
        .apply_with_plans(
            simple_action(Space::Forest),
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("use forest");
    let Transition::Paused(p) = t else {
        panic!("expected A082 pause");
    };
    let PendingKind::SpaceGoodsChoice {
        action:
            SpaceGoodsPendingAction::TakeFromAccumulation {
                eligible_spaces, ..
            },
        ..
    } = p.kind
    else {
        panic!("expected TakeFromAccumulation");
    };
    assert_eq!(eligible_spaces, vec![Space::ClayPit]);
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(
        g.public.accumulations.get(&Space::ClayPit).copied(),
        Some(3)
    );
}

#[test]
fn a108_mushroom_collector_exchanges_1_wood_for_2_food_to_space() {
    let mut g = game_with_played_card(2, 0, "A108");
    let food0 = g.public.players[0].supply.food;
    g.apply_with_plans(
        simple_action(Space::Forest),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use forest");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.wood, 2);
    assert_eq!(g.public.players[0].supply.food, food0 + 2);
    assert_eq!(g.public.accumulations.get(&Space::Forest).copied(), Some(1));
}

#[test]
fn a137_riverine_shepherd_takes_from_paired_space() {
    let mut g = game_with_played_card(3, 0, "A137");
    // Ensure SheepMarket is revealed and has 1 sheep, ReedBank has 2 reed.
    ensure_revealed(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);
    g.public.accumulations.insert(Space::ReedBank, 2);

    // Use ReedBank -> takes 1 sheep from SheepMarket (pet slot in house is free).
    g.apply_with_plans(
        simple_action(Space::ReedBank),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use reed bank");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.reed, 2);
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(
        g.public
            .animal_accumulations
            .get(&Space::SheepMarket)
            .copied(),
        None
    );
}

#[test]
fn a164_wood_worker_exchanges_1_wood_for_1_sheep_and_requires_taken_wood() {
    let mut g = game_with_played_card(4, 0, "A164");
    g.apply_with_plans(
        simple_action(Space::Forest),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use forest");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.wood, 2);
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(g.public.accumulations.get(&Space::Forest).copied(), Some(1));

    // When 0 wood is on Forest, A164 must NOT trigger even if player already has wood in supply.
    let mut g2 = game_with_played_card(4, 0, "A164");
    g2.public.accumulations.remove(&Space::Forest);
    g2.public.players[0].supply.wood = 5;
    let t = g2
        .apply_with_plans(
            simple_action(Space::Forest),
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("use empty forest");
    assert!(matches!(t, Transition::Completed));
    assert_eq!(g2.public.players[0].animal_count(Animal::Sheep), 0);
}

#[test]
fn b028_forestry_studies_returns_2_wood_and_plays_free_occupation() {
    let mut g = game_with_played_card(2, 0, "B028");
    // Put an occupation ("A108") in player 0's hand, and give 0 food (must play free).
    g.cards.hands[0].clear();
    g.cards.hands[0].push("DUMMY_OCC_0_0".to_owned());
    g.public.players[0].supply.food = 0;

    g.apply_with_plans(
        simple_action(Space::Forest),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use forest");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.wood, 1); // 3 - 2
    assert_eq!(g.public.accumulations.get(&Space::Forest).copied(), Some(2));
    assert!(g.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "DUMMY_OCC_0_0"));
    assert_eq!(g.public.players[0].supply.food, 0);
}

#[test]
fn b081_handcart_takes_at_start_round_when_threshold_met() {
    let mut g = game_with_played_card(2, 0, "B081");
    // Set Forest to 3 wood so after +3 replenishment at start_round it reaches 6 (>= 6).
    g.public.accumulations.insert(Space::Forest, 3);
    g.public.accumulations.insert(Space::ClayPit, 1); // becomes 2 (< 5)
    g.public.accumulations.insert(Space::ReedBank, 1); // becomes 2 (< 4)

    g.start_round().expect("start round");
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.accumulations.get(&Space::Forest).copied(), Some(5));
}

#[test]
fn c036_clay_deposit_exchanges_1_clay_for_1_bonus_point_to_space() {
    let mut g = game_with_played_card(2, 0, "C036");
    g.public.accumulations.insert(Space::ClayPit, 2);
    g.apply_with_plans(
        simple_action(Space::ClayPit),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use clay pit");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].bonus_points, 1);
    assert_eq!(
        g.public.accumulations.get(&Space::ClayPit).copied(),
        Some(1)
    );
}

#[test]
fn c093_inner_districts_director_places_stone_and_grants_consecutive_turn() {
    let mut g = game_with_played_card(2, 0, "C093");
    g.public.accumulations.insert(Space::ClayPit, 2);

    // Player 0 uses Forest -> places 1 stone on ClayPit and gets immediate consecutive turn!
    g.apply_with_plans(
        simple_action(Space::Forest),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use forest");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.active_player, 0); // consecutive turn!
    assert_eq!(g.public.workers_placed[0], 1);
    assert_eq!(g.public.space_good_count(Space::ClayPit, Good::Stone, 2), 1);

    // Player 0 places second worker on ClayPit -> receives BOTH 2 clay and the 1 stone!
    g.apply_with_plans(
        simple_action(Space::ClayPit),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use clay pit");
    decline_space_goods(&mut g);
    assert_eq!(g.public.players[0].supply.clay, 2);
    assert_eq!(g.public.players[0].supply.stone, 1);
    assert_eq!(g.public.active_player, 1); // now advances to player 1
}

#[test]
fn c102_tree_guard_places_4_wood_on_forest_for_bundle() {
    let mut g = game_with_played_card(2, 0, "C102");
    g.public.players[0].supply.wood = 2; // +3 from Forest = 5 >= 4
    g.apply_with_plans(
        simple_action(Space::Forest),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use forest");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.wood, 1);
    assert_eq!(g.public.players[0].supply.stone, 2);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.accumulations.get(&Space::Forest).copied(), Some(4));
}

#[test]
fn c114_soil_scientist_both_clay_and_stone_arms() {
    // Clay arm: place 1 stone on ClayPit -> 2 grain; next visitor gets stone.
    let mut g = game_with_played_card(2, 0, "C114");
    g.public.players[0].supply.stone = 1;
    g.apply_with_plans(
        simple_action(Space::ClayPit),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use clay pit");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.stone, 0);
    assert_eq!(g.public.players[0].supply.grain, 2);
    assert_eq!(g.public.space_good_count(Space::ClayPit, Good::Stone, 2), 1);

    // Stone arm: place 2 clay on WesternQuarry -> 1 vegetable; next visitor gets 2 clay.
    let mut g2 = game_with_played_card(2, 0, "C114");
    ensure_revealed(&mut g2, RoundCard::WesternQuarry);
    g2.public.accumulations.insert(Space::WesternQuarry, 1);
    g2.public.players[0].supply.clay = 2;
    g2.apply_with_plans(
        simple_action(Space::WesternQuarry),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use western quarry");
    accept_space_goods(&mut g2, 0);
    assert_eq!(g2.public.players[0].supply.clay, 0);
    assert_eq!(g2.public.players[0].supply.vegetable, 1);
    assert_eq!(
        g2.public
            .space_good_count(Space::WesternQuarry, Good::Clay, 2),
        2
    );
}

#[test]
fn c130_outskirts_director_places_2_reed_and_grants_consecutive_turn() {
    let mut g = game_with_played_card(3, 0, "C130");
    g.public.accumulations.insert(Space::Grove, 2);
    g.public.accumulations.insert(Space::Hollow, 1);

    g.apply_with_plans(
        simple_action(Space::Grove),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use grove");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.active_player, 0);
    assert_eq!(g.public.space_good_count(Space::Hollow, Good::Reed, 3), 2);

    // Second consecutive turn visits Hollow -> gets 1 clay + 2 reed!
    g.apply_with_plans(
        simple_action(Space::Hollow),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use hollow");
    decline_space_goods(&mut g);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.reed, 2);
    assert_eq!(g.public.active_player, 1);
}

#[test]
fn d019_pulverizer_plow_returns_1_clay_and_plows_1_field() {
    let mut g = game_with_played_card(2, 0, "D019");
    g.public.accumulations.insert(Space::ClayPit, 2);
    g.apply_with_plans(
        simple_action(Space::ClayPit),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use clay pit");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(
        g.public.accumulations.get(&Space::ClayPit).copied(),
        Some(1)
    );
    let fields = g.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();
    assert_eq!(fields, 1);
}

#[test]
fn d068_small_basket_3p_vs_4p_reed_return() {
    // 3P: reed is paid to general supply (NOT placed on ReedBank).
    let mut g3 = game_with_played_card(3, 0, "D068");
    g3.public.accumulations.insert(Space::ReedBank, 2);
    g3.apply_with_plans(
        simple_action(Space::ReedBank),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use reed bank 3p");
    accept_space_goods(&mut g3, 0);
    assert_eq!(g3.public.players[0].supply.reed, 1);
    assert_eq!(g3.public.players[0].supply.vegetable, 1);
    assert_eq!(g3.public.accumulations.get(&Space::ReedBank).copied(), None);

    // 4P: reed IS placed back on ReedBank.
    let mut g4 = game_with_played_card(4, 0, "D068");
    g4.public.accumulations.insert(Space::ReedBank, 2);
    g4.apply_with_plans(
        simple_action(Space::ReedBank),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use reed bank 4p");
    accept_space_goods(&mut g4, 0);
    assert_eq!(g4.public.players[0].supply.reed, 1);
    assert_eq!(g4.public.players[0].supply.vegetable, 1);
    assert_eq!(
        g4.public.accumulations.get(&Space::ReedBank).copied(),
        Some(1)
    );
}

#[test]
fn d098_transactor_takes_all_board_building_resources_before_final_harvest() {
    let mut g = game_with_played_card(2, 0, "D098");
    g.public.revealed.append(&mut g.hidden_round_deck);
    g.public.round = 14;
    // Set up last worker placement of round 14.
    g.public.work_quota = vec![2, 2];
    g.public.workers_placed = vec![1, 2];
    for s in [Space::MeetingPlace, Space::FarmExpansion, Space::Farmland] {
        g.public.used.insert(s);
        g.public.space_occupants.insert(s, 1);
    }
    g.public.active_player = 0;
    // Plenty of food so feeding succeeds cleanly.
    g.public.players[0].supply.food = 10;
    g.public.players[1].supply.food = 10;
    // Board building resources + food (food must NOT be taken).
    g.public.accumulations.clear();
    g.public.accumulations.insert(Space::Forest, 6);
    g.public.accumulations.insert(Space::ClayPit, 3);
    g.public.accumulations.insert(Space::ReedBank, 2);
    g.public.accumulations.insert(Space::Fishing, 4);
    g.public
        .place_good_on_space(Space::GrainUtilization, Good::Stone, 2, 2);

    let feed = vec![FeedingPlan::default(); 2];
    let breed = vec![
        BreedingPlan::simple(&g.public.players[0]),
        BreedingPlan::simple(&g.public.players[1]),
    ];
    g.apply_with_plans(
        simple_action(Space::DayLaborer),
        Some(feed),
        Some(breed),
        &SimpleHarvestDetails,
    )
    .expect("finish round 14");

    assert!(g.public.finished);
    assert_eq!(g.public.players[0].supply.wood, 6);
    assert_eq!(g.public.players[0].supply.clay, 3);
    assert_eq!(g.public.players[0].supply.reed, 2);
    assert_eq!(g.public.players[0].supply.stone, 2);
    // Fishing food remains untouched on board.
    assert_eq!(
        g.public.accumulations.get(&Space::Fishing).copied(),
        Some(4)
    );
}

#[test]
fn d101_sugar_baker_places_food_on_grain_utilization_for_next_visitor() {
    let mut g = game_with_played_card(2, 0, "D101");
    ensure_revealed(&mut g, RoundCard::GrainUtilization);
    g.public.players[0].supply.food = 3;
    // Give player 0 an empty field and 1 grain so GrainUtilization is legal.
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 1;

    g.apply_with_plans(
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: agricola_re_ai::model::Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        },
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use grain utilization");
    accept_space_goods(&mut g, 0);
    assert_eq!(g.public.players[0].supply.food, 2);
    assert_eq!(g.public.players[0].bonus_points, 1);
    assert_eq!(
        g.public
            .space_good_count(Space::GrainUtilization, Good::Food, 2),
        1
    );

    // Advance to next round and let player 1 use GrainUtilization -> receives the 1 food!
    g.public.used.remove(&Space::GrainUtilization);
    g.public.active_player = 1;
    let p1_food = g.public.players[1].supply.food;
    g.public.players[1].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[1].supply.grain = 1;
    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: agricola_re_ai::model::Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .expect("p1 uses grain utilization");
    assert_eq!(g.public.players[1].supply.food, p1_food + 1);
    assert_eq!(
        g.public
            .space_good_count(Space::GrainUtilization, Good::Food, 2),
        0
    );
}

#[test]
fn d138_pet_lover_triggers_only_on_exactly_1_animal() {
    let mut g = game_with_played_card(3, 0, "D138");
    ensure_revealed(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);
    let food0 = g.public.players[0].supply.food;

    let plan = AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![],
        to_stables: vec![],
        pet: true,
        cook: 0,
        discard: 0,
        to_cards: vec![],
    };
    g.apply_with_plans(
        Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(plan.clone()),
        },
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use sheep market with 1");
    accept_space_goods(&mut g, 0);
    // 1 sheep left on SheepMarket, player keeps 1 sheep + 3 food + 1 grain!
    assert_eq!(
        g.public
            .animal_accumulations
            .get(&Space::SheepMarket)
            .copied(),
        Some(1)
    );
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(g.public.players[0].supply.food, food0 + 3);
    assert_eq!(g.public.players[0].supply.grain, 1);

    // With 2 sheep on SheepMarket, D138 must NOT trigger.
    let mut g2 = game_with_played_card(3, 0, "D138");
    ensure_revealed(&mut g2, RoundCard::SheepMarket);
    g2.public.animal_accumulations.insert(Space::SheepMarket, 2);
    let plan2 = AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![],
        to_stables: vec![],
        pet: true,
        cook: 0,
        discard: 1,
        to_cards: vec![],
    };
    let t = g2
        .apply_with_plans(
            Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(plan2),
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("use sheep market with 2");
    assert!(matches!(t, Transition::Completed));
    assert_eq!(g2.public.players[0].supply.grain, 0);
}

#[test]
fn e166_roastmaster_moves_food_between_fishing_and_traveling_players_for_cattle() {
    let mut g = game_with_played_card(4, 0, "E166");
    g.public.accumulations.insert(Space::Fishing, 2);
    g.public.accumulations.insert(Space::TravelingPlayers, 1);
    let food0 = g.public.players[0].supply.food;

    g.apply_with_plans(
        simple_action(Space::Fishing),
        None,
        None,
        &SimpleHarvestDetails,
    )
    .expect("use fishing");
    accept_space_goods(&mut g, 0);
    // Took 2 food from Fishing, moved 1 food to TravelingPlayers -> net +1 food, +1 cattle, TravelingPlayers has 2 food.
    assert_eq!(g.public.players[0].supply.food, food0 + 1);
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 1);
    assert_eq!(
        g.public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied(),
        Some(2)
    );
}

#[test]
fn c156_hoof_caregiver_unrevealed_noop_and_revealed_gain() {
    // Case 1 (2026-12-08 human decision Option 2): CattleMarket NOT revealed -> playable, no-op.
    let mut g = game_with_played_card(4, 0, "A056");
    let c156_def = all_space_goods_defs()
        .into_iter()
        .find(|c| c.id == "C156")
        .expect("C156 definition");
    let mut defs = g.card_set.definitions.clone();
    defs.push(c156_def);
    g.card_set = std::sync::Arc::new(CardSet { definitions: defs });
    g.cards.hands[0].push("C156".to_owned());
    g.public.revealed.retain(|r| *r != RoundCard::CattleMarket);
    g.public.round = g.public.revealed.len() as u8;
    let food0 = g.public.players[0].supply.food;

    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C156".to_owned(),
        },
    })
    .expect("C156 playable when CattleMarket unrevealed");
    assert!(g.public.players[0].played_cards.iter().any(|c| c == "C156"));
    assert_eq!(
        g.public
            .animal_accumulations
            .get(&Space::CattleMarket)
            .copied(),
        None
    );
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, food0);

    // Case 2: CattleMarket revealed with 2 cattle -> adds 1 (total 3), gains 3 grain + 3 food.
    let mut g2 = game_with_played_card(4, 0, "A056");
    let c156_def2 = all_space_goods_defs()
        .into_iter()
        .find(|c| c.id == "C156")
        .expect("C156 definition");
    let mut defs2 = g2.card_set.definitions.clone();
    defs2.push(c156_def2);
    g2.card_set = std::sync::Arc::new(CardSet { definitions: defs2 });
    g2.cards.hands[0].push("C156".to_owned());
    ensure_revealed(&mut g2, RoundCard::CattleMarket);
    g2.public
        .animal_accumulations
        .insert(Space::CattleMarket, 2);
    let food2 = g2.public.players[0].supply.food;

    g2.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C156".to_owned(),
        },
    })
    .expect("C156 playable when CattleMarket revealed");
    assert_eq!(
        g2.public
            .animal_accumulations
            .get(&Space::CattleMarket)
            .copied(),
        Some(3)
    );
    assert_eq!(g2.public.players[0].supply.grain, 3);
    assert_eq!(g2.public.players[0].supply.food, food2 + 3);
}

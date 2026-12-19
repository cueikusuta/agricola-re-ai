//! End-to-end tests for the `place_on_round_spaces` foundation and the 14
//! solo-unlock cards (A046, C047, C166, D047, D057, D078, D120, E041–E046,
//! E104), plus B043 料理店 (Chophouse) from the band B pool — the first
//! after-worker-space user of the foundation with two spaces carrying
//! different spans (Grain Seeds → next 3 rounds, Vegetable Seeds → next 2).
use super::*;
use crate::card_events::{dispatch_after_worker, dispatch_play, dispatch_start_round};
use crate::model::{
    Animal, Crop, Good, Improvement, Pasture, Player, RoundSpacePayload, Space, Tile,
};
use crate::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

fn combined_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_c_cards());
    definitions.extend(verified_band_d_cards());
    definitions.extend(verified_band_e_cards());
    CardSet { definitions, ..Default::default() }
..Default::default()
}

/// `combined_set` plus the band B pool for B043 料理店 (Chophouse). The deck
/// letters are disjoint, so extending cannot duplicate an id; keeping the
/// extension local leaves the shared `combined_set` harness untouched for
/// the existing A/C/D/E tests.
fn b043_set() -> CardSet {
    let mut definitions = combined_set().definitions;
    definitions.extend(verified_band_b_cards());
    CardSet { definitions }
}

fn dummy_occ(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn set_with_dummy_occs(count: usize) -> CardSet {
    let mut set = combined_set();
    for i in 0..count {
        set.definitions.push(dummy_occ(&format!("TEST_OCC_{i}")));
    }
    set
}

fn play_card_in_round(
    set: &CardSet,
    player: &mut Player,
    card_id: &str,
    round: u8,
) -> Result<(), String> {
    let def = set
        .definition(card_id)
        .ok_or_else(|| format!("missing card {card_id}"))?;
    if !can_play(set, def, player, round, 0) {
        return Err(format!("cannot play {card_id}"));
    }
    for &(good, amount) in &def.cost {
        let cur = player.supply.get(good);
        player.supply.set(good, cur - amount);
    }
    player.played_cards.push(card_id.to_owned());
    let mut cards = CardState::default();
    let mut players = vec![player.clone()];
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        card_id,
        0,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &card_use_limits,
        &mut pending,
        false,
    )?;
    *player = players.into_iter().next().unwrap();
    Ok(())
}

fn worker_after(set: &CardSet, player: &mut Player, space: Space, round: u8) {
    let mut cards = CardState::default();
    let mut players = vec![player.clone()];
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();
    dispatch_after_worker(
        set,
        0,
        space,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        round,
        0,
        &used_spaces,
        &mut accumulations,
        &animal_accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
        &mut well_food_schedule,
    )
    .unwrap();
    *player = players.into_iter().next().unwrap();
}

fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
    let mut cards = CardState::default();
    let mut players = vec![player.clone()];
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        set,
        &mut players,
        &mut cards,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .unwrap();
    *player = players.into_iter().next().unwrap();
}

#[test]
fn all_14_cards_are_registered_in_default_registry() {
    let reg = build_default_registry().unwrap();
    for id in [
        "A046", "C047", "C166", "D047", "D057", "D078", "D120", "E041", "E042", "E043", "E044",
        "E045", "E046", "E104",
    ] {
        assert!(
            reg.get_by_external(id).is_some(),
            "card {id} must be registered in build_default_registry()"
        );
    }
}

#[test]
fn a046_claw_knife_requires_exact_one_pasture_and_schedules_on_sheep_market() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 2;

    // 0 pastures -> cannot play
    assert!(play_card_in_round(&set, &mut p, "A046", 6).is_err());

    // 2 pastures -> cannot play (must be EXACTLY 1)
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2],
        animal: None,
        quantity: 0,
    });
    p.pastures.push(Pasture {
        id: 2,
        cells: vec![3],
        animal: None,
        quantity: 0,
    });
    assert!(play_card_in_round(&set, &mut p, "A046", 6).is_err());

    // Exactly 1 pasture -> legal play
    p.pastures.pop();
    play_card_in_round(&set, &mut p, "A046", 6).unwrap();
    assert_eq!(p.supply.wood, 1);

    // Using non-SheepMarket space does not schedule food
    worker_after(&set, &mut p, Space::Forest, 6);
    assert!(p.round_space_deliveries.is_empty());

    // Using SheepMarket in round 6 schedules 1 food on rounds 7 and 8
    worker_after(&set, &mut p, Space::SheepMarket, 6);
    assert_eq!(p.round_space_deliveries.get(&7).map(Vec::len), Some(1));
    assert_eq!(p.round_space_deliveries.get(&8).map(Vec::len), Some(1));

    // Using SheepMarket again in round 7 stacks on round 8 and schedules round 9
    collect_round(&set, &mut p, 7);
    assert_eq!(p.supply.food, 1);
    worker_after(&set, &mut p, Space::SheepMarket, 7);
    assert_eq!(p.round_space_deliveries.get(&8).map(Vec::len), Some(2));
    assert_eq!(p.round_space_deliveries.get(&9).map(Vec::len), Some(1));

    collect_round(&set, &mut p, 8);
    assert_eq!(p.supply.food, 3);
    collect_round(&set, &mut p, 9);
    assert_eq!(p.supply.food, 4);

    // Late use in round 14 schedules nothing past round 14
    worker_after(&set, &mut p, Space::SheepMarket, 14);
    assert!(p.round_space_deliveries.is_empty());
}

// ---------------------------------------------------------------------------
// B043 料理店 (Chophouse): Grain Seeds marks the next 3 round spaces with
// 1 food each, Vegetable Seeds the next 2; every marked food is collected at
// the start of its round. Contract: data/bga-card-tests/B043.json
// (B043-normal / B043-not-triggered) + data/bga-card-specs/B043.json.
// ---------------------------------------------------------------------------

/// Definition parity with the printed card (spec `identity`/`play`/`effects`):
/// minor improvement, 1 printed point, no prerequisites, the printed OR cost
/// "2 木/2 レンガ" as the A004-style alternative-cost choice, and the two
/// after-worker-space placements (3 rounds / 2 rounds) plus round-start
/// collection.
#[test]
fn b043_chophouse_definition_matches_printed_card() {
    let set = b043_set();
    let card = set.definition("B043").expect("B043 in the extended pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.points, 1, "printed_points is 1");
    assert_eq!(
        card.cost,
        vec![],
        "the OR cost rides OnPlayPayAlternativeCost, not the base cost list"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(
        !card
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
        "B043 prints no prerequisites"
    );
    assert_eq!(
        card.effects,
        vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Wood, 2)], vec![(Good::Clay, 2)]],
            },
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::GrainSeeds],
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::VegetableSeeds],
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ]
    );
}

/// `B043-normal` (grain_seeds → food marked on the next 3 rounds, paid at
/// each round start) and `B043-not-triggered` (an unrelated space marks
/// nothing), including the round-14 cap.
#[test]
fn b043_grain_seeds_marks_next_three_round_spaces_and_collects() {
    let set = b043_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 2; // covers the printed 2-wood branch of the OR cost
    play_card_in_round(&set, &mut p, "B043", 6).unwrap();

    // B043-not-triggered: Farmland is not a seed space, nothing is marked.
    worker_after(&set, &mut p, Space::Farmland, 6);
    assert!(p.round_space_deliveries.is_empty());

    // B043-normal: Grain Seeds in round 6 marks rounds 7, 8 and 9 with 1 food.
    worker_after(&set, &mut p, Space::GrainSeeds, 6);
    for round in [7_u8, 8, 9] {
        assert_eq!(
            p.round_space_deliveries.get(&round).map(Vec::len),
            Some(1),
            "round {round} must carry exactly one 1-food marking"
        );
    }
    assert_eq!(p.round_space_deliveries.get(&10), None, "only 3 rounds");

    // Each marking is collected at the start of its own round.
    collect_round(&set, &mut p, 7);
    assert_eq!(p.supply.food, 1);
    collect_round(&set, &mut p, 8);
    assert_eq!(p.supply.food, 2);
    collect_round(&set, &mut p, 9);
    assert_eq!(p.supply.food, 3);
    assert!(p.round_space_deliveries.is_empty());

    // Round-14 cap: a round-13 use can only mark the remaining round 14.
    worker_after(&set, &mut p, Space::GrainSeeds, 13);
    assert_eq!(p.round_space_deliveries.len(), 1);
    assert_eq!(p.round_space_deliveries.get(&14).map(Vec::len), Some(1));
}

/// Vegetable Seeds marks only the next 2 round spaces (the spec's second
/// effect row), independent of the Grain Seeds span.
#[test]
fn b043_vegetable_seeds_marks_next_two_round_spaces() {
    let set = b043_set();
    let mut p = Player::new(0, 0);
    p.supply.clay = 2; // covers the printed 2-clay branch of the OR cost
    play_card_in_round(&set, &mut p, "B043", 5).unwrap();

    worker_after(&set, &mut p, Space::VegetableSeeds, 5);
    let mut marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    marked.sort_unstable();
    assert_eq!(
        marked,
        vec![6, 7],
        "Vegetable Seeds marks exactly the next 2 round spaces"
    );

    collect_round(&set, &mut p, 6);
    collect_round(&set, &mut p, 7);
    assert_eq!(p.supply.food, 2);
    assert!(p.round_space_deliveries.is_empty());
}

/// The printed cost "2 木/2 レンガ" is an OR choice: the card is playable
/// with either whole branch, never with a mix, and the engine's explicit
/// choice pays exactly the selected branch.
#[test]
fn b043_alternative_cost_is_2_wood_or_2_clay() {
    let set = b043_set();
    let card = set.definition("B043").expect("B043 in the extended pool");
    let mut p = Player::new(0, 0);
    assert!(!can_play(&set, card, &p, 1, 0), "no resources at all");
    p.supply.wood = 1;
    p.supply.clay = 1;
    assert!(
        !can_play(&set, card, &p, 1, 0),
        "1 wood + 1 clay covers neither branch"
    );
    p.supply.wood = 2;
    p.supply.clay = 0;
    assert!(can_play(&set, card, &p, 1, 0), "2 wood pays option 0");
    p.supply.wood = 0;
    p.supply.clay = 2;
    assert!(can_play(&set, card, &p, 1, 0), "2 clay pays option 1");

    // The engine's choice validates and pays one whole branch.
    p.supply.wood = 2;
    p.supply.clay = 2;
    validate_minor_choice(card, &p, 0).expect("option 0 = 2 wood");
    validate_minor_choice(card, &p, 1).expect("option 1 = 2 clay");
    apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay 2 clay");
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.wood, 2, "the clay branch never touches the wood");
}

#[test]
fn c047_garden_claw_places_up_to_3x_planted_fields_capped_at_round_14() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    // 2 planted fields (1 grain, 1 vegetable) and 1 empty field
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    p.farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p.farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };

    // Played in round 10: 2 * 3 = 6 wanted, but only rounds 11..=14 (4 spaces) exist
    play_card_in_round(&set, &mut p, "C047", 10).unwrap();
    let scheduled_rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(scheduled_rounds, vec![11, 12, 13, 14]);
    for r in 11..=14 {
        collect_round(&set, &mut p, r);
    }
    assert_eq!(p.supply.food, 4);

    // Played earlier (round 3) with 2 planted fields -> 6 spaces: rounds 4..=9
    let mut p2 = Player::new(0, 0);
    p2.supply.wood = 1;
    p2.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    p2.farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    play_card_in_round(&set, &mut p2, "C047", 3).unwrap();
    let scheduled_rounds2: Vec<u8> = p2.round_space_deliveries.keys().copied().collect();
    assert_eq!(scheduled_rounds2, vec![4, 5, 6, 7, 8, 9]);
}

#[test]
fn c166_cattle_whisperer_is_4p_only_and_places_cattle_at_plus_5_and_8() {
    let set = combined_set();
    let def = set.definition("C166").unwrap();
    assert!(def.effects.iter().any(|e| matches!(
        e,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        }
    )));

    // Played in round 3 -> cattle on rounds 8 and 11
    let mut p = Player::new(0, 0);
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
    });
    play_card_in_round(&set, &mut p, "C166", 3).unwrap();
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![8, 11]);
    collect_round(&set, &mut p, 8);
    assert_eq!(p.animal_count(Animal::Cattle), 1);
    collect_round(&set, &mut p, 11);
    assert_eq!(p.animal_count(Animal::Cattle), 2);

    // Played in round 8 -> 8+5=13 placed, 8+8=16 dropped
    let mut p2 = Player::new(0, 0);
    play_card_in_round(&set, &mut p2, "C166", 8).unwrap();
    let rounds2: Vec<u8> = p2.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds2, vec![13]);
}

#[test]
fn d047_churchyard_requires_10_cards_in_front_and_places_2_food_on_remaining_rounds() {
    let set = set_with_dummy_occs(9);
    let mut p = Player::new(0, 0);
    p.supply.stone = 1;
    p.supply.reed = 1;

    // 9 occupations in front -> not enough
    for i in 0..9 {
        p.played_cards.push(format!("TEST_OCC_{i}"));
    }
    assert!(play_card_in_round(&set, &mut p, "D047", 10).is_err());

    // Add 1 major improvement -> 10 cards in front -> legal
    p.improvements.push(Improvement::Well);
    play_card_in_round(&set, &mut p, "D047", 10).unwrap();
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![11, 12, 13, 14]);
    for r in 11..=14 {
        collect_round(&set, &mut p, r);
    }
    assert_eq!(p.supply.food, 8);
}

#[test]
fn d057_wholesale_market_places_1_food_on_remaining_rounds_and_zero_on_round_14() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.supply.vegetable = 2;
    play_card_in_round(&set, &mut p, "D057", 9).unwrap();
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![10, 11, 12, 13, 14]);
    for r in 10..=14 {
        collect_round(&set, &mut p, r);
    }
    assert_eq!(p.supply.food, 5);

    let mut p_late = Player::new(0, 0);
    p_late.supply.wood = 1;
    p_late.supply.vegetable = 2;
    play_card_in_round(&set, &mut p_late, "D057", 14).unwrap();
    assert!(p_late.round_space_deliveries.is_empty());
}

#[test]
fn d078_reed_pond_requires_3_occupations_and_places_reed_on_next_3_rounds() {
    let set = set_with_dummy_occs(3);
    let mut p = Player::new(0, 0);
    p.played_cards.push("TEST_OCC_0".into());
    p.played_cards.push("TEST_OCC_1".into());
    assert!(play_card_in_round(&set, &mut p, "D078", 5).is_err());

    p.played_cards.push("TEST_OCC_2".into());
    play_card_in_round(&set, &mut p, "D078", 5).unwrap();
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![6, 7, 8]);
    for r in 6..=8 {
        collect_round(&set, &mut p, r);
    }
    assert_eq!(p.supply.reed, 3);
}

#[test]
fn d120_clay_deliveryman_places_clay_on_unplayed_rounds_6_to_14() {
    let set = combined_set();
    // Played in round 1 -> rounds 6..=14
    let mut p1 = Player::new(0, 0);
    play_card_in_round(&set, &mut p1, "D120", 1).unwrap();
    let rounds1: Vec<u8> = p1.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds1, vec![6, 7, 8, 9, 10, 11, 12, 13, 14]);
    for r in 6..=14 {
        collect_round(&set, &mut p1, r);
    }
    assert_eq!(p1.supply.clay, 9);

    // Played in round 10 -> only unplayed rounds 11..=14
    let mut p2 = Player::new(0, 0);
    play_card_in_round(&set, &mut p2, "D120", 10).unwrap();
    let rounds2: Vec<u8> = p2.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds2, vec![11, 12, 13, 14]);
}

#[test]
fn e041_muddy_waters_alternates_food_and_clay_on_remaining_even_rounds() {
    let set = set_with_dummy_occs(5);
    let mut p = Player::new(0, 0);
    for i in 0..4 {
        p.played_cards.push(format!("TEST_OCC_{i}"));
    }
    assert!(play_card_in_round(&set, &mut p, "E041", 5).is_err());

    p.played_cards.push("TEST_OCC_4".into());
    // Played in round 5 -> remaining even rounds: 6(food), 8(clay), 10(food), 12(clay), 14(food)
    play_card_in_round(&set, &mut p, "E041", 5).unwrap();
    assert_eq!(
        p.round_space_deliveries.get(&6).unwrap()[0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1
        }
    );
    assert_eq!(
        p.round_space_deliveries.get(&8).unwrap()[0].payload,
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1
        }
    );
    assert_eq!(
        p.round_space_deliveries.get(&10).unwrap()[0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1
        }
    );
    assert_eq!(
        p.round_space_deliveries.get(&12).unwrap()[0].payload,
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1
        }
    );
    assert_eq!(
        p.round_space_deliveries.get(&14).unwrap()[0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1
        }
    );
    for r in [6, 8, 10, 12, 14] {
        collect_round(&set, &mut p, r);
    }
    assert_eq!(p.supply.food, 3);
    assert_eq!(p.supply.clay, 2);
}

#[test]
fn e042_water_gully_requires_well_and_places_cattle_grain_cattle() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.stone = 1;
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
    });
    assert!(play_card_in_round(&set, &mut p, "E042", 5).is_err());

    p.improvements.push(Improvement::Well);
    play_card_in_round(&set, &mut p, "E042", 5).unwrap();
    collect_round(&set, &mut p, 6);
    assert_eq!(p.animal_count(Animal::Cattle), 1);
    assert_eq!(p.supply.grain, 0);
    collect_round(&set, &mut p, 7);
    assert_eq!(p.supply.grain, 1);
    collect_round(&set, &mut p, 8);
    assert_eq!(p.animal_count(Animal::Cattle), 2);
}

#[test]
fn e043_barn_cats_scales_rounds_with_stables_1_to_4() {
    let set = combined_set();
    // 0 stables -> prereq fails
    let mut p0 = Player::new(0, 0);
    assert!(play_card_in_round(&set, &mut p0, "E043", 4).is_err());

    for (stables, expected_rounds) in [(1usize, 2usize), (2, 3), (3, 4), (4, 5)] {
        let mut p = Player::new(0, 0);
        for i in 0..stables {
            p.farm[2 + i].stable = true;
        }
        play_card_in_round(&set, &mut p, "E043", 4).unwrap();
        assert_eq!(p.round_space_deliveries.len(), expected_rounds);
    }
}

#[test]
fn e044_fodder_beets_and_e045_fruit_ladder_target_remaining_odd_and_even_rounds() {
    let set = combined_set();

    // E044: prereq 3 fields, remaining odd rounds
    let mut p_odd = Player::new(0, 0);
    p_odd.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p_odd.farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(play_card_in_round(&set, &mut p_odd, "E044", 6).is_err());
    p_odd.farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    play_card_in_round(&set, &mut p_odd, "E044", 6).unwrap();
    let odd_rounds: Vec<u8> = p_odd.round_space_deliveries.keys().copied().collect();
    assert_eq!(odd_rounds, vec![7, 9, 11, 13]);

    // E045: cost 2 wood, remaining even rounds
    let mut p_even = Player::new(0, 0);
    p_even.supply.wood = 2;
    play_card_in_round(&set, &mut p_even, "E045", 5).unwrap();
    let even_rounds: Vec<u8> = p_even.round_space_deliveries.keys().copied().collect();
    assert_eq!(even_rounds, vec![6, 8, 10, 12, 14]);
}

#[test]
fn e046_waterlily_pond_requires_exact_2_occupations_and_places_2_rounds() {
    let set = set_with_dummy_occs(3);
    let mut p = Player::new(0, 0);
    p.played_cards.push("TEST_OCC_0".into());
    assert!(play_card_in_round(&set, &mut p, "E046", 8).is_err());

    p.played_cards.push("TEST_OCC_1".into());
    play_card_in_round(&set, &mut p, "E046", 8).unwrap();
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![9, 10]);

    // 3 occupations -> fails MaximumOccupations(2)
    let mut p3 = Player::new(0, 0);
    for i in 0..3 {
        p3.played_cards.push(format!("TEST_OCC_{i}"));
    }
    assert!(play_card_in_round(&set, &mut p3, "E046", 8).is_err());
}

#[test]
fn e104_spice_trader_places_3_veg_on_round_11_only_if_played_by_round_4() {
    let set = combined_set();

    // Played in round 4 -> 3 vegetables placed on round 11
    let mut p4 = Player::new(0, 0);
    play_card_in_round(&set, &mut p4, "E104", 4).unwrap();
    let rounds: Vec<u8> = p4.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![11]);
    collect_round(&set, &mut p4, 11);
    assert_eq!(p4.supply.vegetable, 3);

    // Played in round 5 -> still playable, but nothing placed
    let mut p5 = Player::new(0, 0);
    play_card_in_round(&set, &mut p5, "E104", 5).unwrap();
    assert!(p5.round_space_deliveries.is_empty());
}

#[test]
fn d147_trap_builder_definition_matches_printed_card() {
    let set = combined_set();
    let def = set.definition("D147").expect("D147 must exist");
    // data/bga-card-specs/D147.json: occupation, no cost, no prerequisite,
    // 0 printed points, 3-4 players only (MinimumPlayers(3) guard).
    assert_eq!(def.kind, CardKind::Occupation);
    assert!(def.cost.is_empty());
    assert_eq!(def.points, 0);
    assert!(def.effects.iter().any(|e| matches!(
        e,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3)
        }
    )));
    // Printed body: food 1, food 1, boar 1 on the next 3 round spaces in that
    // order (ledger card_text; spec effects[0] puts food at offsets 1/2 and
    // the boar at offset 3).
    let mut scheduled = None;
    for effect in &def.effects {
        if let CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
            spaces,
            targets,
            payloads,
        } = effect
        {
            scheduled = Some((spaces, targets, payloads));
        }
    }
    let (spaces, targets, payloads) = scheduled.expect("Day Laborer schedule must exist");
    assert_eq!(spaces, &vec![Space::DayLaborer]);
    match targets {
        RoundSpaceTargets::Offsets(offsets) => assert_eq!(offsets, &vec![1u8, 2, 3]),
        other => panic!("D147 must use explicit offsets, found {other:?}"),
    }
    assert_eq!(payloads.len(), 3);
    assert_eq!(
        payloads[0],
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );
    assert_eq!(
        payloads[1],
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );
    assert_eq!(
        payloads[2],
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );
    // spec effects[1]: the owner collects the goods at those round starts.
    assert!(def
        .effects
        .iter()
        .any(|e| matches!(e, CardEffect::StartRoundCollectOwnRoundSpace)));
}

#[test]
fn d147_day_laborer_places_food_food_boar_in_order_and_collects() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    play_card_in_round(&set, &mut p, "D147", 1).unwrap();

    // data/bga-card-tests/D147.json "D147-day-laborer-place-resources":
    // Day Laborer in round 1 -> food on 2, food on 3, boar on 4.
    worker_after(&set, &mut p, Space::DayLaborer, 1);
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![2, 3, 4]);
    assert_eq!(
        p.round_space_deliveries[&2][0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );
    assert_eq!(
        p.round_space_deliveries[&3][0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );
    assert_eq!(
        p.round_space_deliveries[&4][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );

    collect_round(&set, &mut p, 2);
    assert_eq!(p.supply.food, 1);
    collect_round(&set, &mut p, 3);
    assert_eq!(p.supply.food, 2);
    // The boar is placed through auto_animal_plan: with no pasture or stable
    // the free pet slot keeps it.
    collect_round(&set, &mut p, 4);
    assert_eq!(p.supply.food, 2);
    assert_eq!(p.animal_count(Animal::Boar), 1);
    assert_eq!(p.pet, Some(Animal::Boar));
    assert!(p.round_space_deliveries.is_empty());
}

#[test]
fn d147_other_spaces_do_not_trigger_and_overflow_round_14_is_dropped() {
    let set = combined_set();

    // data/bga-card-tests/D147.json "D147-other-action-no-effect".
    let mut p = Player::new(0, 0);
    play_card_in_round(&set, &mut p, "D147", 1).unwrap();
    worker_after(&set, &mut p, Space::Fishing, 1);
    assert!(p.round_space_deliveries.is_empty());

    // data/bga-card-tests/D147.json "D147-overflow-round-14": every target
    // round (15, 16, 17) is past the 14-round board, so nothing is placed.
    let mut p14 = Player::new(0, 0);
    play_card_in_round(&set, &mut p14, "D147", 14).unwrap();
    worker_after(&set, &mut p14, Space::DayLaborer, 14);
    assert!(p14.round_space_deliveries.is_empty());

    // Round 12 use: food on 13 and 14 survive; the boar at 15 is dropped.
    let mut p12 = Player::new(0, 0);
    play_card_in_round(&set, &mut p12, "D147", 12).unwrap();
    worker_after(&set, &mut p12, Space::DayLaborer, 12);
    let rounds12: Vec<u8> = p12.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds12, vec![13, 14]);
    assert_eq!(
        p12.round_space_deliveries[&14][0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );

    // Round 13 use: the printed order keeps the first food on 14; the second
    // food and the boar fall past the board.
    let mut p13 = Player::new(0, 0);
    play_card_in_round(&set, &mut p13, "D147", 13).unwrap();
    worker_after(&set, &mut p13, Space::DayLaborer, 13);
    let rounds13: Vec<u8> = p13.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds13, vec![14]);
    assert_eq!(
        p13.round_space_deliveries[&14][0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );
}

#[test]
fn d147_stacks_across_uses_and_cross_round_overlap_keeps_order() {
    let set = combined_set();

    // data/bga-card-tests/D147.json "D147-stacking-multiple-uses": two uses in
    // round 1 stack on every target round.
    let mut p = Player::new(0, 0);
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
    });
    play_card_in_round(&set, &mut p, "D147", 1).unwrap();
    worker_after(&set, &mut p, Space::DayLaborer, 1);
    worker_after(&set, &mut p, Space::DayLaborer, 1);
    assert_eq!(p.round_space_deliveries[&2].len(), 2);
    assert_eq!(p.round_space_deliveries[&3].len(), 2);
    assert_eq!(p.round_space_deliveries[&4].len(), 2);
    collect_round(&set, &mut p, 2);
    assert_eq!(p.supply.food, 2);
    collect_round(&set, &mut p, 3);
    assert_eq!(p.supply.food, 4);
    collect_round(&set, &mut p, 4);
    assert_eq!(p.supply.food, 4);
    assert_eq!(p.animal_count(Animal::Boar), 2);

    // Uses in rounds 2 and 3 overlap: round 4 holds the round-2 food and the
    // round-3 food, round 5 holds the round-2 boar and the round-3 food
    // (docs/vocab-design/future-round-deliveries.md).
    let mut q = Player::new(0, 0);
    q.pastures.push(Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
    });
    play_card_in_round(&set, &mut q, "D147", 2).unwrap();
    worker_after(&set, &mut q, Space::DayLaborer, 2);
    worker_after(&set, &mut q, Space::DayLaborer, 3);
    assert_eq!(q.round_space_deliveries[&3].len(), 1);
    assert_eq!(q.round_space_deliveries[&4].len(), 2);
    assert_eq!(q.round_space_deliveries[&5].len(), 2);
    assert_eq!(q.round_space_deliveries[&6].len(), 1);
    assert_eq!(
        q.round_space_deliveries[&5][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );
    assert_eq!(
        q.round_space_deliveries[&5][1].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    );
}

#[test]
fn d147_engine_day_laborer_is_owner_only_and_round_starts_collect() {
    use crate::engine::{Action, Detail};
    use crate::model::Config;
    use crate::Game;

    // D147 is a 3-4 player card, so the game must run at 3 players: game
    // entry projects player-guarded effects and rejects cards without active
    // effects at the chosen count. Effect-free fillers deal 7+7 to each seat
    // (the a121_extralessons.rs pattern) so exactly D147 can fire.
    let set0 = combined_set();
    let d147 = set0.definition("D147").expect("D147 must exist").clone();
    let mut definitions = vec![d147];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let have = definitions.iter().filter(|c| c.kind == kind).count();
        for index in have..21 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("D147_FILLER_{}_{index}", kind as u8),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    let mut game = Game::with_cards(
        Config {
            players: 3,
            seed: 0,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
    )
    .unwrap();
    // Put D147 into its holder's played area without the occupation-play
    // action (the same clean setup the C045 engine regression uses).
    let owner = game
        .cards
        .hands
        .iter()
        .position(|hand| hand.iter().any(|id| id == "D147"))
        .expect("D147 must be dealt");
    game.cards.hands[owner].retain(|id| id != "D147");
    game.public.players[owner].played_cards.push("D147".into());
    let others: Vec<usize> = (0..3).filter(|&seat| seat != owner).collect();
    // Seats start with 2 (start player) or 3 food (C045 engine precedent:
    // assert deltas against the starting stock).
    let food_before = game.public.players[owner].supply.food;

    // Each player has 2 workers; the per-seat queues below pick each seat's
    // spaces in any turn order and every round uses 6 distinct base-board
    // spaces.
    fn play_until_round(game: &mut Game, queues: &mut [Vec<Space>; 3], target: u8) {
        let mut guard = 0;
        while game.public.round < target {
            let active = game.public.active_player;
            let space = queues[active].remove(0);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("base-board action applies");
            guard += 1;
            assert!(guard < 12, "round must advance within one round of actions");
        }
    }

    // Round 1: the owner uses Day Laborer and schedules
    // food@2 / food@3 / boar@4.
    let mut queues: [Vec<Space>; 3] = Default::default();
    queues[owner] = vec![Space::DayLaborer, Space::Forest];
    queues[others[0]] = vec![Space::ClayPit, Space::ReedBank];
    queues[others[1]] = vec![Space::Fishing, Space::GrainSeeds];
    play_until_round(&mut game, &mut queues, 2);
    assert_eq!(game.public.round, 2);
    // +2 food from Day Laborer + 1 food collected at round 2 start.
    assert_eq!(game.public.players[owner].supply.food, food_before + 3);

    // Round 2: the first other seat uses Day Laborer. The card belongs to the
    // owner, so that use must not schedule anything (after-worker scans run
    // for the acting player's own played cards only).
    let mut queues: [Vec<Space>; 3] = Default::default();
    queues[owner] = vec![Space::Forest, Space::ClayPit];
    queues[others[0]] = vec![Space::DayLaborer, Space::ReedBank];
    queues[others[1]] = vec![Space::Fishing, Space::GrainSeeds];
    play_until_round(&mut game, &mut queues, 3);
    assert_eq!(game.public.round, 3);
    // +1 food collected at round 3 start; no extra delivery was scheduled.
    assert_eq!(game.public.players[owner].supply.food, food_before + 4);

    // Round 3: the other seat uses Day Laborer — same owner-only rule.
    // Round 4 starts by collecting the scheduled boar.
    let mut queues: [Vec<Space>; 3] = Default::default();
    queues[owner] = vec![Space::Forest, Space::GrainSeeds];
    queues[others[0]] = vec![Space::ClayPit, Space::Fishing];
    queues[others[1]] = vec![Space::ReedBank, Space::DayLaborer];
    play_until_round(&mut game, &mut queues, 4);
    assert_eq!(game.public.round, 4);
    let seat0 = &game.public.players[owner];
    assert_eq!(seat0.supply.food, food_before + 4);
    assert_eq!(seat0.animal_count(Animal::Boar), 1);
    assert_eq!(seat0.pet, Some(Animal::Boar));
    assert!(seat0.round_space_deliveries.is_empty());
    for seat in others {
        assert_eq!(game.public.players[seat].animal_count(Animal::Boar), 0);
        assert!(game.public.players[seat].round_space_deliveries.is_empty());
    }
}

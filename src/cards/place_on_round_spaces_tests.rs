//! End-to-end tests for the `place_on_round_spaces` foundation and the 14
//! solo-unlock cards (A046, C047, C166, D047, D057, D078, D120, E041–E046,
//! E104), plus B043 料理店 (Chophouse) — the first after-worker-space user of
//! the foundation with two spaces carrying different spans (Grain Seeds → next
//! 3 rounds, Vegetable Seeds → next 2). B043's definition now lives in
//! `src/cards/per_card/B043.rs` (Issue #3109) and reaches this harness through
//! the per-card collector that `verified_band_a_cards` appends.
//! A047 格子垣 (Trellises) covers the on-play variant whose target count is
//! the fence total already built when the card is played.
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
    CardSet { definitions }
}

/// The B043 料理店 (Chophouse) harness. The card is a per-card file now
/// (`src/cards/per_card/B043.rs`, Issue #3109), so it arrives through
/// `verified_band_a_cards` -- `combined_set` already carries it and no band B
/// extension is needed. The named helper stays so the four B043 tests below
/// keep saying which card they exercise.
fn b043_set() -> CardSet {
    combined_set()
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

// ---------------------------------------------------------------------------
// A047 格子垣 (Trellises): the on-play `place_on_round_spaces` variant whose
// target count is the fence total the owner has ALREADY built when the card
// is played. Contract: data/bga-card-specs/A047.json + data/bga-card-tests/
// A047.json (A047-normal / A047-more-rounds). Printed text: place 1 food
// each, immediately, on the upcoming round spaces up to the number of fences
// built, and take that food at each round's start — so the schedule is fixed
// at play time, bounded by both the fence count and the upcoming rounds, and
// paid at one food per round start.
// ---------------------------------------------------------------------------

/// Definition parity with the printed card (spec `identity`/`play`/`effects`):
/// minor improvement, printed cost 1 wood, 0 points, no prerequisites, one
/// on-play placement whose targets resolve to the fences built at play time,
/// and the shared round-start collection.
#[test]
fn a047_trellises_definition_matches_printed_card() {
    let set = combined_set();
    let card = set.definition("A047").expect("A047 in the band A pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)], "printed cost is 1 wood");
    assert_eq!(card.points, 0, "printed_points is 0");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(
        !card
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
        "A047 prints no prerequisites"
    );
    assert_eq!(
        card.effects,
        vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::PerFenceBuilt,
                action: None,
                from_supply: false,
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ]
    );
}

/// Cost payment: the printed 1 wood gates the play — without it the card is
/// not playable (food is no substitute; A047 prints no exchange), and
/// playing spends exactly one wood.
#[test]
fn a047_costs_one_wood_and_is_unplayable_without_it() {
    let set = combined_set();
    let card = set.definition("A047").expect("A047 in the band A pool");

    let mut broke = Player::new(0, 0);
    broke.supply.food = 5;
    assert!(
        !can_play(&set, card, &broke, 5, 0),
        "0 wood cannot pay the printed 1 wood, even with food in stock"
    );

    let mut funded = Player::new(0, 0);
    funded.supply.wood = 1;
    assert!(can_play(&set, card, &funded, 5, 0));
    play_card_in_round(&set, &mut funded, "A047", 5).unwrap();
    assert_eq!(funded.supply.wood, 0, "the play pays the printed 1 wood");
    assert!(funded.played_cards.iter().any(|id| id == "A047"));
}

/// Condition not met: with zero fences built the printed count is 0, so the
/// play only pays the cost and marks no round space; the next round start
/// collects nothing.
#[test]
fn a047_with_zero_fences_places_nothing() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    play_card_in_round(&set, &mut p, "A047", 5).unwrap();
    assert_eq!(p.supply.wood, 0, "the play still pays the printed cost");
    assert!(
        p.round_space_deliveries.is_empty(),
        "0 fences marks nothing"
    );
    collect_round(&set, &mut p, 6);
    assert_eq!(
        p.supply.food, 0,
        "nothing to collect at the next round start"
    );
}

/// Timing: the fence count is read when the card is played. Fences built
/// AFTER the play neither extend the schedule nor add food, and each marked
/// round pays exactly its own single food at its round start.
#[test]
fn a047_counts_only_fences_built_before_the_play() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.fences.insert((0, 0));
    p.fences.insert((0, 1));
    play_card_in_round(&set, &mut p, "A047", 5).unwrap();
    // Two fences at play time mark exactly rounds 6 and 7.
    assert_eq!(p.round_space_deliveries.get(&6).map(Vec::len), Some(1));
    assert_eq!(p.round_space_deliveries.get(&7).map(Vec::len), Some(1));
    assert_eq!(p.round_space_deliveries.get(&8), None);

    // Three more fences after the play change nothing: the schedule was
    // already written from the play-time count.
    for x in 1..=3u8 {
        p.fences.insert((x, 0));
    }
    assert_eq!(p.fences.len(), 5);
    assert_eq!(
        p.round_space_deliveries.len(),
        2,
        "fences built after the play do not extend the schedule"
    );
    assert_eq!(p.round_space_deliveries.get(&8), None);

    // Each marked round start pays its own single food — never per fence.
    collect_round(&set, &mut p, 6);
    assert_eq!(p.supply.food, 1);
    collect_round(&set, &mut p, 7);
    assert_eq!(p.supply.food, 2);
    // Round 8 holds no A047 food despite the fences built since the play.
    collect_round(&set, &mut p, 8);
    assert_eq!(p.supply.food, 2);
    assert!(p.round_space_deliveries.is_empty());
}

/// Target-range boundaries: the schedule is bounded by BOTH printed limits —
/// the fence count ("すでに建設した柵の本数まで") and the upcoming round
/// spaces, which end at round 14. Rounds past 14 never start, so they are
/// never marked.
#[test]
fn a047_target_range_is_capped_by_fences_and_by_round_14() {
    let set = combined_set();

    // Contract case A047-normal: 3 fences in round 5 mark rounds 6/7/8.
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    for x in 0..3u8 {
        p.fences.insert((x, 0));
    }
    play_card_in_round(&set, &mut p, "A047", 5).unwrap();
    let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(marked, vec![6, 7, 8]);

    // Contract case A047-more-rounds: 8 fences in round 5 mark exactly 8
    // spaces (rounds 6-13). The fence count, not the game end, binds — the
    // record's old expectation of 10 exceeded both printed bounds.
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    for x in 0..8u8 {
        p.fences.insert((x, 0));
    }
    play_card_in_round(&set, &mut p, "A047", 5).unwrap();
    let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(marked, vec![6, 7, 8, 9, 10, 11, 12, 13]);

    // More fences than upcoming round spaces: 8 fences in round 7 can only
    // mark rounds 8-14 (7 spaces) — nothing is stored past the last round.
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    for x in 0..8u8 {
        p.fences.insert((x, 0));
    }
    play_card_in_round(&set, &mut p, "A047", 7).unwrap();
    let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(marked, vec![8, 9, 10, 11, 12, 13, 14]);

    // The fence cap itself clips at the game end: 14 fences in round 1 can
    // only reach the 13 live upcoming rounds (2-14); the +14 offset falls
    // past round 14 and is dropped.
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    for x in 0..14u8 {
        p.fences.insert((x, 0));
    }
    play_card_in_round(&set, &mut p, "A047", 1).unwrap();
    assert_eq!(p.round_space_deliveries.len(), 13);
    assert_eq!(p.round_space_deliveries.get(&2).map(Vec::len), Some(1));
    assert_eq!(p.round_space_deliveries.get(&14).map(Vec::len), Some(1));

    // Played in the last round there is no upcoming round space at all:
    // the play resolves but marks nothing.
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.fences.insert((0, 0));
    play_card_in_round(&set, &mut p, "A047", 14).unwrap();
    assert!(p.round_space_deliveries.is_empty());
}

/// Multi-seat variant of `play_card_in_round` for the owner-scope cases.
fn play_card_for_seat(
    set: &CardSet,
    players: &mut [Player],
    seat: usize,
    card_id: &str,
    round: u8,
) {
    let def = set
        .definition(card_id)
        .unwrap_or_else(|| panic!("missing card {card_id}"));
    assert!(
        can_play(set, def, &players[seat], round, 0),
        "cannot play {card_id}"
    );
    for &(good, amount) in &def.cost {
        let cur = players[seat].supply.get(good);
        players[seat].supply.set(good, cur - amount);
    }
    players[seat].played_cards.push(card_id.to_owned());
    let mut cards = CardState::default();
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        seat,
        card_id,
        0,
        &mut cards,
        players,
        &mut improvement_market,
        &mut delayed_well,
        round,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &card_use_limits,
        &mut pending,
        false,
    )
    .unwrap();
}

/// Multi-seat round-start collection (the `collect_round` counterpart).
fn collect_round_for_seats(set: &CardSet, players: &mut [Player], round: u8) {
    let mut cards = CardState::default();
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
        players,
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
}

/// Owner scope: two seats playing A047 in the same round each mark by their
/// OWN fence count into their own schedule, and collections stay per seat.
#[test]
fn a047_schedule_and_collection_are_per_owner() {
    let set = combined_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].supply.wood = 2;
    players[1].supply.wood = 2;
    players[0].fences.insert((0, 0)); // seat 0: one fence
    for x in 0..3u8 {
        players[1].fences.insert((x, 0)); // seat 1: three fences
    }

    play_card_for_seat(&set, &mut players, 0, "A047", 5);
    play_card_for_seat(&set, &mut players, 1, "A047", 5);

    assert_eq!(
        players[0].round_space_deliveries.len(),
        1,
        "seat 0: 1 fence"
    );
    assert_eq!(
        players[0].round_space_deliveries.get(&6).map(Vec::len),
        Some(1)
    );
    assert_eq!(
        players[1].round_space_deliveries.len(),
        3,
        "seat 1: 3 fences"
    );
    for round in [6_u8, 7, 8] {
        assert_eq!(
            players[1].round_space_deliveries.get(&round).map(Vec::len),
            Some(1),
            "seat 1 marks round {round} exactly once"
        );
    }

    // Collections are per seat: every owner collects only its own markings.
    collect_round_for_seats(&set, &mut players, 6);
    assert_eq!(players[0].supply.food, 1);
    assert_eq!(players[1].supply.food, 1);
    collect_round_for_seats(&set, &mut players, 8);
    assert_eq!(
        players[0].supply.food, 1,
        "seat 0 marked nothing on round 8"
    );
    assert_eq!(players[1].supply.food, 2);
    assert!(players[0].round_space_deliveries.is_empty());
    assert_eq!(
        players[1].round_space_deliveries.len(),
        1,
        "round 7 is left"
    );
}

/// Engine-level cost payment (`Game::apply` on Meeting Place): the real play
/// path pays exactly the printed 1 wood, and a seat without the wood cannot
/// play A047 at all.
#[test]
fn a047_engine_play_pays_one_wood_or_rejects_without_it() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, RoundCard};
    use crate::Game;

    /// The basic 2-player set plus A047, dealt as explicit hands with seat 0
    /// as start player (the A045 engine-scenario pattern): seat 0 holds A047
    /// plus six filler minors and seven filler occupations, seat 1 seven of
    /// each, so neither the start player nor the card placement depends on
    /// deal randomness.
    fn game_with_a047_in_hand() -> Game {
        let mut set = verified_basic_card_set(2).expect("basic set");
        if set.definition("A047").is_none() {
            set.definitions.push(
                verified_band_a_cards()
                    .into_iter()
                    .find(|card| card.id == "A047")
                    .unwrap(),
            );
        }
        let mut hands = vec![vec!["A047".to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "A047");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(cards.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(Config::default(), set, hands, 0).unwrap()
    }

    // The play happens with one wood left after a REAL four-segment fence:
    // the fences are built through the engine's Fencing space so the actor
    // farm invariants stay valid, and the play-time fence count is four.
    // The game opens at round 1 (from_card_state runs start_round), so the
    // round-1 play marks rounds 2..=5 and the assertions below check rounds
    // 2 and 3.
    let mut game = game_with_a047_in_hand();
    game.public.revealed.push(RoundCard::Fencing);
    game.public.players[0].supply.wood = 5;
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
        },
    })
    .expect("fencing one cell applies");
    assert_eq!(
        game.public.players[0].fences.len(),
        4,
        "a single-cell pasture adds four fence segments"
    );
    // Advance past seat 1 so seat 0 (holding A047) acts on Meeting Place.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("seat 1 takes Day Laborer");
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A047".to_owned(),
        },
    })
    .expect("A047 with one wood applies on Meeting Place");
    let seat0 = &game.public.players[0];
    assert_eq!(seat0.supply.wood, 0, "the printed 1-wood cost is paid");
    assert!(seat0.played_cards.iter().any(|id| id == "A047"));
    assert_eq!(seat0.supply.food, food_before, "no food at play time");
    assert_eq!(seat0.round_space_deliveries.get(&2).map(Vec::len), Some(1));
    assert_eq!(seat0.round_space_deliveries.get(&3).map(Vec::len), Some(1));

    // No wood: the same action is rejected and nothing moves.
    let mut game = game_with_a047_in_hand();
    let result = game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A047".to_owned(),
        },
    });
    assert!(result.is_err(), "0 wood cannot pay the printed 1 wood");
    match result {
        Err(err) => assert!(
            err.contains("insufficient goods"),
            "the play must fail on the cost gate: {err}"
        ),
        Ok(()) => panic!("A047 must be unplayable without the printed 1 wood"),
    }
    assert!(
        game.cards.hands[0].iter().any(|id| id == "A047"),
        "an unaffordable play leaves A047 in hand"
    );
    let played = game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A047");
    assert!(
        !played,
        "an unaffordable play never reaches the played area"
    );
}

#[test]
fn e045_fruit_ladder_definition_and_remaining_even_round_schedule() {
    let set = combined_set();
    let definition = set
        .definition("E045")
        .expect("E045 must be defined in the band-e card pool");
    assert_eq!(definition.kind, CardKind::MinorImprovement);
    assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
    assert_eq!(definition.points, 1);
    assert!(
        !definition
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
        "E045 has no printed prerequisite"
    );
    assert!(definition.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: crate::cards::RoundSpaceTargets::RemainingEven,
            ..
        }
    )));
    assert!(definition
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::StartRoundCollectOwnRoundSpace)));

    let mut cannot_afford = Player::new(0, 0);
    assert!(play_card_in_round(&set, &mut cannot_afford, "E045", 5).is_err());

    let mut p = Player::new(0, 0);
    p.supply.wood = 2;
    let food_before = p.supply.food;
    play_card_in_round(&set, &mut p, "E045", 5).unwrap();
    assert_eq!(p.supply.wood, 0, "the 2-wood cost is paid");
    assert_eq!(p.supply.food, food_before, "no food is gained immediately");
    let rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
    assert_eq!(rounds, vec![6, 8, 10, 12, 14]);
    for round in [6, 8, 10, 12, 14] {
        assert_eq!(
            p.round_space_deliveries[&round][0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1
            },
            "round {round} must hold 1 food"
        );
    }

    collect_round(&set, &mut p, 6);
    assert_eq!(p.supply.food, food_before + 1);
    assert!(!p.round_space_deliveries.contains_key(&6));
    collect_round(&set, &mut p, 7);
    assert_eq!(p.supply.food, food_before + 1, "odd rounds give nothing");
    collect_round(&set, &mut p, 8);
    assert_eq!(p.supply.food, food_before + 2);

    let mut late = Player::new(0, 0);
    late.supply.wood = 2;
    play_card_in_round(&set, &mut late, "E045", 13).unwrap();
    assert_eq!(
        late.round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![14],
        "played in round 13, only the remaining even round 14 is marked"
    );
}

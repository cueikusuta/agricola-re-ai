//! End-to-end tests for the `place_on_round_spaces` foundation and the 14
//! solo-unlock cards (A046, C047, C166, D047, D057, D078, D120, E041–E046,
//! E104), plus E047 樹液採取器 (Syrup Tap).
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

// E047 樹液採取器 (Syrup Tap): printed trigger — each time the owner gains
// wood from an action space (the normal effect of a wood accumulation space),
// place 1 food on the next round space and gain it at that round's start.
// Contract: data/bga-card-tests/E047.json.

#[test]
fn e047_definition_matches_printed_card() {
    let set = combined_set();
    let def = set
        .definition("E047")
        .expect("E047 must be defined in verified_band_e_cards");
    assert_eq!(def.kind, CardKind::MinorImprovement);
    assert_eq!(def.cost, vec![(Good::Wood, 1), (Good::Stone, 1)]);
    assert_eq!(def.points, 1);
    assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        def.effects.len(),
        2,
        "E047 needs the placement trigger plus the round-start collection"
    );
    match &def.effects[0] {
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { spaces, targets, payloads } => {
            assert_eq!(
                spaces,
                &vec![Space::Forest, Space::Copse, Space::Grove],
                "the printed trigger is the owner's wood-gain action spaces"
            );
            assert!(
                matches!(targets, RoundSpaceTargets::Offsets(offsets) if offsets == &vec![1]),
                "food must go on the next round space only, got {targets:?}"
            );
            assert_eq!(
                payloads,
                &vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1
                }],
                "exactly 1 food per trigger"
            );
        }
        other => panic!(
            "E047's first effect must place food on the next round space, got {other:?}"
        ),
    }
    assert_eq!(def.effects[1], CardEffect::StartRoundCollectOwnRoundSpace);
    assert!(
        !def
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
        "E047 has no printed prerequisite"
    );
}

#[test]
fn e047_registered_in_default_registry() {
    let registry = build_default_registry().expect("default registry");
    assert!(
        registry.get_by_external("E047").is_some(),
        "E047 must be registered from verified_band_e_cards"
    );
}

#[test]
fn e047_wood_space_use_places_one_food_on_next_round() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.supply.stone = 1;
    play_card_in_round(&set, &mut p, "E047", 5).unwrap();

    worker_after(&set, &mut p, Space::Forest, 5);

    assert_eq!(
        p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
        vec![6],
        "only the next round receives food"
    );
    let deliveries = p
        .round_space_deliveries
        .get(&6)
        .expect("E047 must schedule food on round 6");
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].card_id, "E047");
    assert_eq!(
        deliveries[0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1
        }
    );
}

#[test]
fn e047_non_wood_space_use_places_nothing() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.supply.stone = 1;
    play_card_in_round(&set, &mut p, "E047", 5).unwrap();

    // Day Laborer yields food, not wood; Clay Pit is an accumulation space
    // but not one of the printed wood sources.
    worker_after(&set, &mut p, Space::DayLaborer, 5);
    worker_after(&set, &mut p, Space::ClayPit, 5);

    assert!(
        p.round_space_deliveries.is_empty(),
        "only wood-gain action spaces trigger E047"
    );
}

#[test]
fn e047_same_round_wood_uses_stack_food_on_the_same_next_round() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.supply.stone = 1;
    play_card_in_round(&set, &mut p, "E047", 5).unwrap();

    worker_after(&set, &mut p, Space::Forest, 5);
    worker_after(&set, &mut p, Space::Copse, 5);

    let deliveries = p
        .round_space_deliveries
        .get(&6)
        .expect("both uses target round 6");
    assert_eq!(
        deliveries.len(),
        2,
        "each same-round wood use stacks one more food"
    );
    assert!(deliveries.iter().all(|d| d.card_id == "E047"));
}

#[test]
fn e047_round_14_wood_use_places_nothing() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.supply.stone = 1;
    play_card_in_round(&set, &mut p, "E047", 14).unwrap();

    worker_after(&set, &mut p, Space::Forest, 14);

    assert!(
        p.round_space_deliveries.is_empty(),
        "round 15 does not exist, so nothing is placed"
    );
}

#[test]
fn e047_round_start_collects_the_placed_food() {
    let set = combined_set();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.supply.stone = 1;
    play_card_in_round(&set, &mut p, "E047", 5).unwrap();
    worker_after(&set, &mut p, Space::Forest, 5);

    let food_before = p.supply.food;
    collect_round(&set, &mut p, 5);
    assert_eq!(
        p.supply.food,
        food_before,
        "round 5 must not collect round 6's food"
    );

    collect_round(&set, &mut p, 6);
    assert_eq!(
        p.supply.food,
        food_before + 1,
        "the food is gained at the start of the round it was placed on"
    );
    assert!(
        !p.round_space_deliveries.contains_key(&6),
        "collected entries are consumed"
    );
}

#[test]
fn e047_other_players_wood_use_does_not_place_for_the_owner() {
    let set = combined_set();
    let mut owner = Player::new(0, 0);
    owner.supply.wood = 1;
    owner.supply.stone = 1;
    play_card_in_round(&set, &mut owner, "E047", 5).unwrap();
    let actor = Player::new(1, 0);
    let mut players = vec![owner, actor];

    let mut cards = CardState::default();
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
        &set,
        1,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        5,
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

    assert!(
        players[0].round_space_deliveries.is_empty(),
        "printed text says the owner gains wood, so another player's use must not trigger"
    );
}

#[test]
fn e047_forest_action_in_a_real_game_places_and_collects_food() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    let mut set = verified_basic_card_set(2).unwrap();
    let def = verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E047")
        .expect("E047 must be defined in verified_band_e_cards");
    set.definitions.push(def);

    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
        for hand in &mut hands {
            hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    // Put E047 into seat 0's played area (same pattern as the C043/C045 test).
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E047");
    }
    game.public.players[0].played_cards.push("E047".into());
    game.public.players[0].card_points += 1;

    let food_before = game.public.players[0].supply.food;
    // Round 1, alternating seats (2 workers each): seat 0 (the owner) uses the
    // Forest first, so 1 food lands on round 2's space.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // Seat 0's second worker uses a non-wood space (no E047 trigger), then
    // seat 1's second worker ends the round.
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();

    // At round 2's start the owner collects the food.
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "E047's food is collected at the start of the next round"
    );
    assert!(
        !game.public.players[0]
            .round_space_deliveries
            .contains_key(&2),
        "the round 2 entry must be consumed"
    );
}

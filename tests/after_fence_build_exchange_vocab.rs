//! AfterFenceBuildExchange vocabulary and fence payment ledger tests.
//!
//! Cross-checked sources:
//! - data/bga-card-specs/A064.json (A064 農具製造業者 has AfterFenceBuildExchange)
//! - docs/bga-card-effect-vocabulary.md (AfterFenceBuildExchange vocabulary entry)
//! - docs/vocab-design/fence-stable-livestock-six-cards.md (fence payment ledger design)

use agricola_re_ai::card_events::{
    apply_after_worker_optional_decision, dispatch_after_worker_with_previous,
};
use agricola_re_ai::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::model::{validate_player_state, Player, Space};
use agricola_re_ai::pending::PendingDecision;
use std::collections::{BTreeMap, BTreeSet};

fn test_card_set() -> CardSet {
    CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "TEST_AFBE".to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterFenceBuildExchange {
                wood_amount: 1,
                fence_amount: 1,
                food_amount: 1,
                points: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        }],
    }
}

fn empty_player() -> Player {
    Player::new(0, 3)
}

fn owner_with_test_card() -> Player {
    let mut player = empty_player();
    player.played_cards.push("TEST_AFBE".to_string());
    player.supply.wood = 3;
    player
}

#[test]
fn fence_payment_ledger_tracks_budget_and_enforces_15_fence_limit() {
    let mut player = Player::new(0, 3);
    assert_eq!(player.fences_paid, 0);
    assert_eq!(player.fence_budget_used(), 0);
    assert_eq!(player.fence_materials_remaining(), 15);

    // Zero fences_paid is omitted from serialization to keep LOG_VERSION=5 hashes stable.
    let serialized_zero = serde_json::to_string(&player).expect("serialize player");
    assert!(!serialized_zero.contains("fences_paid"));

    // Place 4 fences on the farm, then pay 2 fence materials to a card.
    player.fences.insert((0, 0));
    player.fences.insert((0, 1));
    player.fences.insert((1, 0));
    player.fences.insert((1, 1));
    assert_eq!(player.fence_budget_used(), 4);
    assert_eq!(player.fence_materials_remaining(), 11);

    player
        .pay_fence_materials(2)
        .expect("pay 2 fence materials");
    assert_eq!(player.fences_paid, 2);
    assert_eq!(player.fence_budget_used(), 6);
    assert_eq!(player.fence_materials_remaining(), 9);
    assert!(validate_player_state(&[], &[], 0, &player).is_ok());

    // Paying more than remaining fails cleanly without mutating state.
    assert!(player.pay_fence_materials(10).is_err());
    assert_eq!(player.fences_paid, 2);

    // Paying the exact remaining 9 reaches 15 and still passes validation.
    player
        .pay_fence_materials(9)
        .expect("pay remaining 9 fence materials");
    assert_eq!(player.fence_budget_used(), 15);
    assert_eq!(player.fence_materials_remaining(), 0);
    assert!(validate_player_state(&[], &[], 0, &player).is_ok());

    // Exceeding 15 combined fences + fences_paid fails validate_player_state.
    player.fences_paid += 1;
    assert!(validate_player_state(&[], &[], 0, &player).is_err());
}

#[test]
fn after_fence_build_exchange_triggers_and_resolves_optional_decision() {
    let set = test_card_set();
    let prev_player = owner_with_test_card();
    let mut player = prev_player.clone();
    // Add 4 fences to simulate building fences in this action.
    player.fences.insert((0, 0));
    player.fences.insert((0, 1));
    player.fences.insert((1, 0));
    player.fences.insert((1, 1));

    let mut cards = Default::default();
    let mut players = vec![player.clone(), Player::new(1, 3)];
    let mut improvement_market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut well_food_schedule = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut event_budget = 64u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used_spaces = BTreeSet::new();

    // Dispatch with previous_player to detect newly built fences.
    dispatch_after_worker_with_previous(
        &set,
        0,
        Space::Fencing,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        1,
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
        Some(prev_player.clone()),
        None,
        None,
        0,
        Vec::new(),
    )
    .expect("dispatch_after_worker_with_previous");

    // The effect should create a pending decision.
    let pending = pending.expect("expected PendingDecision for AfterFenceBuildExchange");

    // Declining leaves resources, fences_paid, and bonus_points unchanged.
    let mut declined_player = players[0].clone();
    apply_after_worker_optional_decision(
        &pending,
        &mut declined_player,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        false,
    )
    .expect("decline decision");
    assert_eq!(declined_player.supply.wood, 3);
    assert_eq!(declined_player.supply.food, 0);
    assert_eq!(declined_player.fences_paid, 0);
    assert_eq!(declined_player.bonus_points, 0);

    // Confirming pays 1 wood + 1 fence material and grants 1 food + 1 bonus point.
    let mut confirmed_player = players[0].clone();
    apply_after_worker_optional_decision(
        &pending,
        &mut confirmed_player,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        true,
    )
    .expect("confirm decision");
    assert_eq!(confirmed_player.supply.wood, 2);
    assert_eq!(confirmed_player.supply.food, 1);
    assert_eq!(confirmed_player.fences_paid, 1);
    assert_eq!(confirmed_player.fence_materials_remaining(), 10);
    assert_eq!(confirmed_player.bonus_points, 1);
}

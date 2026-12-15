use std::collections::BTreeMap;

use agricola_re_ai::card_events::{
    apply_after_worker_optional_decision, dispatch_card_effects, effect_is_ready, trigger_phase,
    DispatchResult, EventKind, PhaseTriggerData, TriggerPhase,
};
use agricola_re_ai::cards::{CardDef, CardEffect, CardKind};
use agricola_re_ai::model::{validate_player_state, Player, Space};
use agricola_re_ai::rule_invariants::{check_rule_invariants, InvariantContext};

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

    // Exceeding 15 combined fences + fences_paid fails validate_player_state and rule_invariants.
    player.fences_paid += 1;
    assert!(validate_player_state(&[], &[], 0, &player).is_err());
    let violations = check_rule_invariants(&InvariantContext {
        players: &[player],
        round: 1,
        work_quota: &[2],
        workers_placed: &[0],
        active_player: 0,
        occupied: &Default::default(),
    });
    assert!(violations.iter().any(|v| v.code == "FENCE_LIMIT"));
}

#[test]
fn after_fence_build_exchange_triggers_and_resolves_optional_decision() {
    let effect = CardEffect::AfterFenceBuildExchange {
        wood_amount: 1,
        fence_amount: 1,
        food_amount: 1,
        points: 1,
    };
    assert_eq!(trigger_phase(&effect), TriggerPhase::After);

    let test_card = CardDef {
        id: "TEST_AFBE".to_string(),
        name: "Test Fence Exchange".to_string(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        prereq: vec![],
        points: 0,
        deck: None,
        effects: vec![effect.clone()],
        special_rules: vec![],
    };

    let mut prev_player = Player::new(0, 3);
    prev_player.played_cards.push("TEST_AFBE".to_string());
    prev_player.supply.wood = 3;

    let mut player = prev_player.clone();
    player.fences.insert((0, 0));
    player.fences.insert((0, 1));
    player.fences.insert((1, 0));
    player.fences.insert((1, 1));

    let trigger_with_fences = PhaseTriggerData {
        site: EventKind::WorkerPlaced,
        actor: 0,
        space: Some(Space::Fencing),
        round: 1,
        previous_player: Some(prev_player.clone()),
        ..Default::default()
    };
    assert!(effect_is_ready(
        "TEST_AFBE",
        &effect,
        &trigger_with_fences,
        &player
    ));

    // Without newly built fences, the effect must not be ready.
    let trigger_no_fences = PhaseTriggerData {
        site: EventKind::WorkerPlaced,
        actor: 0,
        space: Some(Space::Fencing),
        round: 1,
        previous_player: Some(prev_player.clone()),
        ..Default::default()
    };
    assert!(!effect_is_ready(
        "TEST_AFBE",
        &effect,
        &trigger_no_fences,
        &prev_player
    ));

    let mut delayed_well = BTreeMap::new();
    let mut well_food_schedule = BTreeMap::new();
    let res = dispatch_card_effects(
        0,
        &[test_card],
        TriggerPhase::After,
        &trigger_with_fences,
        &mut player,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        None,
    )
    .expect("dispatch_card_effects");
    let DispatchResult::Pending(pending) = res else {
        panic!("expected PendingDecision for AfterFenceBuildExchange");
    };

    // Declining leaves resources, fences_paid, and bonus_points unchanged.
    let mut declined_player = player.clone();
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
    apply_after_worker_optional_decision(
        &pending,
        &mut player,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        true,
    )
    .expect("confirm decision");
    assert_eq!(player.supply.wood, 2);
    assert_eq!(player.supply.food, 1);
    assert_eq!(player.fences_paid, 1);
    assert_eq!(player.fence_materials_remaining(), 10);
    assert_eq!(player.bonus_points, 1);
}

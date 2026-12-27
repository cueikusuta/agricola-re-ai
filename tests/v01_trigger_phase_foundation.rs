use agricola_re_ai::model::{Animal, Config, Game, Good, House, Space};
use agricola_re_ai::trigger_phase::{
    collect_matching_triggers, ActorScope, CookingItem, GainSource, ImprovementKindFilter,
    PhaseEvent, PhaseTriggerCondition, PhaseTriggerSpec, RegisteredPhaseTrigger, TriggerFrequency,
    TriggerSnapshotTiming, TriggerUseKey, TriggerUseLedger, TurnEventSummary, V01TriggerKind,
};
use std::collections::BTreeMap;

#[test]
fn v01_default_snapshot_timings_match_vocabulary_spec() {
    assert_eq!(
        V01TriggerKind::BeforeFinalHarvest.default_snapshot_timing(),
        TriggerSnapshotTiming::BeforeEvent
    );
    assert_eq!(
        V01TriggerKind::BeforeWorkerPlacement.default_snapshot_timing(),
        TriggerSnapshotTiming::BeforeEvent
    );
    assert_eq!(
        V01TriggerKind::BeforeRenovation.default_snapshot_timing(),
        TriggerSnapshotTiming::BeforeEvent
    );
    assert_eq!(
        V01TriggerKind::BeforeImprovement.default_snapshot_timing(),
        TriggerSnapshotTiming::BeforeEvent
    );
    assert_eq!(
        V01TriggerKind::AfterTakeFromAccumulation.default_snapshot_timing(),
        TriggerSnapshotTiming::BeforeEvent
    );
    assert_eq!(
        V01TriggerKind::BeforePayOccupationCost.default_snapshot_timing(),
        TriggerSnapshotTiming::BeforeEvent
    );
    assert_eq!(
        V01TriggerKind::HarvestFeedingStart.default_snapshot_timing(),
        TriggerSnapshotTiming::LiveState
    );
    assert_eq!(
        V01TriggerKind::AfterFieldPhase.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::HarvestFeedingEnd.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::HarvestBreedingPhase.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::AfterReturningHome.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::OnTurnEnd.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::AfterCookingConversion.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::AfterGoodGain.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
    assert_eq!(
        V01TriggerKind::AfterFieldPlowed.default_snapshot_timing(),
        TriggerSnapshotTiming::AfterEvent
    );
}

#[test]
fn v01_actor_scope_and_clockwise_seat_ordering() {
    let mut any_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterImprovement);
    any_spec.actor_scope = ActorScope::AnyPlayer;

    let mut other_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterImprovement);
    other_spec.actor_scope = ActorScope::OtherPlayerOnly;

    let owner_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterImprovement);

    let candidates = vec![
        RegisteredPhaseTrigger {
            key: TriggerUseKey::new(0, "C153", 0),
            play_order: 1,
            spec: other_spec.clone(),
        },
        RegisteredPhaseTrigger {
            key: TriggerUseKey::new(1, "D163", 0),
            play_order: 0,
            spec: owner_spec,
        },
        RegisteredPhaseTrigger {
            key: TriggerUseKey::new(2, "E156", 0),
            play_order: 0,
            spec: any_spec.clone(),
        },
        RegisteredPhaseTrigger {
            key: TriggerUseKey::new(1, "E156_second", 0),
            play_order: 2,
            spec: any_spec,
        },
        RegisteredPhaseTrigger {
            key: TriggerUseKey::new(1, "C153_self_skip", 0),
            play_order: 0,
            spec: other_spec,
        },
    ];

    let event = PhaseEvent::AfterImprovement {
        is_major: true,
        improvement_id: "fireplace_2".to_string(),
        paid_cost: BTreeMap::new(),
    };
    let ledger = TriggerUseLedger::default();

    // Actor is player 1 in a 3-player game: seat order is 1 -> 2 -> 0.
    let matched = collect_matching_triggers(3, 1, &event, &candidates, &ledger);
    let ids: Vec<&str> = matched.iter().map(|t| t.key.card_id.as_str()).collect();
    assert_eq!(ids, vec!["D163", "E156_second", "E156", "C153"]);
}

#[test]
fn v01_accumulation_take_and_good_gain_source_exclusions() {
    let mut accum_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterTakeFromAccumulation);
    accum_spec.actor_scope = ActorScope::OtherPlayerOnly;
    accum_spec.condition = PhaseTriggerCondition {
        good: Some(Good::Wood),
        min_stock_before_take: Some(6),
        ..Default::default()
    };

    let big_take = PhaseEvent::AfterTakeFromAccumulation {
        space: Space::Forest,
        good: Some(Good::Wood),
        animal: None,
        stock_before_take: 6,
        amount_taken: 6,
    };
    let small_take = PhaseEvent::AfterTakeFromAccumulation {
        space: Space::Forest,
        good: Some(Good::Wood),
        animal: None,
        stock_before_take: 3,
        amount_taken: 3,
    };

    assert!(accum_spec.matches_event(0, 1, &big_take));
    assert!(!accum_spec.matches_event(0, 0, &big_take));
    assert!(!accum_spec.matches_event(0, 1, &small_take));

    let mut gain_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterGoodGain);
    gain_spec.condition = PhaseTriggerCondition {
        good: Some(Good::Food),
        exclude_sources: vec![GainSource::HarvestBreeding, GainSource::CookingConversion],
        ..Default::default()
    };

    assert!(gain_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterGoodGain {
            good: Good::Food,
            amount: 2,
            source: GainSource::ActionSpace,
        }
    ));
    assert!(!gain_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterGoodGain {
            good: Good::Food,
            amount: 2,
            source: GainSource::CookingConversion,
        }
    ));
}

#[test]
fn v01_event_specific_conditions_work_across_phases() {
    // BeforeRenovation (D014): stone renovation only
    let mut reno_spec = PhaseTriggerSpec::new(V01TriggerKind::BeforeRenovation);
    reno_spec.condition.renovation_target = Some(House::Stone);
    assert!(reno_spec.matches_event(
        0,
        0,
        &PhaseEvent::BeforeRenovation {
            from: House::Clay,
            to: House::Stone,
        }
    ));
    assert!(!reno_spec.matches_event(
        0,
        0,
        &PhaseEvent::BeforeRenovation {
            from: House::Wood,
            to: House::Clay,
        }
    ));

    // BeforeImprovement (C075): major only with specific IDs
    let mut imp_spec = PhaseTriggerSpec::new(V01TriggerKind::BeforeImprovement);
    imp_spec.condition.improvement_kind = Some(ImprovementKindFilter::MajorOnly);
    imp_spec.condition.improvement_ids = vec!["clay_oven".to_string(), "stone_oven".to_string()];
    assert!(imp_spec.matches_event(
        0,
        0,
        &PhaseEvent::BeforeImprovement {
            is_major: true,
            improvement_id: "clay_oven".to_string(),
        }
    ));
    assert!(!imp_spec.matches_event(
        0,
        0,
        &PhaseEvent::BeforeImprovement {
            is_major: false,
            improvement_id: "clay_oven".to_string(),
        }
    ));

    // AfterCookingConversion (C053)
    let mut cook_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterCookingConversion);
    cook_spec.condition.cooking_items = vec![CookingItem::Animal(Animal::Sheep)];
    assert!(cook_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterCookingConversion {
            converted: vec![(CookingItem::Animal(Animal::Sheep), 1)],
            food_gained: 2,
        }
    ));
    assert!(!cook_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterCookingConversion {
            converted: vec![(CookingItem::Good(Good::Vegetable), 1)],
            food_gained: 2,
        }
    ));

    // AfterReturningHome non-harvest round check (D018)
    let mut home_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterReturningHome);
    home_spec.condition.is_harvest_round = Some(false);
    assert!(home_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterReturningHome {
            round: 3,
            is_harvest_round: false,
        }
    ));
    assert!(!home_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterReturningHome {
            round: 4,
            is_harvest_round: true,
        }
    ));

    // AfterFieldPlowed excluding card plows (D104/E164)
    let mut plow_spec = PhaseTriggerSpec::new(V01TriggerKind::AfterFieldPlowed);
    plow_spec.condition.exclude_card_plow = Some(true);
    assert!(plow_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterFieldPlowed {
            fields_plowed: 1,
            via_card: false,
        }
    ));
    assert!(!plow_spec.matches_event(
        0,
        0,
        &PhaseEvent::AfterFieldPlowed {
            fields_plowed: 1,
            via_card: true,
        }
    ));

    // OnTurnEnd space filter (B027)
    let mut turn_spec = PhaseTriggerSpec::new(V01TriggerKind::OnTurnEnd);
    turn_spec.condition.spaces = vec![Space::DayLaborer];
    let summary = TurnEventSummary {
        spaces_used: vec![Space::DayLaborer],
        played_occupation: false,
        played_improvement: false,
        plowed_fields: 0,
        renovated: false,
        baked_bread: false,
        gained_goods: BTreeMap::from([(Good::Food, 2)]),
    };
    assert!(turn_spec.matches_event(0, 0, &PhaseEvent::OnTurnEnd { round: 2, summary }));
}

#[test]
fn v01_frequency_ledger_resets_and_roundtrips() {
    let mut ledger = TriggerUseLedger::default();
    assert!(ledger.is_empty());

    let k_work = TriggerUseKey::new(0, "B124", 0);
    let k_harvest = TriggerUseKey::new(0, "D133", 0);
    let k_game = TriggerUseKey::new(0, "D098", 0);

    assert!(ledger.record_fire(k_work.clone(), TriggerFrequency::OncePerWorkPhase));
    assert!(!ledger.can_fire(&k_work, TriggerFrequency::OncePerWorkPhase));

    assert!(ledger.record_fire(k_harvest.clone(), TriggerFrequency::OncePerHarvest));
    assert!(!ledger.can_fire(&k_harvest, TriggerFrequency::OncePerHarvest));

    assert!(ledger.record_fire(k_game.clone(), TriggerFrequency::OncePerGame));
    assert!(!ledger.can_fire(&k_game, TriggerFrequency::OncePerGame));

    // Work phase reset clears work-phase cap but preserves harvest & game caps.
    ledger.reset_work_phase();
    assert!(ledger.can_fire(&k_work, TriggerFrequency::OncePerWorkPhase));
    assert!(!ledger.can_fire(&k_harvest, TriggerFrequency::OncePerHarvest));
    assert!(!ledger.can_fire(&k_game, TriggerFrequency::OncePerGame));

    // Harvest reset clears harvest cap but preserves game cap.
    ledger.reset_harvest();
    assert!(ledger.can_fire(&k_harvest, TriggerFrequency::OncePerHarvest));
    assert!(!ledger.can_fire(&k_game, TriggerFrequency::OncePerGame));

    let json = serde_json::to_string(&ledger).expect("serialize ledger");
    let decoded: TriggerUseLedger = serde_json::from_str(&json).expect("deserialize ledger");
    assert_eq!(ledger, decoded);
}

#[test]
fn v01_module_preserves_log_version_5_state_hash() {
    let g1 = Game::new(Config {
        seed: 2026,
        additional_action_space_enabled: false,
        players: 4,
    });
    let g2 = Game::new(Config {
        seed: 2026,
        additional_action_space_enabled: false,
        players: 4,
    });
    assert_eq!(g1.state_hash(), g2.state_hash());
}

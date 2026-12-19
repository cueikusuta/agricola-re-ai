use agricola_re_ai::model::{Config, Game, Good, House, Space};
use agricola_re_ai::turn_flow_ops::{
    apply_skip_next_placement, can_ignore_occupation, can_place_multiple_persons,
    effective_harvest_phases, is_action_forbidden, left_neighbor, place_person_from_supply,
    return_placed_person_home, return_temporary_supply_workers, right_neighbor,
    ActionReplacementRule, CardActionSource, DeferredGrantQueue, ForbidActionRule,
    ForbidEscapeCondition, ForbiddenActionKind, GrantTiming, GrantedActionKind, GrantedActionSpec,
    HarvestPhaseFlags, MultiPersonPlacementRule, MultiPlacementMode, OccupationIgnoreRule,
    OccupiedByScope, PhaseSkipRule, PlacePersonFromSupplyRule, PlacedPersonSelector,
    ReplaceableAction, ReturnPersonHomeRule, SkipDeferral, SkipNextPlacementRule, SkipPhaseScope,
    TurnReplacementLedger,
};

fn four_player_game() -> Game {
    Game::new(Config {
        seed: 505,
        additional_action_space_enabled: false,
        players: 4,
    })
}

#[test]
fn v05_replace_action_per_turn_cap_and_reset() {
    let rule = ActionReplacementRule {
        from_action: ReplaceableAction::BakeBread,
        to_action: ReplaceableAction::PlayOccupationFree,
        extra_cost: vec![(Good::Food, 1)],
        per_turn_cap: Some(1),
        optional: true,
    };
    let mut ledger = TurnReplacementLedger::default();
    assert!(ledger.can_use(0, "C140", &rule));
    assert!(ledger.record_use(0, "C140", &rule));
    assert!(!ledger.can_use(0, "C140", &rule));
    assert!(!ledger.record_use(0, "C140", &rule));

    ledger.reset_turn();
    assert!(ledger.is_empty());
    assert!(ledger.can_use(0, "C140", &rule));
}

#[test]
fn v05_place_multiple_persons_consecutive_and_simultaneous() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let consecutive = MultiPersonPlacementRule {
        count: 2,
        mode: MultiPlacementMode::Consecutive,
        required_space_filter: vec![],
    };
    assert!(can_place_multiple_persons(
        &game.public,
        0,
        &consecutive,
        &[Space::Forest, Space::ClayPit]
    ));
    assert!(!can_place_multiple_persons(
        &game.public,
        0,
        &consecutive,
        &[Space::Forest, Space::Forest]
    ));

    let same_space = MultiPersonPlacementRule {
        count: 2,
        mode: MultiPlacementMode::SimultaneousSameSpace,
        required_space_filter: vec![Space::DayLaborer],
    };
    assert!(can_place_multiple_persons(
        &game.public,
        0,
        &same_space,
        &[Space::DayLaborer, Space::DayLaborer]
    ));
    assert!(!can_place_multiple_persons(
        &game.public,
        0,
        &same_space,
        &[Space::Forest, Space::Forest]
    ));

    // Only 1 worker remaining -> cannot place 2.
    game.public.workers_placed[0] = 1;
    assert!(!can_place_multiple_persons(
        &game.public,
        0,
        &consecutive,
        &[Space::Forest, Space::ClayPit]
    ));
}

#[test]
fn v05_ignore_occupation_neighbor_and_right_neighbor_last_scopes() {
    let mut game = four_player_game();
    // 4 players: for player 1, left neighbor = 2, right neighbor = 0, opposite = 3.
    assert_eq!(left_neighbor(4, 1), Some(2));
    assert_eq!(right_neighbor(4, 1), Some(0));

    game.public.space_occupant_owner.insert(Space::Forest, 0);
    game.public.space_occupant_owner.insert(Space::ClayPit, 3);
    game.public.space_occupant_owner.insert(Space::ReedBank, 1);

    let neighbors_rule = OccupationIgnoreRule {
        occupied_by_scope: OccupiedByScope::NeighborsOnly,
        space_selector: vec![],
        allow_own_occupied: false,
    };
    assert!(can_ignore_occupation(
        &game.public,
        1,
        Space::Forest,
        &neighbors_rule,
        None
    ));
    assert!(!can_ignore_occupation(
        &game.public,
        1,
        Space::ClayPit,
        &neighbors_rule,
        None
    ));
    assert!(!can_ignore_occupation(
        &game.public,
        1,
        Space::ReedBank,
        &neighbors_rule,
        None
    ));

    let right_last_rule = OccupationIgnoreRule {
        occupied_by_scope: OccupiedByScope::RightNeighborLast,
        space_selector: vec![Space::Forest],
        allow_own_occupied: false,
    };
    assert!(can_ignore_occupation(
        &game.public,
        1,
        Space::Forest,
        &right_last_rule,
        Some(0)
    ));
    assert!(!can_ignore_occupation(
        &game.public,
        1,
        Space::Forest,
        &right_last_rule,
        Some(2)
    ));
}

#[test]
fn v05_return_placed_person_home_and_reusability() {
    let mut game = four_player_game();
    game.public.used.insert(Space::MeetingPlace);
    game.public.space_occupants.insert(Space::MeetingPlace, 1);
    game.public
        .space_occupant_owner
        .insert(Space::MeetingPlace, 0);
    if game.public.used_by_player.len() < 4 {
        game.public.used_by_player.resize(4, Default::default());
    }
    game.public.used_by_player[0].insert(Space::MeetingPlace);
    game.public.workers_placed[0] = 1;

    let rule = ReturnPersonHomeRule {
        person_selector: PlacedPersonSelector::OnSpace(Space::MeetingPlace),
        usable_again_this_round: true,
    };
    let res = return_placed_person_home(
        &mut game.public,
        0,
        Space::MeetingPlace,
        Some(Space::MeetingPlace),
        &rule,
    )
    .expect("return worker");

    assert_eq!(res.returned_from, Space::MeetingPlace);
    assert!(res.usable_again);
    assert_eq!(res.remaining_occupants, 0);
    assert!(!game.public.used.contains(&Space::MeetingPlace));
    assert_eq!(game.public.workers_placed[0], 0);
}

#[test]
fn v05_skip_placement_deferred_grants_and_phase_skipping() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let defer_rule = SkipNextPlacementRule {
        defer_to: SkipDeferral::LaterInRound,
        count: 1,
    };
    assert_eq!(
        apply_skip_next_placement(&mut game.public, 0, &defer_rule),
        1
    );
    assert_eq!(game.public.work_quota[0], 2);

    let lose_rule = SkipNextPlacementRule {
        defer_to: SkipDeferral::Lost,
        count: 1,
    };
    assert_eq!(
        apply_skip_next_placement(&mut game.public, 0, &lose_rule),
        1
    );
    assert_eq!(game.public.work_quota[0], 1);

    // DeferredGrantQueue (D018 / E115)
    let mut queue = DeferredGrantQueue::default();
    let grant = GrantedActionSpec {
        action: GrantedActionKind::PlayMinorImprovement,
        without_person: true,
        timing: GrantTiming::DeferredToken,
        free_cost: true,
        source: CardActionSource::HandOnly,
    };
    queue.push(0, "E115", grant);
    assert_eq!(queue.pending_for_player(0).len(), 1);
    let popped = queue.pop_for_player(0).expect("pop grant");
    assert_eq!(popped.source_card_id, "E115");
    assert!(queue.is_empty());

    // skip_phase (C108 / E058)
    let skip_all = effective_harvest_phases(&[PhaseSkipRule {
        scope: SkipPhaseScope::EntireNextHarvest,
        waive_feeding: true,
    }]);
    assert_eq!(
        skip_all,
        HarvestPhaseFlags {
            run_field: false,
            run_feeding: false,
            run_breeding: false,
        }
    );

    let keep_feeding = effective_harvest_phases(&[PhaseSkipRule {
        scope: SkipPhaseScope::FieldAndBreedingThisHarvest,
        waive_feeding: false,
    }]);
    assert_eq!(
        keep_feeding,
        HarvestPhaseFlags {
            run_field: false,
            run_feeding: true,
            run_breeding: false,
        }
    );
}

#[test]
fn v05_forbid_action_until_round_and_escape_condition() {
    let mut game = four_player_game();
    game.public.round = 5;

    let rule = ForbidActionRule {
        action: ForbiddenActionKind::FamilyGrowth,
        goods: vec![],
        until_round: Some(7),
        escape_condition: ForbidEscapeCondition::HouseAtLeast(House::Clay),
    };
    assert!(is_action_forbidden(
        &game.public,
        0,
        ForbiddenActionKind::FamilyGrowth,
        None,
        &rule
    ));

    // Escaping via clay house lifts the ban.
    game.public.players[0].house = House::Clay;
    assert!(!is_action_forbidden(
        &game.public,
        0,
        ForbiddenActionKind::FamilyGrowth,
        None,
        &rule
    ));

    // Reset to wood house and advance past `until_round`.
    game.public.players[0].house = House::Wood;
    game.public.round = 8;
    assert!(!is_action_forbidden(
        &game.public,
        0,
        ForbiddenActionKind::FamilyGrowth,
        None,
        &rule
    ));
}

#[test]
fn v05_module_preserves_log_version_5_state_hash() {
    let g1 = four_player_game();
    let g2 = four_player_game();
    assert_eq!(g1.state_hash(), g2.state_hash());
}

#[test]
fn v05_place_person_from_supply_basic() {
    let mut game = four_player_game();
    // Player 0 has family=2, so 2 workers in supply initially
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: true,
        required_space_filter: vec![],
    };

    // Place a temporary worker on Forest
    let result = place_person_from_supply(&mut game.public, 0, Some(Space::Forest), &rule)
        .expect("place person from supply");
    assert_eq!(result.placed_on_space, Some(Space::Forest));
    assert!(result.counts_for_current_round);
    assert_eq!(result.remaining_quota, 1); // 2 quota - 1 placed = 1 remaining

    // Worker should be tracked
    assert_eq!(game.public.workers_placed[0], 1);
    assert!(game.public.used.contains(&Space::Forest));
    assert_eq!(game.public.space_occupants.get(&Space::Forest), Some(&1));
    assert_eq!(
        game.public.space_occupant_owner.get(&Space::Forest),
        Some(&0)
    );

    // Temporary worker should be in card_hosted_workers with TEMPORARY_SUPPLY marker
    let temp_workers = game
        .public
        .round_placement_history
        .card_hosted_workers
        .iter()
        .filter(|w| w.player == 0 && w.card_id == "TEMPORARY_SUPPLY")
        .count();
    assert_eq!(temp_workers, 1);
}

#[test]
fn v05_place_person_from_supply_without_space() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: false, // Doesn't count for current round
        required_space_filter: vec![],
    };

    // Place a temporary worker without specifying a space (e.g., for next round)
    let result = place_person_from_supply(&mut game.public, 0, None, &rule)
        .expect("place person from supply without space");
    assert_eq!(result.placed_on_space, None);
    assert!(!result.counts_for_current_round);
    assert_eq!(result.remaining_quota, 2); // Quota unchanged since not counting for current round

    // workers_placed should not increase
    assert_eq!(game.public.workers_placed[0], 0);
}

#[test]
fn v05_place_person_from_supply_all_placed() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 5; // Family of 5
    game.public.workers_placed[0] = 5; // All workers placed

    // Manually set family to 5 (max)
    game.public.players[0].family = 5;

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: true,
        required_space_filter: vec![],
    };

    // Should fail - no unplaced workers in supply
    let err = place_person_from_supply(&mut game.public, 0, Some(Space::Forest), &rule)
        .expect_err("all workers placed should fail");
    assert!(err.contains("no unplaced workers"));
}

#[test]
fn v05_place_person_from_supply_space_filter() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: true,
        required_space_filter: vec![Space::Forest, Space::ClayPit],
    };

    // Forest is allowed
    let result = place_person_from_supply(&mut game.public, 0, Some(Space::Forest), &rule)
        .expect("Forest should be allowed");
    assert_eq!(result.placed_on_space, Some(Space::Forest));

    // Reset for next test
    game.public.workers_placed[0] = 0;
    game.public.used.remove(&Space::Forest);
    game.public.space_occupants.remove(&Space::Forest);
    game.public.space_occupant_owner.remove(&Space::Forest);
    game.public.used_by_player[0].remove(&Space::Forest);
    game.public
        .round_placement_history
        .card_hosted_workers
        .clear();

    // ReedBank is not in filter
    let err = place_person_from_supply(&mut game.public, 0, Some(Space::ReedBank), &rule)
        .expect_err("ReedBank should not be allowed");
    assert!(err.contains("not in allowed filter"));
}

#[test]
fn v05_place_person_from_supply_occupied_space() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    // Pre-occupy Forest with player 1
    game.public.used.insert(Space::Forest);
    game.public.space_occupants.insert(Space::Forest, 1);
    game.public.space_occupant_owner.insert(Space::Forest, 1);
    if game.public.used_by_player.len() < 4 {
        game.public.used_by_player.resize(4, Default::default());
    }
    game.public.used_by_player[1].insert(Space::Forest);

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: true,
        required_space_filter: vec![],
    };

    // Should fail - space is occupied
    let err = place_person_from_supply(&mut game.public, 0, Some(Space::Forest), &rule)
        .expect_err("occupied space should fail");
    assert!(err.contains("already occupied"));
}

#[test]
fn v05_return_temporary_supply_workers() {
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: true,
        required_space_filter: vec![],
    };

    // Place two temporary workers
    place_person_from_supply(&mut game.public, 0, Some(Space::Forest), &rule).unwrap();
    place_person_from_supply(&mut game.public, 0, Some(Space::ClayPit), &rule).unwrap();

    // Return temporary workers at returning home phase
    let returned = return_temporary_supply_workers(&mut game.public, 0, 1);
    assert_eq!(returned.len(), 2);

    // card_hosted_workers should be cleared of TEMPORARY_SUPPLY entries
    let temp_workers = game
        .public
        .round_placement_history
        .card_hosted_workers
        .iter()
        .filter(|w| w.player == 0 && w.card_id == "TEMPORARY_SUPPLY")
        .count();
    assert_eq!(temp_workers, 0);
}

#[test]
fn v05_temporary_supply_worker_does_not_require_feeding() {
    // This test documents the key semantic: temporary supply workers
    // return to supply during Returning Home without feeding.
    // The actual feeding logic is tested elsewhere; here we verify
    // the tracking mechanism works correctly.
    let mut game = four_player_game();
    game.public.work_quota[0] = 2;
    game.public.workers_placed[0] = 0;

    let rule = PlacePersonFromSupplyRule {
        counts_for_current_round: true,
        required_space_filter: vec![],
    };

    place_person_from_supply(&mut game.public, 0, Some(Space::Forest), &rule).unwrap();

    // Verify the worker is tracked as temporary (TEMPORARY_SUPPLY marker)
    let temp_worker = game
        .public
        .round_placement_history
        .card_hosted_workers
        .iter()
        .find(|w| w.player == 0 && w.card_id == "TEMPORARY_SUPPLY");
    assert!(temp_worker.is_some());

    // Returning home should drain this worker
    let returned = return_temporary_supply_workers(&mut game.public, 0, 1);
    assert_eq!(returned.len(), 1);
    assert_eq!(returned[0].player, 0);
    assert_eq!(returned[0].round, 1);
}

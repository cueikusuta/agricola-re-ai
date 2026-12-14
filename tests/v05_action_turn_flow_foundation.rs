use agricola_re_ai::model::{Config, Game, Good, House, Space};
use agricola_re_ai::turn_flow_ops::{
    apply_skip_next_placement, can_ignore_occupation, can_place_multiple_persons,
    effective_harvest_phases, is_action_forbidden, left_neighbor, return_placed_person_home,
    right_neighbor, ActionReplacementRule, CardActionSource, DeferredGrantQueue, ForbidActionRule,
    ForbidEscapeCondition, ForbiddenActionKind, GrantTiming, GrantedActionKind, GrantedActionSpec,
    HarvestPhaseFlags, MultiPersonPlacementRule, MultiPlacementMode, OccupationIgnoreRule,
    OccupiedByScope, PhaseSkipRule, PlacedPersonSelector, ReplaceableAction, ReturnPersonHomeRule,
    SkipDeferral, SkipNextPlacementRule, SkipPhaseScope, TurnReplacementLedger,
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

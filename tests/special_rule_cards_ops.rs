use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::special_rule_cards_ops::{
    can_build_workshop_via_toolbox, can_pay_glass_bottles, cooking_school_bonus_points,
    evaluate_toolbox_grant, glass_bottles_cost, pay_glass_bottles, CookingSchoolTracker,
    FinalChapterState, GlassBottlesCost, ToolboxWorkshop, TurnActivityLog, WorkPhaseBuildSummary,
};

#[test]
fn b023_final_chapter_is_owner_only_until_round_14() {
    let mut state = FinalChapterState::new(1, "ACT_R14_FARM_REDEVELOPMENT");

    assert!(state.is_exclusive_to_owner(1));
    assert!(state.is_private_action_for(1, 7));
    assert!(!state.is_private_action_for(0, 7));
    assert!(state.can_use(1, 13));
    assert!(!state.can_use(0, 13));
    assert!(!state.can_use(2, 13));

    state.sync_round(14);
    assert!(state.placed_on_board);
    assert!(!state.is_exclusive_to_owner(14));
    assert!(!state.is_private_action_for(1, 14));
    assert!(state.can_use(0, 14));
    assert!(state.can_use(1, 14));
    assert!(state.can_use(2, 14));
}

#[test]
fn b027_toolbox_grants_workshop_only_after_work_phase_construction() {
    let available = [
        ToolboxWorkshop::Joinery,
        ToolboxWorkshop::Pottery,
        ToolboxWorkshop::Joinery,
    ];

    let no_build = evaluate_toolbox_grant(true, WorkPhaseBuildSummary::default(), &available);
    assert!(!no_build.eligible);
    assert!(no_build.allowed_workshops.is_empty());

    let room_build = WorkPhaseBuildSummary {
        rooms_built: 1,
        stables_built: 0,
        fences_built: 0,
    };
    let wrong_phase = evaluate_toolbox_grant(false, room_build, &available);
    assert!(!wrong_phase.eligible);

    let grant = evaluate_toolbox_grant(true, room_build, &available);
    assert!(grant.eligible);
    assert_eq!(
        grant.allowed_workshops,
        vec![ToolboxWorkshop::Joinery, ToolboxWorkshop::Pottery]
    );
    assert!(can_build_workshop_via_toolbox(
        true,
        WorkPhaseBuildSummary {
            rooms_built: 0,
            stables_built: 1,
            fences_built: 0,
        },
        ToolboxWorkshop::Pottery,
        &available,
    ));
    assert!(!can_build_workshop_via_toolbox(
        true,
        WorkPhaseBuildSummary {
            rooms_built: 0,
            stables_built: 0,
            fences_built: 4,
        },
        ToolboxWorkshop::BasketmakersWorkshop,
        &available,
    ));
}

#[test]
fn b029_cooking_school_awards_bonus_only_when_both_used_same_turn() {
    assert_eq!(
        cooking_school_bonus_points(TurnActivityLog {
            used_lesson_action: true,
            used_cooking_improvement: false,
        }),
        0
    );
    assert_eq!(
        cooking_school_bonus_points(TurnActivityLog {
            used_lesson_action: false,
            used_cooking_improvement: true,
        }),
        0
    );
    assert_eq!(
        cooking_school_bonus_points(TurnActivityLog {
            used_lesson_action: true,
            used_cooking_improvement: true,
        }),
        1
    );

    let mut tracker = CookingSchoolTracker::default();
    assert_eq!(
        tracker.record_turn(TurnActivityLog {
            used_lesson_action: true,
            used_cooking_improvement: true,
        }),
        1
    );
    assert_eq!(
        tracker.record_turn(TurnActivityLog {
            used_lesson_action: true,
            used_cooking_improvement: false,
        }),
        0
    );
    assert_eq!(
        tracker.record_turn(TurnActivityLog {
            used_lesson_action: true,
            used_cooking_improvement: true,
        }),
        1
    );
    assert_eq!(tracker.total_bonus_points(), 2);
}

#[test]
fn b036_glass_bottles_scales_cost_with_family_size_atomically() {
    assert_eq!(glass_bottles_cost(3), GlassBottlesCost { clay: 3, food: 3 });

    let mut supply = Supply::default();
    supply.set(Good::Clay, 3);
    supply.set(Good::Food, 2);
    assert!(!can_pay_glass_bottles(&supply, 3));
    assert!(pay_glass_bottles(&mut supply, 3).is_err());
    assert_eq!(supply.get(Good::Clay), 3);
    assert_eq!(supply.get(Good::Food), 2);

    supply.set(Good::Food, 4);
    assert!(can_pay_glass_bottles(&supply, 3));
    let paid = pay_glass_bottles(&mut supply, 3).expect("should pay glass bottles cost");
    assert_eq!(paid, GlassBottlesCost { clay: 3, food: 3 });
    assert_eq!(supply.get(Good::Clay), 0);
    assert_eq!(supply.get(Good::Food), 1);
}

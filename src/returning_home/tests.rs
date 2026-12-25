use super::*;
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, RoundCard, RoundSpaceDelivery, RoundSpacePayload};
use crate::pending::PendingResolution;

fn test_game(players: usize) -> Game {
    Game::new(Config {
        players,
        seed: 42,
        additional_action_space_enabled: false,
    })
}

fn minstrel_game() -> Game {
    let mut game = test_game(4);
    game.replace_card_set(crate::cards::CardSet::new(
        crate::cards::verified_round_start_cards(),
    ));
    game.public.players[1].played_cards.push("A151".into());
    game.public.players[1].supply.set(Good::Clay, 2);
    game.public.revealed = vec![RoundCard::MajorImprovement];
    game.public.workers_placed = game.public.work_quota.clone();
    game
}

#[test]
fn a151_copies_only_one_empty_stage_one_space_even_in_later_rounds() {
    let mut game = minstrel_game();
    game.public.round = 5;
    game.public.revealed = RoundCard::ALL[..5].to_vec();
    assert!(copy_offers(&game).is_empty());
    for card in &game.public.revealed[1..4] {
        game.public.used.insert(Space::from(*card));
    }
    assert_eq!(copy_offers(&game).len(), 1);
    game.public.used.insert(Space::MajorImprovement);
    assert!(copy_offers(&game).is_empty());
}

#[test]
fn a151_start_choice_resumes_into_a029_during_returning_home() {
    // A151 is not normally dealt: use the existing focused copy fixture.
    let mut game = minstrel_game();
    let ale_benches = crate::cards::card_definition("A029").expect("registered A029");
    let mut definitions = crate::cards::verified_round_start_cards();
    definitions.push(ale_benches);
    game.card_set = crate::cards::CardSet { definitions }.into();
    game.public.players[0].played_cards.push("A029".into());
    game.public.players[0].supply.set(Good::Grain, 1);
    let Some(Transition::Paused(copy)) = game.pause_at_live_returning_home_offer().unwrap()
    else {
        panic!("A151 must offer at ReturningHomeStart");
    };
    assert!(is_copy_offer(&copy));
    assert_eq!(copy.player, 1);
    let Transition::Paused(ale) = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"action":"decline", "manual_harvest":true}),
        })
        .unwrap()
    else {
        panic!("declining A151 must preserve the A029 owner choice");
    };
    assert!(is_ale_benches_offer(&ale));
    assert_eq!(ale.player, 0);
    assert!(matches!(
        ale.continuation,
        Continuation::ReturningHome(ref cont)
            if cont.stage == ReturningHomeStage::DuringReturningHome
    ));
    assert!(game.public.returning_home.workers_returned);
    assert_eq!(ale.context["night_school_manual"], true);
}

fn custom_resolution(res: ReturningHomeResolution) -> PendingResolution {
    PendingResolution::Custom {
        payload: serde_json::to_value(res).unwrap(),
    }
}


#[test]
fn a151_returning_home_copy_is_optional_and_workerless() {
    use crate::model::Improvement;
    for accept in [false, true] {
        let mut game = minstrel_game();
        let placed = game.public.workers_placed.clone();
        let used = game.public.used.clone();
        let Some(Transition::Paused(pending)) = game.pause_at_live_returning_home_offer().unwrap() else {
            panic!("expected a copy offer");
        };
        assert!(is_copy_offer(&pending));
        assert_eq!(pending.player, 1);
        let payload = if accept {
            serde_json::json!({"action":"accept","detail":Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            }})
        } else {
            serde_json::json!({"action":"decline"})
        };
        game.pending = None;
        apply_returning_home_resolution(&mut game, &pending, &payload).unwrap();
        let owner = &game.public.players[1];
        assert_eq!(
            owner.improvements.contains(&Improvement::Fireplace2),
            accept
        );
        assert_eq!(owner.supply.get(Good::Clay), if accept { 0 } else { 2 });
        assert_eq!(game.public.workers_placed, placed);
        assert_eq!(game.public.used, used);
    }
}

fn custom_resolution(res: ReturningHomeResolution) -> PendingResolution {
    PendingResolution::Custom {
        payload: serde_json::to_value(res).unwrap(),
    }
}

#[test]
fn stage_order_and_real_worker_return_boundary() {
    let mut game = test_game(2);
    // Play all 4 worker placements in round 1 (non-harvest round).
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.returning_home.placements.len(), 1);
    assert!(!game.public.returning_home.workers_returned);
    assert_eq!(
        game.public.returning_home.work_phase_gains[0]
            .get(&Good::Wood)
            .copied(),
        Some(3)
    );

    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();
    // Last worker placement finishes round 1 and starts round 2.
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 2);
    // Round 2 started fresh: per-round ledger was reset.
    assert!(game.public.returning_home.is_empty());
}

#[test]
fn pre_harvest_stages_execute_once_and_set_workers_returned() {
    let mut game = test_game(2);
    game.public
        .returning_home
        .record_worker_placement(0, Space::Forest, 1, 2, false);
    assert!(!game.public.returning_home.workers_returned);
    assert!(!game
        .public
        .returning_home
        .is_stage_completed(ReturningHomeStage::ReturningHomeStart));

    game.run_pre_harvest_returning_home_stages().unwrap();

    assert!(game.public.returning_home.workers_returned);
    for stage in ReturningHomeStage::PRE_HARVEST {
        assert!(game.public.returning_home.is_stage_completed(stage));
    }
    assert!(!game
        .public
        .returning_home
        .is_stage_completed(ReturningHomeStage::RoundEnd));

    // Idempotent second call does not duplicate completed_stages entries.
    let count_before = game.public.returning_home.completed_stages.len();
    game.run_pre_harvest_returning_home_stages().unwrap();
    assert_eq!(
        game.public.returning_home.completed_stages.len(),
        count_before
    );

    // Post-harvest round-end stage completes RoundEnd.
    game.run_post_harvest_round_end_stage().unwrap();
    assert!(game
        .public
        .returning_home
        .is_stage_completed(ReturningHomeStage::RoundEnd));
}

#[test]
fn a029_round_end_optional_payment_accept_decline_and_unaffordable() {
    let mut game = test_game(2);
    game.public.players[0].supply.set(Good::Grain, 1);
    game.public.players[0].supply.set(Good::Food, 0);

    let effect = ScheduledHomeEffect {
        stage: ReturningHomeStage::RoundEnd,
        owner: 0,
        card_id: "A029".into(),
        effect_order: 0,
        max_per_round: Some(1),
        worker_index: None,
        op: ReturningHomeOp::OptionalPayment {
            cost: BTreeMap::from([(Good::Grain, 1)]),
            gain_goods: BTreeMap::from([(Good::Food, 1)]),
            gain_points: 1,
            grant_to_others: None,
            extra_action: None,
            workerless_space: None,
        },
    };

    // Accept path
    let mut accept_game = game.clone();
    let t = execute_returning_home_queue(
        &mut accept_game,
        ReturningHomeStage::RoundEnd,
        vec![effect.clone()],
    )
    .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    let t2 = accept_game
        .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
        .unwrap();
    assert_eq!(t2, Transition::Completed);
    assert_eq!(accept_game.public.players[0].supply.get(Good::Grain), 0);
    assert_eq!(accept_game.public.players[0].supply.get(Good::Food), 1);
    assert_eq!(accept_game.public.players[0].bonus_points, 1);

    // Decline path
    let mut decline_game = game.clone();
    let t = execute_returning_home_queue(
        &mut decline_game,
        ReturningHomeStage::RoundEnd,
        vec![effect.clone()],
    )
    .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    decline_game
        .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Decline))
        .unwrap();
    assert_eq!(decline_game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(decline_game.public.players[0].bonus_points, 0);

    // Unaffordable (no-trigger) path
    let mut poor_game = test_game(2);
    poor_game.public.players[0].supply.set(Good::Grain, 0);
    let t =
        execute_returning_home_queue(&mut poor_game, ReturningHomeStage::RoundEnd, vec![effect])
            .unwrap();
    assert_eq!(t, Transition::Completed);
    assert!(poor_game.pending.is_none());
}

#[test]
fn a035_worker_returning_from_fishing_and_no_trigger() {
    let mut game = test_game(2);
    game.public
        .returning_home
        .record_worker_placement(0, Space::Fishing, 1, 2, true);
    game.public
        .returning_home
        .record_worker_placement(1, Space::Forest, 1, 2, true);

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::WorkerReturning, Some(0));
    assert_eq!(ctx.workers_returned_from_space(0, Space::Fishing), 1);
    assert_eq!(ctx.workers_returned_from_space(1, Space::Fishing), 0);
    assert_eq!(ctx.current_worker.unwrap().space, Space::Fishing);
}

#[test]
fn a053_work_phase_building_resources_tracking_and_no_trigger() {
    let mut game = test_game(2);
    let before = game.public.players[0].clone();
    let mut after = before.clone();
    after.supply.set(Good::Wood, 3);
    after.supply.set(Good::Clay, 2);
    after.supply.set(Good::Reed, 1);
    after.supply.set(Good::Stone, 1);
    let initial_food = before.supply.get(Good::Food);
    after.supply.set(Good::Food, initial_food + 5); // non-building resource must not count
    game.public
        .returning_home
        .record_supply_delta(0, &before, &after);
    after.supply.pay(Good::Wood, 3).unwrap(); // spending does not undo a gain
    game.public.players[0] = after;

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::RoundEnd, None);
    assert_eq!(ctx.work_phase_building_resources_gained(0), 7);
    assert_eq!(ctx.work_phase_good_gained(0, Good::Food), 5);
    assert_eq!(ctx.work_phase_building_resources_gained(1), 0);
}

#[test]
fn a053_count_closes_at_returning_home_and_restarts_with_the_round() {
    let mut game = test_game(2);
    let gain_three = |game: &mut Game| {
        let supply = &mut game.public.players[0].supply;
        supply.gain(Good::Clay, 3);
        supply.work_phase_building_resources_gained()
    };
    assert_eq!(gain_three(&mut game), 3);
    game.run_pre_harvest_returning_home_stages().unwrap();
    assert_eq!(gain_three(&mut game), 3, "returning home is not counted");
    game.start_round().unwrap();
    assert_eq!(gain_three(&mut game), 3, "the next round counts from zero");
}

#[test]
fn a100_all_accumulation_spaces_and_once_per_round_cap() {
    let mut game = test_game(2);
    // Player 0 returns from a goods accumulation space AND an animal accumulation space,
    // plus MeetingPlace in card mode (which is NOT an accumulation space).
    game.public
        .returning_home
        .record_worker_placement(0, Space::Forest, 1, 2, true);
    game.public
        .returning_home
        .record_worker_placement(0, Space::SheepMarket, 2, 2, true);
    game.public
        .returning_home
        .record_worker_placement(0, Space::MeetingPlace, 3, 2, true);

    // Card-mode context: Forest + SheepMarket = 2, MeetingPlace excluded.
    let ctx = ReturningHomeContext {
        public: &game.public,
        players: 2,
        card_mode: true,
        stage: ReturningHomeStage::WorkerReturning,
        current_worker: None,
    };
    assert_eq!(ctx.workers_returned_from_accumulation_spaces(0), 2);
    assert!(is_any_accumulation_space(Space::SheepMarket, 2, true));
    assert!(is_any_accumulation_space(Space::PigMarket, 2, true));
    assert!(is_any_accumulation_space(Space::CattleMarket, 2, true));
    assert!(!is_any_accumulation_space(Space::MeetingPlace, 2, true));
    assert!(is_any_accumulation_space(Space::MeetingPlace, 2, false));

    // Once-per-round cap: two scheduled A100 triggers in the same round fire only once!
    game.public.players[0].supply.set(Good::Food, 5);
    let mk = |worker_index| ScheduledHomeEffect {
        stage: ReturningHomeStage::WorkerReturning,
        owner: 0,
        card_id: "A100".into(),
        effect_order: 0,
        max_per_round: Some(1),
        worker_index: Some(worker_index),
        op: ReturningHomeOp::OptionalPayment {
            cost: BTreeMap::from([(Good::Food, 1)]),
            gain_goods: BTreeMap::new(),
            gain_points: 1,
            grant_to_others: None,
            extra_action: None,
            workerless_space: None,
        },
    };
    let t = execute_returning_home_queue(
        &mut game,
        ReturningHomeStage::WorkerReturning,
        vec![mk(0), mk(1)],
    )
    .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    let t2 = game
        .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
        .unwrap();
    // Second A100 entry was skipped by max_per_round == Some(1), so queue completed immediately!
    assert_eq!(t2, Transition::Completed);
    assert_eq!(game.public.players[0].supply.get(Good::Food), 4);
    assert_eq!(game.public.players[0].bonus_points, 1);
}

#[test]
fn a141_board_occupancy_and_b139_board_wood_scopes() {
    let mut game = test_game(4);
    game.public.round = 5;
    game.public.used.insert(Space::GrainSeeds);
    game.public.used.insert(Space::VegetableSeeds);
    // Clear all board wood spaces.
    game.public.accumulations.insert(Space::Forest, 0);
    game.public.accumulations.insert(Space::Copse, 0);
    game.public.accumulations.insert(Space::Grove, 0);
    // Schedule future round wood delivery on round 7.
    game.public.players[0]
        .round_space_deliveries
        .entry(7)
        .or_default()
        .push(RoundSpaceDelivery {
            card_id: "TEST".into(),
            payload: RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 2,
            },
            action: None,
        });

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::ReturningHomeStart, None);
    assert!(ctx.is_space_occupied(Space::GrainSeeds));
    assert!(ctx.is_space_occupied(Space::VegetableSeeds));
    assert!(!ctx.is_space_occupied(Space::Fishing));
    assert!(ctx.round_in(&[5, 8, 11, 14]));
    assert!(ctx.is_board_wood_empty(BoardWoodScope::ActionSpacesOnly));
    assert!(!ctx.is_board_wood_empty(BoardWoodScope::ActionSpacesAndFutureRoundDeliveries));
    assert_eq!(
        ctx.board_wood_total(BoardWoodScope::ActionSpacesAndFutureRoundDeliveries),
        2
    );
}

#[test]
fn c097_grant_to_others_clockwise_order_and_any_player_space_check() {
    let mut game = test_game(3);
    game.public.start_player = 1;
    game.public
        .returning_home
        .record_worker_placement(2, Space::GrainSeeds, 1, 3, true);
    game.public.players[1].supply.set(Good::Food, 0);
    game.public.players[2].supply.set(Good::Food, 0);

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::WorkerReturning, None);
    assert!(ctx.any_worker_returned_from_space(Space::GrainSeeds));
    assert!(!ctx.any_worker_returned_from_space(Space::VegetableSeeds));

    let effect = ScheduledHomeEffect {
        stage: ReturningHomeStage::WorkerReturning,
        owner: 0,
        card_id: "C097".into(),
        effect_order: 0,
        max_per_round: None,
        worker_index: Some(0),
        op: ReturningHomeOp::GrantToOthers {
            recipient_filter: OtherPlayerFilter::OwnersWhoUsedSpaces {
                spaces: vec![Space::GrainSeeds, Space::VegetableSeeds],
            },
            good: Good::Food,
            amount: 2,
        },
    };
    let t =
        execute_returning_home_queue(&mut game, ReturningHomeStage::WorkerReturning, vec![effect])
            .unwrap();
    assert_eq!(t, Transition::Completed);
    // Only player 2 used GrainSeeds; player 1 did not.
    assert_eq!(game.public.players[1].supply.get(Good::Food), 0);
    assert_eq!(game.public.players[2].supply.get(Good::Food), 2);
}

#[test]
fn c155_play_round_and_occupied_round_action_space_cards() {
    let mut game = test_game(2);
    game.public.round = 3;
    game.public.players[0]
        .card_play_rounds
        .insert("C155".into(), 3);
    game.public.used.insert(Space::Forest); // base board -> excluded
    game.public.used.insert(Space::Lessons); // lessons -> excluded
    game.public.used.insert(Space::MajorImprovement); // round 1-14 card -> included
    game.public.used.insert(Space::SheepMarket); // round 1-14 card -> included

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::ReturningHomeStart, None);
    assert!(ctx.card_played_this_round(0, "C155"));
    assert!(!ctx.card_played_this_round(1, "C155"));
    assert_eq!(ctx.occupied_round_action_space_card_count(), 2);

    // Next round: no longer played this round.
    game.public.round = 4;
    let ctx_next =
        ReturningHomeContext::from_game(&game, ReturningHomeStage::ReturningHomeStart, None);
    assert!(!ctx_next.card_played_this_round(0, "C155"));
    assert_eq!(ctx_next.card_play_round(0, "C155"), Some(3));
}

#[test]
fn e113_godmother_rewards_returning_home_extra_family_growth() {
    // E113 教母 (Godmother): the owner gains 1 vegetable for each actual
    // own Family Growth action, including one granted as a returning-home
    // extra action rather than taken on a growth action space
    // (data/bga-card-tests/E113.json:
    // E113-vegetable-on-family-growth / E113-multiple-family-growth).
    let mut game = test_game(2);
    game.replace_card_set(crate::cards::CardSet::new(
        crate::cards::verified_band_e_cards(),
    ));
    game.public.players[0].played_cards.push("E113".into());
    // Default two rooms plus these two give the empty rooms both growths
    // require (family 2 -> 3 -> 4).
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[0].farm[2].tile = Tile::Room;
    game.public.players[0].supply.set(Good::Vegetable, 0);

    let growth = |effect_order| ScheduledHomeEffect {
        stage: ReturningHomeStage::AfterReturningHome,
        owner: 0,
        card_id: "D010".into(),
        effect_order,
        max_per_round: None,
        worker_index: None,
        op: ReturningHomeOp::ExtraAction {
            action: ExtraHomeAction::FamilyGrowth {
                requires_room: true,
            },
        },
    };
    // A non-growth extra action in the same queue must not reward E113
    // (E113-not-triggered-on-other-spaces).
    let non_growth = ScheduledHomeEffect {
        stage: ReturningHomeStage::AfterReturningHome,
        owner: 0,
        card_id: "D010".into(),
        effect_order: 2,
        max_per_round: None,
        worker_index: None,
        op: ReturningHomeOp::ExtraAction {
            action: ExtraHomeAction::PlayMinorImprovement,
        },
    };
    let t = execute_returning_home_queue(
        &mut game,
        ReturningHomeStage::AfterReturningHome,
        vec![growth(0), growth(1), non_growth],
    )
    .unwrap();
    assert_eq!(t, Transition::Completed);
    assert_eq!(game.public.players[0].family, 4);
    assert_eq!(game.public.players[0].newborns, 2);
    // One mandatory vegetable per actual own growth, and no more.
    assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 2);
    assert_eq!(game.public.players[1].family, 2);
    assert_eq!(game.public.players[1].supply.get(Good::Vegetable), 0);
}

#[test]
fn d010_d018_d052_d079_d102_d107_capabilities() {
    let mut game = test_game(2);
    game.public.round = 8;
    // D010: rooms > family (3 rooms, 2 family) + optional payment -> FamilyGrowth
    game.public.players[0].farm[1].tile = Tile::Room;
    game.public.players[0].supply.set(Good::Food, 3);
    game.public.players[0].supply.set(Good::Wood, 2);
    game.public.players[0].supply.set(Good::Clay, 3);
    game.public.players[0].supply.set(Good::Vegetable, 2);
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    game.public.players[0].farm[3].stable = true;

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::AfterReturningHome, None);
    assert!(ctx.rooms_exceed_family(0));
    assert!(!ctx.rooms_exceed_family(1));
    assert!(ctx.supply_exceeds(0, Good::Clay, Good::Wood)); // D052
    assert_eq!(ctx.vegetable_field_count(0), 1); // D079
    assert_eq!(ctx.vegetable_in_supply(0), 2); // D079
    assert!(ctx.has_empty_stable(0)); // D102
    assert_eq!(ctx.stable_count(0), 1);

    // D018: WorkerlessSpaceUse on Farmland without touching `used` or `workers_placed`.
    let used_before = game.public.used.clone();
    let placed_before = game.public.workers_placed.clone();
    let d018 = ScheduledHomeEffect {
        stage: ReturningHomeStage::AfterReturningHome,
        owner: 0,
        card_id: "D018".into(),
        effect_order: 0,
        max_per_round: Some(1),
        worker_index: None,
        op: ReturningHomeOp::WorkerlessSpaceUse {
            space: Space::Farmland,
            cost: BTreeMap::from([(Good::Wood, 2), (Good::Food, 1)]),
            effect: WorkerlessSpaceEffect::PlowField { cell: 4 },
        },
    };
    let d010 = ScheduledHomeEffect {
        stage: ReturningHomeStage::AfterReturningHome,
        owner: 0,
        card_id: "D010".into(),
        effect_order: 1,
        max_per_round: Some(1),
        worker_index: None,
        op: ReturningHomeOp::ExtraAction {
            action: ExtraHomeAction::FamilyGrowth {
                requires_room: true,
            },
        },
    };
    execute_returning_home_queue(
        &mut game,
        ReturningHomeStage::AfterReturningHome,
        vec![d018, d010],
    )
    .unwrap();
    assert_eq!(
        game.public.players[0].farm[4].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_eq!(game.public.used, used_before);
    assert_eq!(game.public.workers_placed, placed_before);
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].newborns, 1);

    // D102 + D107: Choice with ReturnStable and clay-spend options.
    let d102 = ScheduledHomeEffect {
        stage: ReturningHomeStage::ReturningHomeStart,
        owner: 0,
        card_id: "D102".into(),
        effect_order: 0,
        max_per_round: Some(1),
        worker_index: None,
        op: ReturningHomeOp::Choice {
            options: vec![ReturningHomeChoiceOption {
                label: "return_stable".into(),
                cost: BTreeMap::new(),
                gain_goods: BTreeMap::new(),
                gain_points: 0,
                extra_action: Some(ExtraHomeAction::ReturnStable {
                    cell: 3,
                    gain_goods: BTreeMap::from([(Good::Wood, 1)]),
                }),
                workerless_space: None,
            }],
            allow_decline: true,
        },
    };
    let t = execute_returning_home_queue(
        &mut game,
        ReturningHomeStage::ReturningHomeStart,
        vec![d102],
    )
    .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    game.resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::ChooseOption {
        index: 0,
    }))
    .unwrap();
    assert!(!game.public.players[0].farm[3].stable);
    assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);

    // D107: Choice spending clay for food/points.
    let d107 = ScheduledHomeEffect {
        stage: ReturningHomeStage::DuringReturningHome,
        owner: 0,
        card_id: "D107".into(),
        effect_order: 0,
        max_per_round: Some(1),
        worker_index: None,
        op: ReturningHomeOp::Choice {
            options: vec![ReturningHomeChoiceOption {
                label: "spend_clay_for_vp".into(),
                cost: BTreeMap::from([(Good::Clay, 2)]),
                gain_goods: BTreeMap::from([(Good::Food, 1)]),
                gain_points: 2,
                extra_action: None,
                workerless_space: None,
            }],
            allow_decline: true,
        },
    };
    let t = execute_returning_home_queue(
        &mut game,
        ReturningHomeStage::DuringReturningHome,
        vec![d107],
    )
    .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    game.resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::ChooseOption {
        index: 0,
    }))
    .unwrap();
    assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);
    assert_eq!(game.public.players[0].bonus_points, 2);
}

#[test]
fn newborn_worker_tracking() {
    let mut game = test_game(2);
    game.public
        .returning_home
        .record_worker_placement(0, Space::FamilyGrowthWithRoom, 1, 2, true);
    game.public
        .returning_home
        .record_newborn_placement(0, Space::FamilyGrowthWithRoom);

    let ctx = ReturningHomeContext::from_game(&game, ReturningHomeStage::WorkerReturning, Some(1));
    assert_eq!(ctx.newborns_returned_by(0), 1);
    assert!(ctx.has_newborn_returned(0));
    assert!(!ctx.has_newborn_returned(1));
    assert!(ctx.current_worker.unwrap().is_newborn);
    assert_eq!(
        ctx.workers_returned_from_space(0, Space::FamilyGrowthWithRoom),
        2
    );
}

#[test]
fn simultaneous_ordering_clockwise_and_serde_pause_resume_roundtrip() {
    let mut game = test_game(3);
    game.public.start_player = 2; // Clockwise order: 2 -> 0 -> 1
    game.public.players[0].supply.set(Good::Food, 5);
    game.public.players[2].supply.set(Good::Food, 5);
    game.public.players[2].played_cards = vec!["CARD_B".into(), "CARD_A".into()];

    let e_p0 = ScheduledHomeEffect {
        stage: ReturningHomeStage::RoundEnd,
        owner: 0,
        card_id: "CARD_P0".into(),
        effect_order: 0,
        max_per_round: None,
        worker_index: None,
        op: ReturningHomeOp::OptionalPayment {
            cost: BTreeMap::from([(Good::Food, 1)]),
            gain_goods: BTreeMap::new(),
            gain_points: 3,
            grant_to_others: None,
            extra_action: None,
            workerless_space: None,
        },
    };
    let e_p2_first = ScheduledHomeEffect {
        stage: ReturningHomeStage::RoundEnd,
        owner: 2,
        card_id: "CARD_B".into(), // played first in played_cards!
        effect_order: 0,
        max_per_round: None,
        worker_index: None,
        op: ReturningHomeOp::OptionalPayment {
            cost: BTreeMap::from([(Good::Food, 1)]),
            gain_goods: BTreeMap::new(),
            gain_points: 1,
            grant_to_others: None,
            extra_action: None,
            workerless_space: None,
        },
    };
    let e_p2_second = ScheduledHomeEffect {
        stage: ReturningHomeStage::RoundEnd,
        owner: 2,
        card_id: "CARD_A".into(),
        effect_order: 0,
        max_per_round: None,
        worker_index: None,
        op: ReturningHomeOp::Gain {
            goods: BTreeMap::from([(Good::Wood, 2)]),
            points: 0,
        },
    };

    // Pass in scrambled order; sorter must run CARD_B (p2) -> CARD_A (p2) -> CARD_P0 (p0).
    let t = execute_returning_home_queue(
        &mut game,
        ReturningHomeStage::RoundEnd,
        vec![e_p0, e_p2_second, e_p2_first],
    )
    .unwrap();
    let Transition::Paused(dec1) = t else {
        panic!("expected pause on p2 CARD_B");
    };
    assert_eq!(dec1.player, 2);

    // Full serde_json save/load round-trip while paused!
    let json = serde_json::to_string(&game).unwrap();
    let mut reloaded: Game = serde_json::from_str(&json).unwrap();
    assert_eq!(reloaded.state_hash(), game.state_hash());

    // Resolve p2 CARD_B -> automatically runs p2 CARD_A (Gain 2 Wood) -> pauses on p0 CARD_P0!
    let t2 = reloaded
        .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
        .unwrap();
    let Transition::Paused(dec2) = t2 else {
        panic!("expected second pause on p0 CARD_P0");
    };
    assert_eq!(dec2.player, 0);
    assert_eq!(reloaded.public.players[2].bonus_points, 1);
    assert_eq!(reloaded.public.players[2].supply.get(Good::Wood), 2);

    // Resolve p0 CARD_P0 -> completes without re-applying p2 CARD_A or CARD_B!
    let t3 = reloaded
        .resolve_pending_and_resume(custom_resolution(ReturningHomeResolution::Accept))
        .unwrap();
    assert_eq!(t3, Transition::Completed);
    assert_eq!(reloaded.public.players[2].bonus_points, 1);
    assert_eq!(reloaded.public.players[2].supply.get(Good::Wood), 2);
    assert_eq!(reloaded.public.players[0].bonus_points, 3);
    // A029 ビールベンチ wiring: a completed RoundEnd-stage queue finishes
    // the round tail (start_round), so the paused round advanced and the
    // per-round returning-home ledger is fresh again.
    assert_eq!(reloaded.public.round, 2);
    assert!(!reloaded
        .public
        .returning_home
        .is_stage_completed(ReturningHomeStage::RoundEnd));
}

#[test]
fn state_hash_v5_stability_and_observation_visibility() {
    let mut base = test_game(2);
    let hash_before = base.state_hash();

    // Mutating returning_home ledger and card_play_rounds must NOT alter LOG_VERSION=5 state_hash.
    base.public
        .returning_home
        .record_worker_placement(0, Space::Forest, 1, 2, false);
    base.public.players[0]
        .card_play_rounds
        .insert("C155".into(), 1);
    assert_eq!(base.state_hash(), hash_before);

    // Observation exposes the returning-home ledger and play rounds.
    let obs = base.observation(0).unwrap();
    assert_eq!(obs.public.returning_home.placements.len(), 1);
    assert_eq!(
        obs.public.players[0].card_play_rounds.get("C155").copied(),
        Some(1)
    );
    // Round card helper sanity check across all 14 RoundCard variants.
    for card in RoundCard::ALL {
        assert!(is_round_action_space_card(Space::from(card)));
    }
    assert!(!is_round_action_space_card(Space::Forest));
}

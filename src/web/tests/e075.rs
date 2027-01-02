//! Real Web regression tests for E075 石斧 (Stone Axe).
//!
//! Spec: `data/bga-card-specs/E075.json`; contract cases
//! `data/bga-card-tests/E075.json`. Cost: 1 wood + 1 clay (AND).
//! Prerequisite: 2 occupations. Printed points: 1.
//! Effect: After using a wood accumulation space (Forest, Copse, or Grove),
//! the owner may return 1 stone to the general supply to gain 3 additional
//! wood (`place_on_space: false`, so no stone is placed onto the space).

use super::replay::assert_session_replay;
use super::*;
use crate::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use crate::model::Good;
use crate::pending::{PendingResolution, Transition};

const E075_OCC_A: &str = "E075_WEB_OCC_A";
const E075_OCC_B: &str = "E075_WEB_OCC_B";

/// Build a real Web Session containing the registered E075 definition in
/// `owner_seat`'s hand plus two inert/funding setup occupations to satisfy
/// the 2-occupation prerequisite and printed cost through ordinary play.
fn e075_web_session(
    players: usize,
    additional: bool,
    owner_seat: usize,
    stone_gain: u32,
    seed: u64,
) -> Session {
    let config = Config {
        players,
        seed,
        additional_action_space_enabled: additional,
    };
    let e075 = card_set_for_game(players, true)
        .definition("E075")
        .expect("E075 must be in the implemented card pool")
        .clone();
    let mut occ_a_effects = vec![
        CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 20,
        },
        CardEffect::OnPlayGain {
            good: Good::Wood,
            amount: 2,
        },
        CardEffect::OnPlayGain {
            good: Good::Clay,
            amount: 2,
        },
    ];
    if stone_gain > 0 {
        occ_a_effects.push(CardEffect::OnPlayGain {
            good: Good::Stone,
            amount: stone_gain,
        });
    }
    let mut definitions = vec![
        e075,
        CardDefinition {
            id: E075_OCC_A.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: occ_a_effects,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: E075_OCC_B.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
    ];
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
    hands[owner_seat].push("E075".to_owned());
    hands[owner_seat].push(E075_OCC_A.to_owned());
    hands[owner_seat].push(E075_OCC_B.to_owned());

    for (seat, hand) in hands.iter_mut().enumerate() {
        let minor_count = if seat == owner_seat { 6 } else { 7 };
        for index in 0..minor_count {
            let id = format!("E075_WEB_MIN_{seat}_{index}");
            definitions.push(CardDefinition {
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                use_limit: None,
                post_play: PostPlayDestination::PlayedArea,
            });
            hand.push(id);
        }
        let occ_count = if seat == owner_seat { 5 } else { 7 };
        for index in 0..occ_count {
            let id = format!("E075_WEB_OCC_{seat}_{index}");
            definitions.push(CardDefinition {
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                use_limit: None,
                post_play: PostPlayDestination::PlayedArea,
            });
            hand.push(id);
        }
    }

    let game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        CardSet { definitions },
        hands,
        0,
    )
    .expect("E075 Web scenario must be constructible");
    let mut session = Session::new(config).expect("Session must be constructible");
    session.game = game;
    session
}

fn acc(game: &Game, space: Space) -> u32 {
    game.public.accumulations.get(&space).copied().unwrap_or(0)
}

fn extra_stone(game: &Game, space: Space) -> u32 {
    game.public
        .space_extra_goods
        .get(&space)
        .and_then(|map| map.get(&Good::Stone))
        .copied()
        .unwrap_or(0)
}

fn apply_action(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must be active before {space:?}"
    );
    game.apply(Action { space, detail })
        .unwrap_or_else(|err| panic!("{space:?} must be legal for seat {seat}: {err}"));
}

fn play_human_space(session: &mut Session, space: Space) {
    assert_eq!(session.game.public.active_player, 0);
    session
        .play(&json!({ "space": space, "detail": "None" }))
        .unwrap_or_else(|err| panic!("playing {space:?} must succeed: {err}"));
}

/// Seat 0 plays both setup occupations and E075 across rounds 1 and 2,
/// ending round 2 as start player for round 3.
fn setup_owner_0_in_two_player(session: &mut Session) {
    apply_action(
        &mut session.game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: E075_OCC_A.to_owned(),
        },
    );
    apply_action(&mut session.game, 1, Space::DayLaborer, Detail::None);
    apply_action(&mut session.game, 0, Space::ClayPit, Detail::None);
    apply_action(&mut session.game, 1, Space::Fishing, Detail::None);
    assert_eq!(session.game.public.round, 2);

    apply_action(
        &mut session.game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: E075_OCC_B.to_owned(),
        },
    );
    apply_action(&mut session.game, 1, Space::DayLaborer, Detail::None);
    let wood_before = session.game.public.players[0].supply.wood;
    let clay_before = session.game.public.players[0].supply.clay;
    apply_action(
        &mut session.game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E075".to_owned(),
        },
    );
    let owner = &session.game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "E075"));
    assert_eq!(owner.supply.wood, wood_before - 1);
    assert_eq!(owner.supply.clay, clay_before - 1);
    assert_eq!(owner.card_points, 1);
    apply_action(&mut session.game, 1, Space::Fishing, Detail::None);
    assert_eq!(session.game.public.round, 3);
    assert_eq!(session.game.public.start_player, 0);
}

fn step_e075_offer(game: &mut Game, space: Space, confirmed: bool) {
    let wood_before = game.public.players[0].supply.wood;
    let stone_before = game.public.players[0].supply.stone;
    let pile = acc(game, space);
    let Transition::Paused(pending) = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|err| panic!("{space:?} must be legal: {err}"))
    else {
        panic!("{space:?} must offer E075");
    };
    assert_eq!(pending.player, 0);
    let expected_space = serde_json::to_value(space).unwrap();
    let offer = after_worker_optional_offer(&pending, pending.id)
        .expect("E075 offer must be exposed to Web");
    assert_e075_offer(&offer, expected_space.as_str().unwrap());
    let transition = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({ "confirmed": confirmed }),
        })
        .expect("resolving E075 must resume");
    assert_eq!(transition, Transition::Completed);
    let expected_stone = stone_before - u32::from(confirmed);
    let expected_wood = wood_before + pile + if confirmed { 3 } else { 0 };
    assert_eq!(game.public.players[0].supply.stone, expected_stone);
    assert_eq!(game.public.players[0].supply.wood, expected_wood);
    assert_eq!(acc(game, space), 0);
    assert_eq!(extra_stone(game, space), 0);
}

fn assert_e075_offer(decision: &Value, expected_space: &str) -> u64 {
    assert_eq!(
        decision["type"], "after_worker_optional",
        "unexpected Web decision: {decision}"
    );
    assert_eq!(decision["source_card"], "E075");
    assert_eq!(decision["action"], "space_return_or_place_exchange");
    assert_eq!(decision["space"], expected_space);
    assert_eq!(decision["cost_good"], "stone");
    assert_eq!(decision["cost_amount"], 1);
    assert_eq!(decision["place_on_space"], false);
    assert_eq!(decision["gain_goods"], json!([["wood", 3]]));
    decision["decision_id"].as_u64().expect("decision_id")
}

#[test]
fn e075_web_owner_accept_decline_save_reload_and_no_stone_with_replay() {
    let mut session = e075_web_session(2, false, 0, 2, 0xE075);
    setup_owner_0_in_two_player(&mut session);
    assert_session_replay(&mut session);

    // Non-wood space must not offer E075.
    let mut non_wood = session.clone();
    play_human_space(&mut non_wood, Space::ClayPit);
    assert!(non_wood.view()["decision"].is_null());
    assert_eq!(non_wood.game.public.players[0].supply.stone, 2);

    apply_action(&mut session.game, 0, Space::ClayPit, Detail::None);
    apply_action(&mut session.game, 1, Space::DayLaborer, Detail::None);

    // Forest in round 3 is a non-final worker (round 3 has no harvest).
    let before_forest = session.clone();
    let forest_pile = acc(&session.game, Space::Forest);
    assert!(forest_pile > 0);
    let wood_before = session.game.public.players[0].supply.wood;
    let stone_before = session.game.public.players[0].supply.stone;
    assert_eq!(stone_before, 2);

    play_human_space(&mut session, Space::Forest);
    let decision = session.view()["decision"].clone();
    let id = assert_e075_offer(&decision, "forest");
    assert_eq!(acc(&session.game, Space::Forest), 0);

    // Open decision survives save -> load identically.
    let save = session
        .export_save()
        .expect("live E075 decision must be savable");
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).expect("save must reload");
    assert_eq!(restored.view()["decision"], decision);
    assert_eq!(restored.game.state_hash(), session.game.state_hash());

    // Invalid decision_id and payload leave state unchanged.
    assert!(restored
        .resolve_decision(&json!({ "decision_id": id + 1, "confirmed": true }))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({ "decision_id": id, "confirmed": "yes" }))
        .is_err());
    assert!(restored
        .resolve_decision(&json!({ "decision_id": id }))
        .is_err());
    assert_eq!(restored.view()["decision"], decision);
    assert_eq!(restored.game.public.players[0].supply.stone, stone_before);

    // Accept on reloaded and live sessions produces identical state and replay.
    restored
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .expect("accepting E075 must resolve");
    session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .expect("accepting live E075 must resolve");
    assert!(restored.view()["decision"].is_null());
    assert_eq!(restored.game.public, session.game.public);
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    assert_eq!(
        restored.game.public.players[0].supply.stone,
        stone_before - 1
    );
    assert_eq!(
        restored.game.public.players[0].supply.wood,
        wood_before + forest_pile + 3
    );
    assert_eq!(restored.game.public.round, 4);
    assert_eq!(acc(&restored.game, Space::Forest), 3);
    assert_eq!(extra_stone(&restored.game, Space::Forest), 0);
    assert_session_replay(&mut restored);

    // Decline leaves stone and bonus wood untouched and places nothing on Forest.
    let mut declined = before_forest;
    play_human_space(&mut declined, Space::Forest);
    let decline_id = assert_e075_offer(&declined.view()["decision"], "forest");
    declined
        .resolve_decision(&json!({ "decision_id": decline_id, "confirmed": false }))
        .expect("declining E075 must resolve");
    assert!(declined.view()["decision"].is_null());
    assert_eq!(declined.game.public.players[0].supply.stone, stone_before);
    assert_eq!(
        declined.game.public.players[0].supply.wood,
        wood_before + forest_pile
    );
    assert_eq!(declined.game.public.round, 4);
    assert_eq!(acc(&declined.game, Space::Forest), 3);
    assert_eq!(extra_stone(&declined.game, Space::Forest), 0);
    assert_session_replay(&mut declined);

    // With 0 stone, Forest completes immediately with no offer and normal wood.
    let mut no_stone = e075_web_session(2, false, 0, 0, 0xE0750);
    setup_owner_0_in_two_player(&mut no_stone);
    let no_stone_pile = acc(&no_stone.game, Space::Forest);
    let no_stone_wood = no_stone.game.public.players[0].supply.wood;
    assert_eq!(no_stone.game.public.players[0].supply.stone, 0);
    play_human_space(&mut no_stone, Space::Forest);
    assert!(no_stone.view()["decision"].is_null());
    assert_eq!(no_stone.game.public.players[0].supply.stone, 0);
    assert_eq!(
        no_stone.game.public.players[0].supply.wood,
        no_stone_wood + no_stone_pile
    );
    assert_session_replay(&mut no_stone);
}

#[test]
fn e075_web_same_round_copse_and_grove_and_owner_only_with_replay() {
    // 4-player regular board includes Forest, Copse, Grove, and ResourceMarket.
    let mut session = e075_web_session(4, false, 0, 3, 0xE0753);

    // Round 1: seat 0 plays occ A; seat 1 gains 1 stone from ResourceMarket.
    apply_action(
        &mut session.game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: E075_OCC_A.to_owned(),
        },
    );
    apply_action(&mut session.game, 1, Space::ResourceMarket, Detail::None);
    apply_action(&mut session.game, 2, Space::Fishing, Detail::None);
    apply_action(&mut session.game, 3, Space::TravelingPlayers, Detail::None);
    apply_action(&mut session.game, 0, Space::ClayPit, Detail::None);
    apply_action(&mut session.game, 1, Space::DayLaborer, Detail::None);
    apply_action(&mut session.game, 2, Space::ReedBank, Detail::None);
    apply_action(&mut session.game, 3, Space::Hollow, Detail::None);
    assert_eq!(session.game.public.round, 2);

    // Round 2: seat 0 plays occ B and E075, becoming start player for round 3.
    apply_action(
        &mut session.game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: E075_OCC_B.to_owned(),
        },
    );
    apply_action(&mut session.game, 1, Space::Fishing, Detail::None);
    apply_action(&mut session.game, 2, Space::TravelingPlayers, Detail::None);
    apply_action(&mut session.game, 3, Space::Hollow, Detail::None);
    apply_action(
        &mut session.game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E075".to_owned(),
        },
    );
    apply_action(&mut session.game, 1, Space::DayLaborer, Detail::None);
    apply_action(&mut session.game, 2, Space::ReedBank, Detail::None);
    apply_action(&mut session.game, 3, Space::ClayPit, Detail::None);
    assert_eq!(session.game.public.round, 3);
    assert_eq!(session.game.public.start_player, 0);
    assert_eq!(session.game.public.players[1].supply.stone, 1);

    // Round 3, worker 1: verify live Session path on a branch, then step deterministically.
    let mut forest_branch = session.clone();
    play_human_space(&mut forest_branch, Space::Forest);
    let id_forest = assert_e075_offer(&forest_branch.view()["decision"], "forest");
    forest_branch
        .resolve_decision(&json!({ "decision_id": id_forest, "confirmed": true }))
        .unwrap();
    assert_session_replay(&mut forest_branch);
    step_e075_offer(&mut session.game, Space::Forest, true);

    // Non-owner (seat 1) with stone uses Grove -> must not trigger seat 0's E075.
    let grove_pile_r3 = acc(&session.game, Space::Grove);
    let owner_stone_mid = session.game.public.players[0].supply.stone;
    let owner_wood_mid = session.game.public.players[0].supply.wood;
    let other_wood_before = session.game.public.players[1].supply.wood;
    apply_action(&mut session.game, 1, Space::Grove, Detail::None);
    assert!(session.view()["decision"].is_null());
    assert_eq!(session.game.public.players[0].supply.stone, owner_stone_mid);
    assert_eq!(session.game.public.players[0].supply.wood, owner_wood_mid);
    assert_eq!(session.game.public.players[1].supply.stone, 1);
    assert_eq!(
        session.game.public.players[1].supply.wood,
        other_wood_before + grove_pile_r3
    );
    apply_action(&mut session.game, 2, Space::DayLaborer, Detail::None);
    apply_action(&mut session.game, 3, Space::TravelingPlayers, Detail::None);

    // Round 3, worker 2 (same round): owner uses Copse -> offers again and accepts.
    step_e075_offer(&mut session.game, Space::Copse, true);
    apply_action(&mut session.game, 1, Space::Fishing, Detail::None);
    apply_action(&mut session.game, 2, Space::ClayPit, Detail::None);
    apply_action(&mut session.game, 3, Space::ReedBank, Detail::None);
    assert_eq!(session.game.public.round, 4);
    assert_session_replay(&mut session);

    // Round 4: owner uses Grove -> offers and declines.
    let grove_pile_r4 = acc(&session.game, Space::Grove);
    let wood_before_grove = session.game.public.players[0].supply.wood;
    let stone_before_grove = session.game.public.players[0].supply.stone;
    assert_eq!(stone_before_grove, 1);
    play_human_space(&mut session, Space::Grove);
    let id_grove = assert_e075_offer(&session.view()["decision"], "grove");
    session
        .resolve_decision(&json!({ "decision_id": id_grove, "confirmed": false }))
        .unwrap();
    assert_eq!(
        session.game.public.players[0].supply.stone,
        stone_before_grove
    );
    assert_eq!(
        session.game.public.players[0].supply.wood,
        wood_before_grove + grove_pile_r4
    );
    assert_eq!(acc(&session.game, Space::Grove), 0);
    assert_eq!(extra_stone(&session.game, Space::Grove), 0);
    assert_session_replay(&mut session);
}

#[test]
fn e075_web_final_harvest_placement_preserves_choice_and_replays() {
    let mut session = e075_web_session(2, false, 0, 2, 0xE0754);
    setup_owner_0_in_two_player(&mut session);

    // Round 3: seat 1 takes Meeting Place so seat 0 finishes round 4.
    apply_action(&mut session.game, 0, Space::DayLaborer, Detail::None);
    apply_action(&mut session.game, 1, Space::MeetingPlace, Detail::None);
    apply_action(&mut session.game, 0, Space::ClayPit, Detail::None);
    apply_action(&mut session.game, 1, Space::Fishing, Detail::None);
    assert_eq!(session.game.public.round, 4);
    assert_eq!(session.game.public.start_player, 1);

    apply_action(&mut session.game, 1, Space::DayLaborer, Detail::None);
    apply_action(&mut session.game, 0, Space::ClayPit, Detail::None);
    apply_action(&mut session.game, 1, Space::Fishing, Detail::None);
    assert_eq!(session.game.public.active_player, 0);
    assert_eq!(session.game.public.workers_placed, vec![1, 2]);
    assert!(session.game.will_harvest_after_work());

    let forest_pile = acc(&session.game, Space::Forest);
    assert_eq!(forest_pile, 12);
    let wood_before = session.game.public.players[0].supply.wood;
    let stone_before = session.game.public.players[0].supply.stone;
    let food_before = session.game.public.players[0].supply.food;
    assert!(food_before >= 4);

    play_human_space(&mut session, Space::Forest);
    let decision = session.view()["decision"].clone();
    let id = assert_e075_offer(&decision, "forest");

    for confirmed in [false, true] {
        let expected_stone = stone_before - u32::from(confirmed);
        let expected_wood = wood_before + forest_pile + if confirmed { 3 } else { 0 };
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({ "decision_id": id, "confirmed": confirmed }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("E075's final work choice must resume into ordinary feeding");
        };
        let trial = work.final_work_projection(&branch.game).unwrap();
        assert_eq!(trial.public.workers_placed, vec![2, 2]);
        assert_eq!(trial.public.players[0].supply.stone, expected_stone);
        assert_eq!(trial.public.players[0].supply.wood, expected_wood);
        assert_eq!(acc(&trial, Space::Forest), 0);
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(branch.view()["harvest"]["preview"], json!(preview));
        assert_eq!(preview.players[0].supply.stone, expected_stone);
        assert_eq!(preview.players[0].supply.wood, expected_wood);
        branch
            .harvest(&json!({ "feeding": FeedingPlan::default() }))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("ordinary feeding must lead to breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({ "breeding": BreedingPlan::simple(&fed.players[0]) }))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(branch.game.public.players[0].supply.stone, expected_stone);
        assert_eq!(branch.game.public.players[0].supply.wood, expected_wood);
        assert_eq!(branch.game.public.players[0].supply.food, food_before - 4);
        assert_session_replay(&mut branch);
    }
}

#[test]
fn e075_web_cpu_owner_offer_is_hidden_and_declines_by_default() {
    let mut session = e075_web_session(2, false, 1, 1, 0xE0755);
    apply_action(&mut session.game, 0, Space::DayLaborer, Detail::None);
    apply_action(
        &mut session.game,
        1,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: E075_OCC_A.to_owned(),
        },
    );
    apply_action(&mut session.game, 0, Space::Fishing, Detail::None);
    apply_action(&mut session.game, 1, Space::ClayPit, Detail::None);
    assert_eq!(session.game.public.round, 2);

    apply_action(&mut session.game, 0, Space::DayLaborer, Detail::None);
    apply_action(
        &mut session.game,
        1,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: E075_OCC_B.to_owned(),
        },
    );
    apply_action(&mut session.game, 0, Space::Fishing, Detail::None);
    apply_action(
        &mut session.game,
        1,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E075".to_owned(),
        },
    );
    assert_eq!(session.game.public.round, 3);
    assert_eq!(session.game.public.start_player, 1);

    let forest_pile = acc(&session.game, Space::Forest);
    let wood_before = session.game.public.players[1].supply.wood;
    let stone_before = session.game.public.players[1].supply.stone;
    assert_eq!(stone_before, 1);

    let mut game = session.game.clone();
    let Transition::Paused(pending) = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest must be legal for seat 1")
    else {
        panic!("seat 1 using Forest with E075 and stone must pause");
    };
    assert_eq!(pending.player, 1);
    assert!(
        after_worker_optional_offer(&pending, pending.id).is_none(),
        "CPU owner's E075 offer must not be presented to human seat 0"
    );
    let answer = pending
        .headless_default_resolution()
        .expect("E075 must provide a headless default resolution");
    assert!(matches!(
        &answer,
        PendingResolution::Custom { payload } if payload["confirmed"] == json!(false)
    ));
    let transition = game
        .resolve_pending_and_resume(answer)
        .expect("headless decline must resume");
    assert_eq!(transition, Transition::Completed);
    assert_eq!(game.public.players[1].supply.stone, stone_before);
    assert_eq!(
        game.public.players[1].supply.wood,
        wood_before + forest_pile
    );
    assert_eq!(acc(&game, Space::Forest), 0);
    assert_eq!(extra_stone(&game, Space::Forest), 0);

    session.game = game;
    assert_session_replay(&mut session);
}

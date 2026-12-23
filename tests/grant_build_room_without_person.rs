//! GrantBuildRoomWithoutPerson anytime action variant tests.
//!
//! Tests the engine's V10 free action handling for
//! `AnytimeActionKind::GrantBuildRoomWithoutPerson` (E014 Wood Saw).

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{
    card_set_for_game, AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind, CardEffect,
    CardKind, CommitBoundary, GrantBuildRoomCondition,
};
use agricola_re_ai::engine::{AnytimePayload, Detail, FreeAction};
use agricola_re_ai::model::{Good, Space, Tile};
use harness::Scenario;

fn grant_build_room_action() -> FreeAction {
    FreeAction::CardAnytime {
        card_id: "TEST_GRANT_ROOM".into(),
        effect_index: 0,
        payload: AnytimePayload::Simple,
    }
}

fn setup_scenario() -> Scenario {
    let mut s = Scenario::new(3);
    s.set_good(0, Good::Wood, 5);
    s.set_good(0, Good::Reed, 2);
    // Ensure player 0 has room building sites available
    s.set_family(0, 2);
    s.set_family(1, 3);
    s.set_family(2, 3);
    s
}

fn setup_scenario_with_card() -> Scenario {
    let mut s = setup_scenario();
    // Add a test card with the GrantBuildRoomWithoutPerson effect
    let mut set = card_set_for_game(3, true);
    set.definitions.push(agricola_re_ai::cards::CardDefinition {
        use_limit: None,
        id: "TEST_GRANT_ROOM".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(
            agricola_re_ai::cards::AnytimeSpec {
                allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::GrantBuildRoomWithoutPerson {
                    condition: GrantBuildRoomCondition::AllOtherPlayersMoreFamily,
                },
            },
        )],
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    });
    s.game.card_set = set;
    s.give_hand_card(0, "TEST_GRANT_ROOM");
    s
}

#[test]
fn grant_build_room_definition_matches_variant() {
    let s = setup_scenario_with_card();
    let def = s
        .game
        .card_set
        .definition("TEST_GRANT_ROOM")
        .expect("TEST_GRANT_ROOM must be in the test pool");
    assert_eq!(def.kind, CardKind::MinorImprovement);
    assert_eq!(def.effects.len(), 1);
    match &def.effects[0] {
        CardEffect::Anytime(spec) => {
            assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
            assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
            assert!(spec
                .allowed_windows
                .contains(&AnytimeWindowKind::OwnTurnBeforeWork));
            match &spec.action {
                AnytimeActionKind::GrantBuildRoomWithoutPerson { condition } => {
                    assert_eq!(
                        *condition,
                        GrantBuildRoomCondition::AllOtherPlayersMoreFamily
                    );
                }
                other => panic!(
                    "TEST_GRANT_ROOM effect must be GrantBuildRoomWithoutPerson, got {other:?}"
                ),
            }
        }
        other => panic!("TEST_GRANT_ROOM effect must be Anytime, got {other:?}"),
    }
}

#[test]
fn grant_build_room_requires_all_other_players_more_family() {
    let mut s = setup_scenario_with_card();
    s.play_minor("TEST_GRANT_ROOM").expect("play test card");
    s.apply(Space::Forest, Detail::None)
        .expect("opponent work action");

    // Player 0 has family 2, players 1 and 2 have family 3 -> condition met
    let legal = s.game.legal_anytime_actions(0);
    assert!(legal.contains(&grant_build_room_action()));

    // Change player 2 to family 2 -> condition not met
    s.game.public.players[2].family = 2;
    let legal = s.game.legal_anytime_actions(0);
    assert!(!legal.contains(&grant_build_room_action()));
}

#[test]
fn grant_build_room_builds_room_without_person() {
    let mut s = setup_scenario_with_card();
    s.play_minor("TEST_GRANT_ROOM").expect("play test card");
    s.apply(Space::Forest, Detail::None)
        .expect("opponent work action");

    // Condition met: player 0 family 2, others family 3
    let workers_before = s.game.public.workers_placed[0];
    let active_before = s.game.public.active_player;

    s.game.apply_free(0, grant_build_room_action()).unwrap();

    let p = &s.game.public.players[0];
    // A room was built (check that a field cell became a room)
    let rooms_built = p.farm.iter().filter(|c| matches!(c.tile, Tile::Room)).count();
    assert_eq!(rooms_built, 1, "exactly one room should be built");

    // No worker was placed
    assert_eq!(s.game.public.workers_placed[0], workers_before);
    assert_eq!(s.game.public.active_player, active_before);

    // Resources paid (5 wood + 2 reed for wood house)
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.reed, 0);
}

#[test]
fn grant_build_room_requires_affordable_room_cost() {
    let mut s = setup_scenario_with_card();
    s.play_minor("TEST_GRANT_ROOM").expect("play test card");
    s.apply(Space::Forest, Detail::None)
        .expect("opponent work action");

    // Remove resources so player can't afford room
    s.game.public.players[0].supply.set(Good::Wood, 0);
    s.game.public.players[0].supply.set(Good::Reed, 0);

    let legal = s.game.legal_anytime_actions(0);
    assert!(!legal.contains(&grant_build_room_action()));
}

#[test]
fn grant_build_room_requires_available_room_site() {
    let mut s = setup_scenario_with_card();
    // Fill all farm cells with rooms to block room building
    for i in 0..15 {
        s.game.public.players[0].farm[i].tile = Tile::Room;
    }
    s.play_minor("TEST_GRANT_ROOM").expect("play test card");
    s.apply(Space::Forest, Detail::None)
        .expect("opponent work action");

    let legal = s.game.legal_anytime_actions(0);
    assert!(!legal.contains(&grant_build_room_action()));
}

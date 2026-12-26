// D051 アーチ道 (Archway) - per-card definition (Issue #3724).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D051 `card_text`, the
// authoritative source named by the Issue): the card is an action space
// usable by everyone; the player who uses it immediately gains 1 food;
// immediately before the returning-home phase, the person on this card may
// use an unoccupied action space. Cost 2 clay, prerequisite "no
// occupations", 4 printed points, eligible at 2-4 players (ledger row and
// data/bga-card-specs/D051.json).
//
// The shared deck space rides the declarative card-space machinery built for
// A039/B042 in Issue #3085 (`CardEffect::CardActionSpace` with
// `Space::Archway`, all-player access, no toll, fixed 1-food reward to the
// acting player). The pre-returning-home window is NOT part of that
// declaration: `crate::returning_home::archway_effects` schedules one
// decision for the person standing on Archway at the start of the
// returning-home boundary (after the end-of-work-phase dispatch, so a
// WorkPhaseEnd trigger such as D130 has already passed - BGA bug #196177,
// recorded in docs/rule-decisions.md), and
// `ReturningHomeOp::ArchwayMoveToUnoccupiedSpace` resolves the move to a
// truly unoccupied space (treat-as-unoccupied effects for the mover count,
// share-an-occupied-space effects do not; see the BGA wiki notes consulted
// for Issue #3724 and recorded in data/bga-card-specs/D051.json).
//
// Spec: data/bga-card-specs/D051.json; contract:
// data/bga-card-tests/D051.json.

use crate::card_action_space_ops::{CardSpaceEffect, SpaceAccess, SpaceAvailability};
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for D051 Archway.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D051".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 4,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(0),
            },
            CardEffect::CardActionSpace {
                space: Space::Archway,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: None,
                effect: CardSpaceEffect::FixedResources(vec![(Good::Food, 1)]),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_action_space_ops::{CardSpaceEffect, SpaceAccess, SpaceAvailability};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind,
        CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundCard, Space};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::is_archway_offer;

    const CARD: &str = "D051";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D051.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D051.json"
    ));

    fn game_with_d051_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "D051 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3724,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play_d051() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.into(),
            },
        }
    }

    fn plain(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn play_archway(game: &mut Game) {
        game.public.players[0].supply.clay = 2;
        game.apply(play_d051()).expect("play D051");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert_eq!(
            game.public.card_action_spaces.space_for_card(CARD),
            Some(Space::Archway)
        );
    }

    /// Seat 0 owns D051 and stands on Archway with its second person;
    /// seat 1 has one person left. The final ReedBank placement is the
    /// trigger that opens the pre-returning-home window.
    fn reach_archway_window(round: u8) -> Game {
        let mut game = game_with_d051_in_hand();
        game.public.round = round;
        // Keep the structural invariant `revealed.len() == round` that the
        // harvest tail validates (the game starts at round 1).
        game.public.revealed = RoundCard::ALL[..round as usize].to_vec();
        play_archway(&mut game);
        game.apply(plain(Space::Fishing)).unwrap();
        game.apply(plain(Space::Archway)).unwrap();
        assert_eq!(game.public.players[0].supply.food, 1);
        game
    }

    fn trigger_window(game: &mut Game) -> crate::pending::PendingDecision {
        match game.apply_with_decisions(plain(Space::ReedBank)) {
            Ok(Transition::Paused(pending)) => {
                assert!(is_archway_offer(&pending), "expected the D051 window");
                assert_eq!(pending.player, 0);
                pending.as_ref().clone()
            }
            other => panic!("expected the D051 window pause, got {other:?}"),
        }
    }

    fn accept_move(space: Space) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({
                "action": "accept",
                "space": space,
                "detail": Detail::None,
            }),
        }
    }

    fn decline_move() -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({ "action": "decline" }),
        }
    }

    #[test]
    fn d051_definition_matches_the_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2)]);
        assert_eq!(card.points, 4);
        assert!(card.use_limit.is_none());
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                CardEffect::CardActionSpace {
                    space: Space::Archway,
                    access: SpaceAccess::AllPlayers,
                    availability: SpaceAvailability::Always,
                    non_owner_toll: None,
                    effect: CardSpaceEffect::FixedResources(vec![(Good::Food, 1)]),
                },
            ]
        );
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|definition| definition.id == CARD)
                .count(),
            1
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "D051 must be dealt at {players} players"
            );
        }
    }

    #[test]
    fn d051_spec_and_contract_describe_the_shared_space_and_window() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D051 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["printed_points"], 4);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"].as_array().expect("two effects").len(), 2);
        assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
        assert_eq!(spec["effects"][1]["trigger"], "before_returning_home_phase");
        assert_eq!(spec["effects"][1]["optional"], true);
        // The window's known presentation limits stay recorded instead of
        // being papered over with a bga_checked claim (AGENTS.md section 3).
        assert_eq!(spec["review"]["status"], "needs_resolution");
        assert!(
            !spec["review"]["unresolved_fields"]
                .as_array()
                .expect("unresolved fields")
                .is_empty()
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D051 contract JSON");
        assert_eq!(contract["card_id"], CARD);
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            vec![
                "D051-cost-prereq",
                "D051-shared-space-gain-food",
                "D051-window-move-resolves-target-action",
                "D051-window-decline",
                "D051-window-occupied-target-rejected",
                "D051-window-headless-default-decline",
                "D051-window-harvest-round-ordering",
            ]
        );
        let spec_case_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec case ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(spec_case_ids, case_ids);
    }

    #[test]
    fn d051_cost_and_no_occupation_prerequisite_gate_play() {
        let set = card_set_for_game(2, true);
        let definition = set.definition(CARD).expect("D051 in the pool").clone();
        let mut player = Player::new(0, 0);
        assert!(can_play(&set, &definition, &player, 1, 0));
        let occupation = set
            .definitions
            .iter()
            .find(|card| card.kind == CardKind::Occupation)
            .expect("an occupation definition")
            .id
            .clone();
        player.played_cards.push(occupation);
        assert!(
            !can_play(&set, &definition, &player, 1, 0),
            "the printed prerequisite forbids playing with an occupation in front"
        );

        // Live path: without the 2 clay the play is rejected atomically.
        let mut game = game_with_d051_in_hand();
        game.public.players[0].supply.clay = 1;
        let before = game.clone();
        assert!(game.apply(play_d051()).is_err());
        assert_eq!(game.public, before.public);
    }

    #[test]
    fn d051_shared_space_gains_food_for_the_user_only() {
        let mut game = game_with_d051_in_hand();
        play_archway(&mut game);
        assert_eq!(game.public.active_player, 1);
        assert!(game.available_spaces().contains(&Space::Archway));
        let owner_food = game.public.players[0].supply.food;
        game.apply(plain(Space::Archway)).expect("non-owner use");
        assert_eq!(game.public.players[1].supply.food, 1);
        assert_eq!(
            game.public.players[0].supply.food, owner_food,
            "the card owner gains nothing when another player uses the space"
        );
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            Some(1)
        );
        game.validate().expect("valid Archway placement");

        // One person per copy per round: the second use is rejected with
        // the complete public state untouched.
        let before = game.clone();
        assert!(game.apply(plain(Space::Archway)).is_err());
        assert_eq!(game.public, before.public);
    }

    #[test]
    fn d051_window_move_resolves_the_target_action() {
        let mut game = reach_archway_window(1);
        let _pending = trigger_window(&mut game);
        assert_eq!(game.public.round, 1, "the window precedes returning home");
        let transition = game
            .resolve_pending_and_resume(accept_move(Space::DayLaborer))
            .expect("accept the Archway move");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.food, 3,
            "Archway food 1 plus the Day Laborer action food 2"
        );
        assert_eq!(game.public.round, 2, "the round completes after the window");
        game.validate().expect("valid state after the window move");
    }

    #[test]
    fn d051_window_decline_leaves_the_person_and_completes_the_round() {
        let mut game = reach_archway_window(1);
        let _pending = trigger_window(&mut game);
        let transition = game
            .resolve_pending_and_resume(decline_move())
            .expect("decline the Archway move");
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(
            game.public.players[0].supply.food, 1,
            "only the Archway use food was gained"
        );
        assert_eq!(game.public.round, 2);
    }

    #[test]
    fn d051_window_occupied_target_is_rejected_atomically() {
        let mut game = reach_archway_window(1);
        let _pending = trigger_window(&mut game);
        let before = game.clone();
        assert!(
            game.resolve_pending_and_resume(accept_move(Space::Fishing))
                .is_err(),
            "Fishing is occupied by seat 1"
        );
        assert_eq!(game.public, before.public);
        assert!(game.has_pending(), "the decision stays resolvable");
        // Declining after the refused answer still completes the round.
        game.resolve_pending_and_resume(decline_move())
            .expect("decline after the refused move");
        assert_eq!(game.public.round, 2);
    }

    #[test]
    fn d051_window_headless_default_declines() {
        let mut game = reach_archway_window(1);
        game.apply(plain(Space::ReedBank))
            .expect("headless apply declines the optional window");
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.public.round, 2);
    }

    #[test]
    fn d051_window_harvest_round_ordering() {
        // Round 4 is a harvest round: the window opens before returning
        // home (and therefore before the harvest feeding), then the round
        // finishes through the ordinary harvest tail.
        let mut game = reach_archway_window(4);
        let _pending = trigger_window(&mut game);
        assert_eq!(game.public.round, 4);
        game.resolve_pending_and_resume(accept_move(Space::DayLaborer))
            .expect("accept in a harvest round");
        assert!(!game.has_pending());
        assert_eq!(game.public.round, 5, "the harvest round completes");
    }

    #[test]
    fn d051_window_move_replays_and_round_trips() {
        let mut game = reach_archway_window(1);
        let _pending = trigger_window(&mut game);
        game.resolve_pending_and_resume(accept_move(Space::DayLaborer))
            .unwrap();
        game.apply(plain(Space::Forest)).unwrap();
        game.apply(plain(Space::ClayPit)).unwrap();

        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            game.log.card_set.card_set().clone(),
            game.log.initial_hands.clone(),
            Some(0),
            &game.log.events,
        )
        .expect("the recorded window resumes replay");
        assert_eq!(replay.state_hash(), game.state_hash());

        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.state_hash(), game.state_hash());
    }
}

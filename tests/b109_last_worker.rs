use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::Space;
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::{Config, Game};
use serde_json::json;

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn occupation(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    }
}

fn before_last_occupation(target: u8) -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec![], vec!["B109".to_string(), "A116".to_string()]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut defs = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !matches!(c.id.as_str(), "B109" | "A116"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 1 && kind == CardKind::Occupation {
                5
            } else {
                7
            };
            hand.extend(defs.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 22,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    g.apply(collect(Space::Forest)).unwrap();
    g.apply(occupation("B109")).unwrap();
    g.apply(collect(Space::ClayPit)).unwrap();
    g.apply(collect(Space::DayLaborer)).unwrap();
    while g.public.round < target {
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::ReedBank,
            Space::DayLaborer,
        ] {
            g.apply(collect(space)).unwrap();
        }
    }
    for space in [Space::ClayPit, Space::Forest, Space::ReedBank] {
        g.apply(collect(space)).unwrap();
    }
    assert_eq!(g.public.active_player, 1);
    assert_eq!(g.public.round, target);
    g
}

#[test]
fn b109_last_worker_can_accept_or_decline_before_round_end() {
    for round in [2, 4] {
        let original = before_last_occupation(round);
        let action = occupation("A116");
        let wood = original.public.players[1].supply.wood;
        let mut headless = original.clone();
        headless.apply(action.clone()).unwrap();

        let mut interactive = original;
        assert!(matches!(
            interactive.apply_with_decisions(action).unwrap(),
            Transition::Paused(_)
        ));
        assert_eq!(interactive.public.round, round);
        assert_eq!(interactive.public.players[1].supply.wood, wood);
        assert!(!interactive.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == "A116"));

        let paused = interactive.save_json().unwrap();
        assert_eq!(
            Game::load_json(&paused).unwrap().save_json().unwrap(),
            paused
        );

        for take in [false, true] {
            let mut resumed = Game::load_json(&paused).unwrap();
            let resolution = PendingResolution::Custom {
                payload: json!({"confirmed":take}),
            };
            assert!(matches!(
                resumed
                    .resolve_pending_and_resume(resolution.clone())
                    .unwrap(),
                Transition::Completed
            ));
            assert_eq!(resumed.public.round, round + 1);
            assert_eq!(
                resumed.public.players[1].supply.wood,
                wood - u32::from(take)
            );
            assert!(resumed.public.players[1]
                .played_cards
                .iter()
                .any(|id| id == "A116"));
            let saved = resumed.save_json().unwrap();
            assert!(resumed.resolve_pending_and_resume(resolution).is_err());
            assert_eq!(resumed.save_json().unwrap(), saved);
            assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
            if !take {
                let headless = Game::load_json(&headless.save_json().unwrap()).unwrap();
                assert_eq!(resumed.public, headless.public);
            }
        }
    }
}

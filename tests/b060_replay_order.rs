use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn before_fishing() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B060".to_owned(), "E118".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !matches!(c.id.as_str(), "B060" | "E118"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                deck.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 60,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B060".into(),
        },
    })
    .unwrap();
    for space in [Space::Forest, Space::GrainSeeds, Space::ReedBank] {
        game.apply(work(space)).unwrap();
    }
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E118".into(),
        },
    })
    .unwrap();
    game.apply(work(Space::Forest)).unwrap();
    assert_eq!(game.public.round, 2);
    game
}

#[test]
fn brew_water_headless_decline_replays_when_fishing_has_a_second_effect() {
    let start = before_fishing();
    let mut interactive = start.clone();
    let Transition::Paused(offer) = interactive
        .apply_with_decisions(work(Space::Fishing))
        .unwrap()
    else {
        panic!("the human must still choose the order of both real effects");
    };
    assert!(
        matches!(offer.kind, PendingKind::ChooseTriggerOrder { ref triggers, .. }
        if triggers.iter().map(|t| t.0.as_str()).collect::<Vec<_>>() == ["B060", "E118"])
    );

    assert!(interactive.log.events.last().unwrap().payload["Work"]
        .get("headless_b060_fishing")
        .is_none());
    let asking = interactive.save_json().unwrap();
    assert_eq!(
        Game::load_json(&asking).unwrap().save_json().unwrap(),
        asking
    );

    let mut headless = start;
    headless.apply(work(Space::Fishing)).unwrap();
    assert!(!headless.has_pending());
    assert_eq!(headless.public.players[0].supply.grain, 1);
    assert_eq!(headless.public.players[0].supply.wood, 1);
    assert!(headless.delayed_well.is_empty());
    let len = headless.log.events.len();
    assert_eq!(
        headless.log.events[len - 2].payload["Work"]["headless_b060_fishing"],
        true
    );
    let saved = headless.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    let rebuilt = Game::replay_with_setup_and_start_player(
        headless.config.clone(),
        (*headless.card_set).clone(),
        headless.log.initial_hands.clone(),
        headless.log.initial_start_player_override,
        &headless.log.events,
    )
    .unwrap();
    assert_eq!(rebuilt.save_json().unwrap(), saved);
    let mut bad: serde_json::Value = serde_json::from_str(&saved).unwrap();
    let [_, decline] = &mut bad["log"]["events"].as_array_mut().unwrap()[len - 2..] else {
        unreachable!()
    };
    decline["payload"]["PendingResolution"]["resolution"]["payload"]["confirmed"] = true.into();
    assert!(
        matches!(Game::load_json(&bad.to_string()), Err(error) if error.contains("recorded B060 decline is required"))
    );
}

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn lessons(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.into(),
        },
    }
}

fn before_placement(companion: &str) -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["D092".into(), companion.into()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D092" && card.id != companion);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                5
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 22,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let build = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    };
    for [first, second] in [
        [work(Space::Forest), work(Space::ReedBank)],
        [work(Space::Forest), work(Space::ReedBank)],
        [build, lessons("D092")],
        [lessons(companion), work(Space::ReedBank)],
    ] {
        game.apply(first).unwrap();
        game.apply(work(Space::ClayPit)).unwrap();
        game.apply(second).unwrap();
        game.apply(work(Space::DayLaborer)).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (5, 0));
    game
}

fn assert_replays(space: Space, companion: &str, bonus: agricola_re_ai::model::Good) {
    let start = before_placement(companion);
    let mut human = start.clone();
    let Transition::Paused(order) = human.apply_with_decisions(work(space)).unwrap() else {
        panic!("both real effects must offer the player a trigger order");
    };
    let PendingKind::ChooseTriggerOrder { ref triggers, .. } = order.kind else {
        panic!("expected order, got {:?}", order.kind);
    };
    assert_eq!(triggers.len(), 2);
    assert!(triggers.iter().any(|trigger| trigger.0 == "D092"));
    assert!(triggers.iter().any(|trigger| trigger.0 == companion));
    assert!(human.log.events.last().unwrap().payload["Work"]
        .get("headless_post_work")
        .is_none());
    let saved = human.save_json().unwrap();
    let mut human = Game::load_json(&saved).unwrap();
    assert_eq!(human.save_json().unwrap(), saved);
    let Transition::Paused(decision) = human
        .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .unwrap()
    else {
        panic!("choosing the order must not silently decline growth");
    };
    assert!(
        matches!(&decision.kind, PendingKind::Custom { source_card, .. } if source_card == "D092")
    );
    human
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true}),
        })
        .unwrap();
    let saved = human.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    assert_eq!(human.public.players[0].family, 3);

    let mut batch = start;
    batch.apply(work(space)).unwrap();
    assert!(!batch.has_pending());
    assert_eq!(batch.public.players[0].family, 2);
    assert_eq!(
        batch.public.players[0].supply.get(bonus),
        human.public.players[0].supply.get(bonus)
    );
    let len = batch.log.events.len();
    let saved = batch.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    assert_eq!(
        batch.log.events[len - 2].payload["Work"]["headless_post_work"],
        true
    );
    let mut bad: serde_json::Value = serde_json::from_str(&saved).unwrap();
    bad["log"]["events"][len - 1]["payload"]["PendingResolution"]["resolution"]["payload"]
        ["confirmed"] = true.into();
    assert!(matches!(Game::load_json(&bad.to_string()), Err(error)
        if error.contains("recorded default post-work resolution is required")));
}

#[test]
fn automatic_fishing_and_human_trigger_order_round_trip_separately() {
    assert_replays(Space::Fishing, "A103", agricola_re_ai::model::Good::Reed);
}

#[test]
fn automatic_forest_and_human_trigger_order_round_trip_separately() {
    assert_replays(Space::Forest, "A116", agricola_re_ai::model::Good::Wood);
}

#[test]
fn a_single_post_work_choice_retains_identical_human_and_automatic_logs() {
    let mut human = before_placement("A116");
    let mut batch = human.clone();
    let Transition::Paused(decision) = human.apply_with_decisions(work(Space::Fishing)).unwrap()
    else {
        panic!("D092 must still pause on its own");
    };
    assert!(
        matches!(&decision.kind, PendingKind::Custom { source_card, .. } if source_card == "D092")
    );
    human
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .unwrap();
    batch.apply(work(Space::Fishing)).unwrap();
    assert_eq!(batch.save_json().unwrap(), human.save_json().unwrap());
}

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::Transition;

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn rod_collection_scoring_does_not_pause_normal_work_or_use_its_budget() {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["E038".to_string()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E038");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 38,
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
            card_id: "E038".into(),
        },
    })
    .unwrap();
    game.apply(take(Space::Forest)).unwrap();

    let mut unrelated = game.clone();
    assert!(matches!(
        unrelated
            .apply_with_decisions(take(Space::ClayPit))
            .unwrap(),
        Transition::Completed
    ));
    assert!(!unrelated.public.card_uses.contains_key("E038:WorkerPlaced"));
    assert!(unrelated
        .public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get("E038"))
        .is_none());

    let mut headless = game.clone();
    assert!(matches!(
        game.apply_with_decisions(take(Space::Fishing)).unwrap(),
        Transition::Completed
    ));
    headless.apply(take(Space::Fishing)).unwrap();
    assert_eq!(game.public.card_uses.get("E038:WorkerPlaced"), Some(&1));
    assert_eq!(game.public.card_accumulations[&0]["E038"][&Good::Wood], 2);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(game.save_json().unwrap(), headless.save_json().unwrap());
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

use super::*;

#[test]
fn d062_real_web_feeding_preserves_linked_amounts_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail }).unwrap();
    }

    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D062");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 62,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D062".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::GrainSeeds, Space::Forest, Space::DayLaborer] {
        work(&mut game, space, Detail::None);
    }
    assert_eq!(game.public.players[0].supply.grain, 4);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D062"));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");

    let before = session.view();
    assert!(session
        .harvest(&json!({
            "feeding": FeedingPlan {
                d062_grain: 1,
                ..Default::default()
            }
        }))
        .is_err());
    assert_eq!(session.view(), before);

    let mut results = Vec::new();
    for amount in [0, 2, 3, 4] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({
                "feeding": FeedingPlan {
                    d062_grain: amount,
                    ..Default::default()
                }
            }))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &branch.pending else {
            panic!("actual ordinary manual breeding");
        };
        let preview = action.preview(&branch.game, Some(feeding)).unwrap();
        let owner = &preview.players[0];
        let expected = owner.supply.clone();
        assert_eq!(expected.grain, 4 - amount);
        let breeding = BreedingPlan::simple(owner);
        branch.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(branch.game.public.round, 5);
        let actual = &branch.game.public.players[0].supply;
        assert_eq!(actual.grain, expected.grain);
        assert_eq!(actual.food, expected.food);
        results.push((actual.grain, actual.food));
        let saved = branch.export_save().unwrap();
        let mut restored = Session::new(branch.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
    assert_eq!(results[1], (2, results[0].1 + 3));
    assert_eq!(results[2], (1, results[0].1 + 6));
    assert_eq!(results[3], (0, results[0].1 + 9));
}

use super::*;

#[test]
fn c059_c109_real_web_feeding_preserves_each_owner_exchange_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail }).unwrap();
    }

    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| card.id != "C059" && card.id != "C109");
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
            seed: 109,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C109".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    assert_eq!(game.public.players[0].supply.stone, 2);
    for round in 3..=8 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::DayLaborer,
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
        ] {
            work(&mut game, space, Detail::None);
        }
    }
    assert_eq!(game.public.round, 9);
    for space in [
        Space::VegetableSeeds,
        Space::Forest,
        Space::DayLaborer,
        Space::ClayPit,
    ] {
        work(&mut game, space, Detail::None);
    }
    for (space, detail) in [
        (Space::VegetableSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C059".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    assert_eq!(game.public.round, 11);
    for space in [Space::VegetableSeeds, Space::Forest, Space::DayLaborer] {
        work(&mut game, space, Detail::None);
    }
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "C059"));
    assert!(owner.played_cards.iter().any(|id| id == "C109"));
    assert_eq!(owner.supply.stone, 0);
    assert_eq!(owner.supply.vegetable, 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");

    let mut results = Vec::new();
    for (c059_cook, c109_cook) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({
                "feeding": FeedingPlan {
                    c059_cook,
                    c109_cook,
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
        let spent = u32::from(c059_cook) + u32::from(c109_cook);
        assert_eq!(expected.vegetable, 2 - spent);
        let breeding = BreedingPlan::simple(owner);
        branch.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(branch.game.public.round, 12);
        let actual = &branch.game.public.players[0].supply;
        assert_eq!(actual.vegetable, expected.vegetable);
        assert_eq!(actual.food, expected.food);
        results.push((actual.vegetable, actual.food));
        let saved = branch.export_save().unwrap();
        let mut restored = Session::new(branch.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
    assert_eq!(results[1], (1, results[0].1 + 5));
    assert_eq!(results[2], (1, results[0].1 + 5));
    assert_eq!(results[3], (0, results[0].1 + 10));
}

use super::*;

#[test]
fn a061_real_web_after_fields_choice_requires_baking_improvement_and_replays() {
    use crate::cards::{card_set_for_game, CardKind};

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail }).unwrap();
    }

    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "A061");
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
            seed: 61,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A061".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        work(&mut game, space, detail);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.clay, 2);
    let before_purchase = web_feeding_hints(&game.public.players[0], &game.card_set);
    assert!(before_purchase["a061_bake_available"].is_null());
    work(
        &mut game,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);

    let owner = &game.public.players[0];
    assert!(owner.improvements.contains(&Improvement::Fireplace2));
    let mut no_grain = owner.clone();
    no_grain.supply.set(Good::Grain, 0);
    assert!(web_feeding_hints(&no_grain, &game.card_set)["a061_bake_available"].is_null());
    let mut skipped = owner.clone();
    skipped.c108_next_harvest_skip.armed = true;
    assert!(web_feeding_hints(&skipped, &game.card_set)["a061_bake_available"].is_null());

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    assert_eq!(session.view()["feeding_hints"]["a061_bake_available"], true);

    let mut results = Vec::new();
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({
                "feeding": FeedingPlan {
                    a061_bake: accept,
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
        assert_eq!(expected.grain, 2 - u32::from(accept));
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
    assert_eq!(results[0].0, 2);
    assert_eq!(results[1], (1, results[0].1 + 2));
}

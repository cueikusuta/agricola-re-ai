use super::*;

#[test]
fn c070_real_virtual_field_harvest_choice_is_source_bound_and_replayed() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::card_field_sow_cell;

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail }).unwrap();
    }

    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| !["D108", "C109", "D112", "C070"].contains(&card.id.as_str()));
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
            seed: 70,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (round, occupation) in ["D108", "C109", "D112"].into_iter().enumerate() {
        assert_eq!(game.public.round, (round + 1) as u8);
        work(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: occupation.into(),
            },
        );
        work(&mut game, Space::Forest, Detail::None);
        if occupation == "D112" {
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "C070".into(),
                },
            );
        } else {
            work(
                &mut game,
                if round == 0 {
                    Space::DayLaborer
                } else {
                    Space::Fishing
                },
                Detail::None,
            );
        }
        work(&mut game, Space::ClayPit, Detail::None);
    }
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C070"));
    let index = game.public.players[0]
        .card_fields
        .iter()
        .position(|field| field.spec.card_id == "C070")
        .unwrap();
    assert!(game.public.players[0].card_fields[index].slots[0].is_none());
    for round in 4..=8 {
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
    work(&mut game, Space::VegetableSeeds, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    work(
        &mut game,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: card_field_sow_cell(index, 0),
                crop: crate::model::Crop::Vegetable,
                extra: false,
            }],
            bake: 0,
        },
    );
    assert_eq!(
        game.public.players[0].card_fields[index].slots[0]
            .as_ref()
            .unwrap()
            .remaining,
        2
    );
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    assert_eq!(
        session.view()["feeding_hints"]["c070_harvested_vegetables"],
        1
    );

    let mut results = Vec::new();
    for count in [0, 1, 2] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({
                "feeding": FeedingPlan {
                    c070_cook: count,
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
        assert_eq!(expected.vegetable, u32::from(count == 0));
        let breeding = BreedingPlan::simple(owner);
        branch.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(branch.game.public.round, 10);
        let actual = &branch.game.public.players[0];
        assert_eq!(actual.supply.vegetable, expected.vegetable);
        assert_eq!(actual.supply.food, expected.food);
        assert_eq!(
            actual.card_fields[index].slots[0]
                .as_ref()
                .unwrap()
                .remaining,
            1
        );
        results.push((actual.supply.vegetable, actual.supply.food));
        let saved = branch.export_save().unwrap();
        let mut restored = Session::new(branch.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
    assert_eq!(results[1], (0, results[0].1 + 4));
    assert_eq!(results[1], results[2]);
}

use super::*;

#[test]
fn a059_real_web_field_receipt_optional_and_mandatory_match_actual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply(Action { space, detail }).unwrap();
    }

    fn real_session(mandatory: bool) -> Session {
        let mut set = card_set_for_game(2, true);
        set.definitions.sort_by_key(|card| card.id != "A059");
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
                seed: 59,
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
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A059".into(),
                },
            ),
            (Space::Fishing, Detail::None),
        ] {
            work(&mut game, space, detail);
        }
        let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        for (space, detail) in [
            (Space::Farmland, Detail::Plow { cell: field }),
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ClayPit, Detail::None),
        ] {
            work(&mut game, space, detail);
        }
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
        for (space, detail) in [
            (Space::VegetableSeeds, Detail::None),
            (Space::Forest, Detail::None),
            (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: field,
                        crop: crate::model::Crop::Vegetable,
                        extra: false,
                    }],
                    bake: 0,
                },
            ),
            (Space::ClayPit, Detail::None),
        ] {
            work(&mut game, space, detail);
        }
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        for space in [
            if mandatory {
                Space::VegetableSeeds
            } else {
                Space::DayLaborer
            },
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
        ] {
            work(&mut game, space, Detail::None);
        }
        assert_eq!(game.public.round, 11);
        for space in [Space::VegetableSeeds, Space::Forest, Space::DayLaborer] {
            work(&mut game, space, Detail::None);
        }
        assert_eq!(
            game.public.players[0].supply.vegetable,
            if mandatory { 3 } else { 2 }
        );
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;
        assert!(session.try_cpu_candidate(&Action {
            space: Space::ClayPit,
            detail: Detail::None,
        }));
        session
    }

    let optional = real_session(false);
    let mandatory = real_session(true);
    let optional_hints = optional.view()["feeding_hints"].clone();
    assert_eq!(optional_hints["a059_exchange_optional"], true);
    assert!(optional_hints["a059_exchange_mandatory"].is_null());
    let mandatory_hints = mandatory.view()["feeding_hints"].clone();
    assert_eq!(mandatory_hints["a059_exchange_mandatory"], true);
    assert!(mandatory_hints["a059_exchange_optional"].is_null());

    let mut results = Vec::new();
    for (session, is_mandatory) in [(&optional, false), (&mandatory, true)] {
        for accept in [false, true] {
            let mut branch = (*session).clone();
            branch
                .harvest(&json!({
                    "feeding": FeedingPlan {
                        a059_exchange: accept,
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
            assert_eq!(
                expected.vegetable,
                if is_mandatory || !accept { 3 } else { 2 }
            );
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
    }
    assert_eq!(results[1], (2, results[0].1 + 6));
    assert_eq!(results[2], results[3]);
}

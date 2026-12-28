use super::*;

#[test]
fn e144_web_retains_human_choice_after_cpu_e122_with_and_without_harvest() {
    use crate::cards::{card_set_for_game, CardKind};

    for harvesting in [false, true] {
        let set = card_set_for_game(3, true);
        let mut occupations = set.definitions.iter().filter(|card| {
            card.kind == CardKind::Occupation && !matches!(card.id.as_str(), "E122" | "E144")
        });
        let mut minors = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B053");
        let mut hands = vec![vec!["E144".to_owned()], vec!["E122".to_owned()], Vec::new()];
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                occupations
                    .by_ref()
                    .take(7 - hand.len())
                    .map(|card| card.id.clone()),
            );
            if seat == 1 {
                hand.push("B053".to_owned());
            }
            hand.extend(
                minors
                    .by_ref()
                    .take(14 - hand.len())
                    .map(|card| card.id.clone()),
            );
        }
        let config = Config {
            seed: 2465,
            players: 3,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
        let none = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let use_space = |space| Action {
            space,
            ..none.clone()
        };
        let occupation = |space, card_id: &str| Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        };
        for action in [
            occupation(Space::Lessons, "E144"),
            occupation(Space::ExtraLessons, "E122"),
            use_space(Space::ClayPit),
            use_space(Space::DayLaborer),
            use_space(Space::GrainSeeds),
            use_space(Space::Forest),
            use_space(Space::ReedBank),
        ] {
            game.apply(action).unwrap();
        }
        if harvesting {
            for space in [
                Space::GrainSeeds,
                Space::MeetingPlace, // Seat 2 becomes start player; seat 1 goes last.
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
            ] {
                game.apply(use_space(space)).unwrap();
            }
            for round in 3..=4 {
                assert_eq!(game.public.round, round);
                let actions = [
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::GrainSeeds,
                    Space::Fishing,
                    Space::Forest,
                    Space::DayLaborer,
                ];
                for space in actions.into_iter().take(if round == 4 { 5 } else { 6 }) {
                    game.apply(use_space(space)).unwrap();
                }
            }
        }
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.will_harvest_after_work(), harvesting);
        // CPU selectability and replay are separate: feed this legal
        // candidate through the exact route used by the ordinary Web CPU.
        let mut session = Session::new(config).unwrap();
        session.game = game;
        let initial_stone = session.game.public.players[0].supply.stone;
        let before_reed = session.game.public.players[0].supply.reed;
        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B053".to_owned(),
            },
        };
        assert!(
            session.try_cpu_candidate(&action),
            "ordinary CPU path: harvesting={harvesting}, queue result={:?}",
            session.clone().queue_or_apply(action),
        );
        let offered = session.view();
        assert_eq!(offered["decision"]["type"], "wares_salesman");
        assert!(offered["harvest"].is_null());
        let id = offered["decision"]["decision_id"].as_u64().unwrap();
        if !harvesting {
            let saved = session.export_save().unwrap();
            let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
            assert!(
                loaded.pending().is_some_and(
                    |offer| offer.player == 0 && offer.wares_salesman_options().is_some()
                )
            );
        }
        session
            .resolve_decision(&json!({ "decision_id": id, "wares_salesman_option": 1 }))
            .unwrap();
        if harvesting {
            assert_eq!(session.view()["harvest"]["phase"], "feeding");
            session
                .harvest(&json!({ "feeding": FeedingPlan::default() }))
                .unwrap();
            assert_eq!(session.view()["harvest"]["phase"], "breeding");
            let breeding = BreedingPlan::simple(&session.game.public.players[0]);
            session.harvest(&json!({ "breeding": breeding })).unwrap();
            assert_eq!(session.game.public.round, 5);
        }
        let saved = session.export_save().unwrap();
        let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(loaded.public.players[0].supply.stone, initial_stone + 1);
        assert_eq!(loaded.public.players[0].supply.reed, before_reed + 1);
    }
}

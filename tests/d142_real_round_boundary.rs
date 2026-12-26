//! Genuine D142 play, last-rival harvest preview and canonical replay.
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::Space;

#[test]
fn d142_actual_occupation_final_worker_preview_and_replay() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    use agricola_re_ai::engine::Action;
    use agricola_re_ai::model::{Config, Game};

    let set = card_set_for_game(3, true);
    let mut hands = vec![vec!["D142".to_owned()], Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D142");
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 142,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let action = |space| Action {
        space,
        detail: Detail::None,
    };
    // R1: genuine owner learns the occupation. The rival occupies Clay Pit
    // and the owner occupies Reed Bank, so no end-of-work vegetable.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D142".into(),
        },
    })
    .unwrap();
    for space in [
        Space::ClayPit,
        Space::Forest,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
    ] {
        game.apply(action(space)).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D142"));
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    // R2/R3: one owner-occupied space and the other unoccupied.
    for round in 2..=3 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::Fishing,
            Space::DayLaborer,
            Space::Hollow,
            Space::GrainSeeds,
        ] {
            game.apply(action(space)).unwrap();
        }
        assert_eq!(game.public.players[0].supply.vegetable, u32::from(round - 1));
    }

    // R4: the final RIVAL worker decides whether the other space remains
    // empty. Both ordinary preview and actual work must use that placement.
    for space in [
        Space::ClayPit,
        Space::Forest,
        Space::Fishing,
        Space::DayLaborer,
        Space::Hollow,
    ] {
        game.apply(action(space)).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 2);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.food >= 4);
    let before = game.save_json().unwrap();
    for (last, gain) in [(Space::GrainSeeds, 1), (Space::ReedBank, 0)] {
        let projected = game.preview_harvest(&action(last), None).unwrap();
        assert_eq!(projected.players[0].supply.vegetable, 2 + gain);
        assert_eq!(game.save_json().unwrap(), before);
        let mut branch = game.clone();
        branch.apply(action(last)).unwrap();
        assert_eq!(branch.public.round, 5);
        assert_eq!(branch.public.players[0].supply.vegetable, 2 + gain);
        let loaded = Game::load_json(&branch.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, branch.public);
    }
}

use super::*;

#[test]
fn timeout_recovery_starts_a_new_clock_after_e003_reuses_the_placement_count() {
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::game_clock::{ClockMode, GameClock, TimeoutPolicy};

    fn place(game: &mut Game, space: Space) {
        let detail = SimpleDetails
            .produce(&game.observation(game.public.active_player).unwrap(), space)
            .unwrap()
            .detail;
        game.apply(Action { space, detail }).unwrap();
    }

    let flail = crate::cards::verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E003")
        .expect("printed E003 definition");
    let mut definitions = vec![flail];
    let mut hands = vec![vec!["E003".to_owned()], vec![]];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for (kind, count) in [
            (CardKind::Occupation, 7),
            (CardKind::MinorImprovement, if seat == 0 { 6 } else { 7 }),
        ] {
            for index in 0..count {
                let id = format!("CLOCK_E003_{seat}_{kind:?}_{index}");
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    let config = Config {
        players: 2,
        seed: 44,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    for space in [
        Space::Farmland,
        Space::Forest,
        Space::GrainSeeds,
        Space::ClayPit,
    ] {
        place(&mut game, space);
    }
    while !game.available_spaces().contains(&Space::GrainUtilization) {
        assert!(
            game.public.round < 4,
            "first-stage Grain Utilization must open"
        );
        for space in [
            Space::DayLaborer,
            Space::Forest,
            Space::ReedBank,
            Space::ClayPit,
        ] {
            place(&mut game, space);
        }
    }
    place(&mut game, Space::GrainUtilization);
    place(&mut game, Space::Forest);
    assert_eq!(game.public.active_player, 0);
    let round = game.public.round;
    let placed = game.public.workers_placed[0];
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session.clock = GameClock::new(
        2,
        ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: None,
        },
        TimeoutPolicy::ProvisionalAutoLegalMove,
        0,
    )
    .unwrap();
    session.settle_match_clock_at(1_000).unwrap();
    let expired_work = session.expired_work_charge_id();
    let request = json!({
        "space": Space::MeetingPlace,
        "detail": {"PlayMinor":{"card_id":"E003"}},
        "work_revision": session.timed_work_revision().unwrap(),
    });
    session
        .play_with_match_clock_using(&request, 62_000, |_| Err("provisional failure".into()))
        .unwrap();
    assert_eq!(session.game.public.round, round);
    assert_eq!(session.game.public.workers_placed[0], placed);
    assert!(!session.game.public.used_by_player[0].contains(&Space::GrainUtilization));
    assert!(session.human_turn());
    assert_eq!(session.clock.players[0].timeouts, 1);
    assert_eq!(session.clock.events.len(), 1);
    assert_eq!(
        session.clock.events[0].client_turn_id.as_deref(),
        Some(expired_work.as_str())
    );
    assert_ne!(session.expired_work_charge_id(), expired_work);
    assert_eq!(session.clock.active_player, Some(0));
    assert_eq!(
        session
            .play_with_match_clock_using(&request, 62_000, |_| Ok(()))
            .unwrap_err(),
        STALE_TIMED_WORK
    );
}

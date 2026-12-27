use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use serde_json::json;

#[test]
fn e148_reserved_day_laborer_still_triggers_after_real_c138_actor_choice() {
    let set = card_set_for_game(4, true);
    assert!(set.definition("E148").is_some());
    assert!(set.definition("C138").is_some());
    let mut hands = vec![vec!["E148".to_owned()], vec!["C138".to_owned()], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !["E148", "C138"].contains(&card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if kind == CardKind::Occupation && seat < 2 { 6 } else { 7 };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config { players: 4, seed: 148, additional_action_space_enabled: false },
        set,
        hands,
        0,
    ).unwrap();
    let action = |space, detail| Action { space, detail };
    let step = game.apply_with_decisions(action(
        Space::Lessons,
        Detail::PlayOccupation { card_id: "E148".into() },
    )).unwrap();
    let Transition::Paused(reserve) = step else { panic!("E148 actual reservation") };
    assert_eq!(reserve.player, 0);
    assert!(matches!(&reserve.kind, PendingKind::ReserveStablesOnActionSpaces { candidate_spaces, .. }
        if candidate_spaces.contains(&Space::DayLaborer)));
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
            spaces: vec![Space::DayLaborer],
        }).unwrap(),
        Transition::Completed
    ));
    assert!(game.public.players[0].e148_reserved_spaces.contains(&Space::DayLaborer));
    assert_eq!(game.public.players[0].available_stables(), 3);

    game.apply(action(Space::ExtraLessons, Detail::PlayOccupation { card_id: "C138".into() })).unwrap();
    game.apply(action(Space::Forest, Detail::None)).unwrap();
    game.apply(action(Space::ClayPit, Detail::None)).unwrap();
    game.apply(action(Space::Fishing, Detail::None)).unwrap();
    assert_eq!(game.public.active_player, 1);
    let before = game.clone();
    let labor = action(Space::DayLaborer, Detail::None);
    let step = game.apply_with_decisions(labor.clone()).unwrap();
    let Transition::Paused(choice) = step else { panic!("C138 actual choice") };
    assert_eq!(choice.player, 1);
    assert!(matches!(&choice.kind, PendingKind::Custom { source_card, .. } if source_card == "C138"));
    assert!(game.public.players[0].e148_reserved_spaces.contains(&Space::DayLaborer));

    let step = game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"choice":"grain"}),
    }).unwrap();
    let Transition::Paused(stable) = step else { panic!("E148 must follow the actor's choice") };
    assert_eq!(stable.player, 0);
    let PendingKind::PlaceTriggeredReservedStable { source_card, trigger_space, valid_sites } = &stable.kind
    else { panic!("E148 actual placement") };
    assert_eq!(source_card, "E148");
    assert_eq!(*trigger_space, Space::DayLaborer);
    assert!(!game.public.players[0].e148_reserved_spaces.contains(&Space::DayLaborer));
    assert_eq!(game.public.players[0].available_stables(), 4);
    let site_index = valid_sites.iter().position(|&site| site == 1).unwrap();
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::PlaceTriggeredReservedStable { site_index }).unwrap(),
        Transition::Completed
    ));
    assert!(game.public.players[0].farm[1].stable);
    assert_eq!(game.public.players[0].available_stables(), 3);
    assert_eq!(game.public.players[1].supply.grain, before.public.players[1].supply.grain + 1);
    assert_eq!(game.public.workers_placed[1], 2);
    assert_eq!(game.public.active_player, 2);
    game.validate().unwrap();
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(), (*game.card_set).clone(), game.log.initial_hands.clone(),
        game.log.initial_start_player_override, &game.log.events,
    ).unwrap();
    assert_eq!(replay.public, game.public);

    // The same true placement must also consume one reservation through the
    // established headless C138 and E148 defaults, not lose the stable.
    let mut automatic = before;
    automatic.apply(labor).unwrap();
    assert!(!automatic.public.players[0].e148_reserved_spaces.contains(&Space::DayLaborer));
    assert_eq!(automatic.public.players[0].farm.iter().filter(|cell| cell.stable).count(), 1);
    assert_eq!(automatic.public.workers_placed[1], 2);
    automatic.validate().unwrap();
}

use super::*;

#[test]
fn c092_web_payment_and_decline_both_leave_feeding_to_the_player() {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 2,
        seed: 92,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["C092".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C092")
            .map(|card| card.id.clone());
        let reserved = usize::from(kind == CardKind::Occupation);
        hands[0].extend(pool.by_ref().take(7 - reserved));
        hands[1].extend(pool.take(7));
    }
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 1).unwrap();
    let mut work = |space, detail| game.apply(Action { space, detail }).unwrap();
    // Seat 1 starts each round, leaving the final placement to the human.
    work(Space::ClayPit, Detail::None);
    work(
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C092".into(),
        },
    );
    work(Space::GrainSeeds, Detail::None);
    work(Space::DayLaborer, Detail::None);
    // R2: collect the accumulated wood and reed for a third room.
    work(Space::ClayPit, Detail::None);
    work(Space::Forest, Detail::None);
    work(Space::GrainSeeds, Detail::None);
    work(Space::ReedBank, Detail::None);
    // R3: build before the first harvest.
    work(Space::ClayPit, Detail::None);
    work(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );
    work(Space::GrainSeeds, Detail::None);
    work(Space::DayLaborer, Detail::None);
    // R4: leave enough food to pay and feed without begging.
    work(Space::ClayPit, Detail::None);
    work(Space::Fishing, Detail::None);
    work(Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].rooms(), 3);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "returning_home_decision");
    assert_eq!(offer["source_card"], "C092");
    assert_eq!(offer["op"]["op"], "optional_payment");
    let food = session.game.public.players[0].supply.food;
    assert!(food >= 8);
    let saved = session.export_save().unwrap();
    for accept in [false, true] {
        let mut branch = Session::new(config.clone()).unwrap();
        branch.import_save(&saved).unwrap();
        assert_eq!(branch.view()["decision"], offer);
        branch
            .resolve_decision(&json!({
                "decision_id": offer["decision_id"],
                "returning_home_response": accept,
            }))
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.food, food - 3 * u32::from(accept));
        assert_eq!(owner.family, 2 + u8::from(accept));
        assert_eq!(owner.newborns, u8::from(accept));
        branch
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let breeding = BreedingPlan::simple(&branch.game.public.players[0]);
        branch.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(branch.game.public.round, 5);
        let remaining = branch.game.public.players[0].supply.food;
        assert_eq!(remaining, food - if accept { 8 } else { 4 });
    }
}

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn action(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn filler(game: &Game) -> Space {
    [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .find(|space| game.legal_spaces().contains(space))
    .expect("a simple legal space is available")
}

#[test]
fn e028_real_card_reserves_three_rounds_ahead_and_grants_an_occupation() {
    let set = card_set_for_game(2, true);
    let e028 = set
        .definition("E028")
        .expect("E028 is part of the implemented card catalog");
    assert_eq!(e028.kind, CardKind::MinorImprovement);
    let e028 = e028.clone();

    // Seed a normal 7+7 hand while guaranteeing E028 and a cost-free
    // occupation for the later reservation choice. A101 料理器具商 (Cookery
    // Outfitter) only scores at game end, so its free play must neither pay
    // the Lessons food surcharge nor touch any resource.
    let occupation = set
        .definition("A101")
        .expect("A101 is an implemented cost-free occupation");
    assert_eq!(occupation.kind, CardKind::Occupation);
    assert!(occupation.cost.is_empty());
    let occupation = occupation.id.clone();
    let mut hands = vec![Vec::new(); 2];
    hands[0].push(occupation.clone());
    hands[0].push("E028".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut remaining = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != occupation && card.id != "E028");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let already = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(
                remaining
                    .by_ref()
                    .take(7 - already)
                    .map(|card| card.id.clone()),
            );
            assert_eq!(
                hand.iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count(),
                7,
                "seat {seat} has a complete hand"
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();

    // Pay for E028 normally in round 1 after collecting wood.
    game.apply(action(Space::Forest)).unwrap();
    game.apply(action(Space::DayLaborer)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E028".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [4]
    );
    assert_eq!(game.public.players[0].supply.wood, 2);

    // Finish round 1, then let the ordinary engine advance through R3.
    while game.public.round < 4 {
        let space = filler(&game);
        game.apply_with_decisions(action(space))
            .unwrap_or_else(|error| panic!("round {}: {error}", game.public.round));
    }
    let pending = game.pending().expect("the R4 E028 reservation is offered");
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        panic!("expected the E028 round-space decision: {pending:?}");
    };
    assert_eq!(*round, 4);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "E028");
    assert_eq!(entries[0].payload, RoundSpacePayload::Marker);
    assert_eq!(
        entries[0].action,
        Some(RoundSpaceAction::ChooseAction {
            options: vec![agricola_re_ai::model::RoundSpaceGrantedAction::FreeOccupation],
        })
    );

    let food_before = game.public.players[0].supply.food;
    let wood_before = game.public.players[0].supply.wood;
    let Transition::Completed = game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayOccupation {
                card_id: occupation.clone(),
            }),
        })
        .unwrap()
    else {
        panic!("the selected occupation has no nested decisions");
    };
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == &occupation));
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert_eq!(game.public.players[0].supply.wood, wood_before);
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&4));
    assert_eq!(e028.cost, vec![(agricola_re_ai::model::Good::Wood, 1)]);
}

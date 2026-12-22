use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};

fn fixture() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["A016".into()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut choices = set
            .definitions
            .iter()
            .filter(|def| def.kind == kind && !matches!(def.id.as_str(), "A016" | "A126" | "B094"));
        hands[0].extend(
            choices
                .by_ref()
                .take(if kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                })
                .map(|def| def.id.clone()),
        );
        hands[1].extend(choices.take(7).map(|def| def.id.clone()));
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
    // Inject the occupation and reveal order to isolate the payment boundary.
    assert!(game.card_set.definition("A126").is_some());
    game.public.players[0].played_cards.push("A126".into());
    game
}

#[test]
fn round_one_wood_is_available_to_the_human_and_cpu_without_double_counting_stock_protector() {
    for stock_protector in [false, true] {
        let mut game = fixture();
        game.public.revealed = vec![RoundCard::Fencing];
        if stock_protector {
            assert!(game.card_set.definition("B094").is_some());
            game.public.players[0].played_cards.push("B094".into());
        }
        let original_wood = if stock_protector { 1 } else { 3 };
        game.public.players[0].supply.wood = original_wood;
        let mut control = game.clone();
        control.public.players[0]
            .played_cards
            .retain(|id| id != "A126");
        assert!(!control.legal_spaces().contains(&Space::Fencing));
        assert_eq!(control.fence_hints().available_wood, 3);
        assert!(control.fence_hints().proposals.is_empty());
        assert!(SimpleDetails
            .produce(&control.observation(0).unwrap(), Space::Fencing)
            .is_none());

        assert!(game.legal_spaces().contains(&Space::Fencing));
        let hints = game.fence_hints();
        assert_eq!(hints.available_wood, 4);
        assert!(!hints.proposals.is_empty());
        let action = SimpleDetails
            .produce(&game.observation(0).unwrap(), Space::Fencing)
            .unwrap();
        game.validate_action(&action).unwrap();
        assert_eq!(game.public.players[0].supply.wood, original_wood);
        game.apply(action).unwrap();
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].pastures.len(), 1);
    }
}

#[test]
fn round_two_clay_is_quoted_and_pays_for_rammed_clay_fencing() {
    let mut game = fixture();
    game.public.revealed = vec![RoundCard::GrainUtilization, RoundCard::Fencing];
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.clay = 2;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 3);

    let hints = game.fence_hints();
    assert_eq!(hints.available_wood, 0);
    assert_eq!(hints.available_clay, 4);
    assert!(game.legal_spaces().contains(&Space::Fencing));
    assert!(!hints.proposals.is_empty());
    let action = SimpleDetails
        .produce(&game.observation(0).unwrap(), Space::Fencing)
        .unwrap();
    game.apply(action).unwrap();
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].pastures.len(), 1);
}

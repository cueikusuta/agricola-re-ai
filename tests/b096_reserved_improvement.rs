use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn b096_r3(players: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("B096").is_none());
    set.definitions.push(CardDefinition {
        id: "B096".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::NextOdd { count: 2 },
            payloads: vec![
                RoundSpacePayload::Good {
                    good: agricola_re_ai::model::Good::Wood,
                    amount: 1,
                },
                RoundSpacePayload::Good {
                    good: agricola_re_ai::model::Good::Wood,
                    amount: 1,
                },
            ],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![agricola_re_ai::model::RoundSpaceGrantedAction::MinorImprovement],
            }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B096".into());
    hands[0].push("B062".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B096" && card.id != "B062");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B096".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [3, 5]
    );
    while game.public.round < 2
        || game.public.workers_placed.iter().sum::<u8>() < 2 * players as u8 - 1
    {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Copse,
            Space::Grove,
            Space::TravelingPlayers,
            Space::MeetingPlace,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("filler");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("last R4 fixer");
    let t = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(p) = t else {
        panic!("R5 reservation should pause")
    };
    assert_eq!(p.player, 0);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("round-space offer");
    };
    assert_eq!(*round, 3);
    assert_eq!(entries[0].card_id, "B096");
    assert_eq!(entries.len(), 1);
    assert!(game.public.players[0].supply.food >= 1);
    game
}

#[test]
fn owner_uses_reserved_wood_to_buy_or_declines_after_reopening() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = b096_r3(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b096_minor_improvement");
        assert!(offer["cards"].as_array().unwrap().contains(&json!("B062")));
        let id = offer["decision_id"].as_u64().unwrap();
        for card in [None, Some("B062")] {
            let mut restored = Session::new(game.config.clone()).unwrap();
            restored.import_save(&wrapper).unwrap();
            let before = restored.export_save().unwrap();
            assert_eq!(restored.view()["decision"], offer);
            assert!(restored
                .resolve_decision(&json!({"decision_id":id,"b096_card":"B096"}))
                .is_err());
            assert!(restored
                .resolve_decision(&json!({"decision_id":id+1,"b096_card":card}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), before);
            restored
                .resolve_decision(&json!({"decision_id":id,"b096_card":card}))
                .unwrap();
            let saved = restored.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            let owner = &result.public.players[0];
            assert_eq!(
                owner.supply.wood,
                game.public.players[0].supply.wood + 1 - u32::from(card.is_some())
            );
            assert_eq!(
                owner.played_cards.iter().any(|id| id == "B062"),
                card.is_some()
            );
            assert!(!owner.round_space_deliveries.contains_key(&3));
            assert!(owner.round_space_deliveries.contains_key(&5));
            assert_eq!(result.public.workers_placed[0], 0);
            assert!(restored
                .resolve_decision(&json!({"decision_id":id,"b096_card":card}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), saved);
        }
    }
}

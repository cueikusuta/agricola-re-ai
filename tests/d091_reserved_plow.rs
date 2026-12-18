use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn d091_r5(players: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("D091").is_none());
    set.definitions.push(CardDefinition {
        id: "D091".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![4, 7, 10]),
            payloads: vec![RoundSpacePayload::FieldTile],
            action: Some(RoundSpaceAction::Plow { food_cost: 1 }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("D091".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D091");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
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
            card_id: "D091".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [5, 8, 11]
    );
    while game.public.round == 1 || game.public.round < 4 || !game.will_harvest_after_work() {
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
    assert_eq!(*round, 5);
    assert_eq!(entries[0].card_id, "D091");
    assert_eq!(entries.len(), 1);
    assert!(game.public.players[0].supply.food >= 1);
    game
}

#[test]
fn owner_resumes_d091_and_chooses_a_real_cell_or_declines() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let game = d091_r5(players, 23);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "d091_plow");
        assert_eq!(offer["cost"], 1);
        assert!(offer["cells"].as_array().unwrap().contains(&json!(2)));
        assert!(!offer["cells"].as_array().unwrap().contains(&json!(0)));
        let before = session.export_save().unwrap();
        for cell in [None, Some(2)] {
            let mut w = Session::new(game.config.clone()).unwrap();
            w.import_save(&before).unwrap();
            assert_eq!(w.view()["decision"], offer);
            assert!(w
                .resolve_decision(&json!({"decision_id":offer["decision_id"],
                "d091_cell":0}))
                .is_err());
            assert_eq!(w.export_save().unwrap(), before);
            w.resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .unwrap();
            let saved = w.export_save().unwrap();
            let result = Game::load_json(&saved["game"].to_string()).unwrap();
            let owner = &result.public.players[0];
            assert_eq!(
                owner.supply.food,
                game.public.players[0].supply.food - u32::from(cell.is_some())
            );
            assert_eq!(owner.fields(), usize::from(cell.is_some()));
            assert!(!owner.round_space_deliveries.contains_key(&5));
            assert!(
                owner.round_space_deliveries.contains_key(&8)
                    && owner.round_space_deliveries.contains_key(&11)
            );
            assert!(w
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"d091_cell":cell}))
                .is_err());
            assert_eq!(w.export_save().unwrap(), saved);
        }
    }
}

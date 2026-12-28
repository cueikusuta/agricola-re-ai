use super::*;

fn a095_r4_fishing_fixture(owner: usize) -> (Game, crate::cards::CardSet, Vec<Vec<String>>) {
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};

    let mut definitions: Vec<_> = crate::cards::verified_band_a_cards()
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A003" | "A095"))
        .collect();
    let mut hands = vec![Vec::new(), Vec::new()];
    hands[owner] = vec!["A095".into(), "A003".into()];
    if owner != 0 {
        definitions.push(
            crate::cards::verified_band_e_cards()
                .into_iter()
                .find(|card| card.id == "E122")
                .unwrap(),
        );
        hands[owner].push("E122".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == owner)
                + usize::from(seat == owner && owner != 0 && kind == CardKind::Occupation);
            for index in 0..7 - reserved {
                let id = format!("A095_WEB_{}_{seat}_{index}", kind as u8);
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    use_limit: None,
                    points: 0,
                    cost: Vec::new(),
                    effects: Vec::new(),
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
    }
    let cards = CardSet { definitions };
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        owner,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".into(),
        },
    })
    .unwrap();
    for space in [
        Space::GrainSeeds,
        Space::Forest,
        Space::ClayPit, // R1
        Space::DayLaborer,
        Space::Fishing,
        Space::ReedBank,
        Space::ClayPit, // R2
        Space::Forest,
        Space::Fishing,
        Space::ClayPit,
        Space::MeetingPlace, // R3
        Space::Forest,
        Space::ReedBank,
        Space::ClayPit, // R4, seat 0 still has the last worker
    ] {
        let e122 = owner != 0
            && game.public.round == 3
            && game.public.active_player == owner
            && space == Space::Forest;
        game.apply(Action {
            space: if e122 { Space::Lessons } else { space },
            detail: if e122 {
                Detail::PlayOccupation {
                    card_id: "E122".into(),
                }
            } else {
                Detail::None
            },
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, owner);
    assert!(game.will_harvest_after_work());
    (game, cards, hands)
}

#[test]
fn a095_final_fishing_offers_paper_knife_before_ordinary_feeding_and_reloads() {
    let (game, cards, hands) = a095_r4_fishing_fixture(0);
    let config = game.config.clone();
    let stock = game.public.players[0].supply.clone();
    let fishing = game.public.accumulations[&Space::Fishing];
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Fishing, "detail": Detail::None}))
        .unwrap();
    let first = session.view()["decision"].clone();
    assert_eq!(first["type"], "a003_granted_purchase");
    assert_eq!(first["declinable"], false);
    let index = first["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["card_id"] == "A003")
        .unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":first["decision_id"],"option":null}))
        .is_err());
    session
        .resolve_decision(&json!({"decision_id":first["decision_id"],"option":index}))
        .unwrap();
    let select = session.view()["decision"].clone();
    assert_eq!(select["type"], "a003_select");
    assert_ne!(select["decision_id"], first["decision_id"]);
    let selected: Vec<_> = select["eligible"]
        .as_array()
        .unwrap()
        .iter()
        .take(3)
        .cloned()
        .collect();
    session
        .resolve_decision(&json!({"decision_id":select["decision_id"],
        "paper_knife":{"answer":"select","cards": selected}}))
        .unwrap();
    let drawn = session.view()["decision"].clone();
    assert_eq!(drawn["type"], "a003_drawn");
    assert!(selected.contains(&drawn["card"]));
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    let restored = session.view()["decision"].clone();
    assert_eq!(restored["card"], drawn["card"]);
    session
        .resolve_decision(&json!({"decision_id":restored["decision_id"],
        "paper_knife":{"answer":"play","play":false}}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("granted Paper Knife must lead to manual feeding");
    };
    let preview = work.preview(&session.game, None).unwrap();
    assert_eq!(preview.players[0].supply.wood, stock.wood - 1);
    assert_eq!(preview.players[0].supply.food, stock.food + fishing);
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual feeding must lead to ordinary breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    let replay = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(0),
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, session.game.public);
    assert_eq!(replay.cards.hands, session.game.cards.hands);
    assert!(session.game.cards.hands[1].iter().any(|id| id == "A003"));
}

#[test]
fn cpu_final_fishing_completes_paper_knife_and_cottar_without_stranding_harvest() {
    let (game, cards, hands) = a095_r4_fishing_fixture(1);
    let config = game.config.clone();
    let wood_before = game.public.players[1].supply.wood;
    let action = Action {
        space: Space::Fishing,
        detail: Detail::None,
    };
    let mut probe = game.clone();
    let Transition::Paused(pending) = probe.apply_with_decisions(action.clone()).unwrap() else {
        panic!("CPU must reach a real Angler offer");
    };
    assert!(probe.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == "E122"));
    assert!(
        matches!(&pending.kind, PendingKind::MajorOrMinorImprovementAction { options, .. }
        if matches!(options.first(), Some(crate::pending::MajorOrMinorOption::Minor {card_id, ..}) if card_id == "A003"))
    );
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    session.queue_or_apply(action).unwrap();
    assert!(matches!(
        session.pending,
        Some(PendingHarvest::Feeding(
            HarvestWork::PostWorkSequence { .. }
        ))
    ));
    assert!(session.export_save().is_err());
    assert!(session.game.pending().is_none());
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("CPU Paper Knife must finish the feeding projection");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_ne!(session.game.public.round, 4);
    assert!(session.game.pending().is_none());
    assert!(session.game.cards.hands[0]
        .iter()
        .any(|card| card == "A003"));
    assert_eq!(session.game.public.players[1].supply.wood, wood_before);
    assert!(session.game.log.events.iter().any(|event| {
        let answer = &event.payload["PendingResolution"]["resolution"];
        event.kind == "pending_resolution"
            && event.player == Some(1)
            && answer["kind"] == "choose_gain"
            && answer["chosen"]["good"] == "wood"
    }));
    let replay = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(1),
        &session.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, session.game.public);
    assert_eq!(replay.cards.hands, session.game.cards.hands);
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(replay.public, session.game.public);
}

#[test]
fn a095_paper_knife_and_harpooner_complete_in_both_fishing_trigger_orders() {
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};

    let mut definitions: Vec<_> = crate::cards::verified_band_a_cards()
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A003" | "A095" | "A138"))
        .collect();
    let mut hands = vec![
        vec!["A095".into(), "A138".into(), "A003".into()],
        Vec::new(),
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                1 + usize::from(kind == CardKind::Occupation)
            } else {
                0
            };
            for index in 0..7 - reserved {
                let id = format!("A095_ORDER_{}_{seat}_{index}", kind as u8);
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    use_limit: None,
                    points: 0,
                    cost: Vec::new(),
                    effects: Vec::new(),
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
    }
    let cards = CardSet { definitions };
    let config = Config {
        players: 3,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
    for (space, detail) in [
        (Space::Lessons, occupation("A095")),
        (Space::MeetingPlace, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None), // R1; seat 1 starts next
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Lessons, occupation("A138")),
        (Space::Fishing, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None), // R2
        (Space::Fishing, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None), // R3
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None), // R4; owner is last
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let wood_before = game.public.players[0].supply.wood;
    let mut before = Session::new(config.clone()).unwrap();
    before.game = game;
    before
        .play(&json!({"space":Space::Fishing,"detail":Detail::None}))
        .unwrap();
    let order = before.view()["decision"].clone();
    assert_eq!(order["type"], "a003_grant_order");
    let triggers = order["cards"].as_array().unwrap();
    let a095 = triggers.iter().position(|id| id == "A095").unwrap();
    let a138 = triggers.iter().position(|id| id == "A138").unwrap();
    for proposed in [[a095, a138], [a138, a095]] {
        let mut session = before.clone();
        session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"order":proposed}))
            .unwrap();
        let choose = session.view()["decision"].clone();
        assert_eq!(choose["type"], "a003_granted_purchase");
        let index = choose["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| option["card_id"] == "A003")
            .unwrap();
        session
            .resolve_decision(&json!({"decision_id":choose["decision_id"],"option":index}))
            .unwrap();
        let select = session.view()["decision"].clone();
        assert_eq!(select["type"], "a003_select");
        let selected: Vec<_> = select["eligible"]
            .as_array()
            .unwrap()
            .iter()
            .take(3)
            .cloned()
            .collect();
        session
            .resolve_decision(&json!({"decision_id":select["decision_id"],
            "paper_knife":{"answer":"select","cards":selected}}))
            .unwrap();
        let saved = session.export_save().unwrap();
        session.import_save(&saved).unwrap();
        let draw = session.view()["decision"].clone();
        assert_eq!(draw["type"], "a003_drawn");
        session
            .resolve_decision(&json!({"decision_id":draw["decision_id"],
            "paper_knife":{"answer":"play","play":false}}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("both trigger orders must reach manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(projected.players[0].supply.wood, wood_before - 1);
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("the accepted feeding must lead to ordinary breeding");
        };
        let fed = work.preview(&session.game, Some(feeding)).unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        assert!(session.game.pending().is_none());
        assert!(session.game.cards.hands[1]
            .iter()
            .any(|card| card == "A003"));
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
    }
}

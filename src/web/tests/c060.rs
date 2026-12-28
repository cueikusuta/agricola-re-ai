use super::*;

#[test]
fn c060_web_before_bake_offer_builds_and_declines() {
    use crate::cards::per_card_generated::c060::card_definition;
    use crate::engine::{Action, Detail};
    use crate::model::{Improvement, Space};
    use crate::pending::{PendingKind, Transition};

    let config = Config {
        players: 2,
        seed: 60,
        additional_action_space_enabled: false,
    };
    let mut set = crate::cards::verified_basic_card_set(2).unwrap();
    set.definitions.push(card_definition());
    let mut game = Game::with_cards(config.clone(), set).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "C060");
    }
    game.cards.undealt.retain(|id| id != "C060");
    for oven in [Improvement::ClayOven, Improvement::StoneOven] {
        for player in &mut game.public.players {
            player
                .improvements
                .retain(|improvement| *improvement != oven);
        }
        if !game.public.improvement_market.contains(&oven) {
            game.public.improvement_market.push(oven);
        }
    }
    game.public.players[0].played_cards.push("C060".to_owned());
    game.public.start_player = 0;
    game.public.active_player = 0;
    while game.public.round < 5 {
        game.start_round().unwrap();
    }
    game.public.active_player = 0;
    game.public.workers_placed = vec![0; 2];
    game.public.used.clear();
    let player = &mut game.public.players[0];
    player.supply.clay = 3;
    player.supply.stone = 3;
    player.supply.grain = 1;
    player.supply.food = 0;
    player.improvements.push(Improvement::Hearth4);
    game.public
        .improvement_market
        .retain(|improvement| *improvement != Improvement::Hearth4);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .unwrap();
    let Transition::Paused(decision) = transition else {
        panic!("expected C060 before-bake offer");
    };
    assert!(matches!(
        decision.kind,
        PendingKind::Custom {
            source_card,
            payload,
        } if source_card == "C060" && payload["type"] == "c060_before_bake_build"
    ));

    let mut session = Session::new(config).unwrap();
    session.game = game;
    let view = session.view()["decision"].clone();
    assert_eq!(view["type"], "c060_before_bake_build");
    assert_eq!(view["source_card"], "C060");
    assert_eq!(view["options"], json!(["clay_oven", "stone_oven"]));
    let id = view["decision_id"].as_u64().unwrap();

    let before = session.game.save_json().unwrap();
    for invalid in [
        json!({"decision_id":id+1,"c060_build":null}),
        json!({"decision_id":id}),
        json!({"decision_id":id,"c060_build":false}),
        json!({"decision_id":id,"c060_build":"fireplace"}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.game.save_json().unwrap(), before);
        assert_eq!(session.view()["decision"], view);
    }
    for (key, oven) in [
        ("clay_oven", Improvement::ClayOven),
        ("stone_oven", Improvement::StoneOven),
    ] {
        let mut accept = session.clone();
        accept
            .resolve_decision(&json!({"decision_id": id, "c060_build": key}))
            .unwrap();
        assert!(accept.game.public.players[0].improvements.contains(&oven));
    }

    let mut decline = session.clone();
    decline
        .resolve_decision(&json!({"decision_id": id, "c060_build": null}))
        .unwrap();
    assert!(!decline.game.public.players[0]
        .improvements
        .contains(&Improvement::ClayOven));
    assert!(decline.game.public.players[0].supply.food > 0);
}

#[test]
fn c060_web_real_before_bake_save_and_replay() {
    use crate::cards::{card_set_for_game, per_card_generated::c060::card_definition, CardKind};

    let mut set = card_set_for_game(2, true);
    if set.definition("C060").is_none() {
        set.definitions.push(card_definition());
    }
    set.definitions.sort_by_key(|card| card.id != "C060");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 3600,
        additional_action_space_enabled: true,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0).unwrap();
    for (space, detail) in [
        (Space::ResourceMarket, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::ClayOven,
                instant_bake: 0,
            },
        ),
        (Space::ClayPit, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C060".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        // Playing C060 returned the Clay Oven. Buy a Fireplace in round 7
        // so declining the Stone Oven still leaves a legal bake.
        (Space::ClayPit, Detail::None),
        (
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
        let space = if game.public.used.contains(&Space::Forest) {
            Space::Fishing
        } else {
            Space::Forest
        };
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let owner = &game.public.players[0];
    assert!(owner.improvements.contains(&Improvement::Fireplace2));
    assert!(!owner.improvements.contains(&Improvement::ClayOven));
    let grain = owner.supply.grain;
    game.apply_with_decisions(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    })
    .unwrap();
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c060_before_bake_build");
    assert_eq!(offer["options"], json!(["stone_oven"]));
    let id = offer["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id,"c060_build":"clay_oven"}))
        .is_err());
    assert_eq!(session.export_save().unwrap(), saved);
    for build in [json!("stone_oven"), Value::Null] {
        let mut restored = Session::new(config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        restored
            .resolve_decision(&json!({"decision_id":id,"c060_build":build}))
            .unwrap();
        let mut replay = Session::new(config.clone()).unwrap();
        replay
            .import_save(&restored.export_save().unwrap())
            .unwrap();
        assert_eq!(replay.game.public.players[0].supply.grain, grain - 1);
        assert_eq!(replay.game.public, restored.game.public);
        assert_eq!(
            replay.game.public.players[0]
                .improvements
                .contains(&Improvement::StoneOven),
            !build.is_null()
        );
    }
}

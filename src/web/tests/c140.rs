use super::replay::assert_session_replay;
use super::*;

fn c140_web_game(
    players: usize,
    named_occs: &[&str],
    named_minors: &[&str],
    require_house_redev_r5: bool,
) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let mut set = card_set_for_game(players, true);
    // Older B097 registration is a verified round-start definition; if it
    // is absent from this player's preset, supplement before dealing,
    // never inject a played card, house, stock or pending state.
    if named_occs.contains(&"B097") && set.definition("B097").is_none() {
        set.definitions.push(
            crate::cards::verified_round_start_cards()
                .into_iter()
                .find(|card| card.id == "B097")
                .unwrap(),
        );
    }
    let mut hands: Vec<Vec<String>> = (0..players).map(|_| Vec::new()).collect();
    hands[0].extend(named_occs.iter().map(|id| (*id).to_owned()));
    hands[0].extend(named_minors.iter().map(|id| (*id).to_owned()));

    for (kind, named) in [
        (CardKind::Occupation, named_occs),
        (CardKind::MinorImprovement, named_minors),
    ] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !named.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take = if seat == 0 {
                7usize.saturating_sub(named.len())
            } else {
                7
            };
            hand.extend(cards.by_ref().take(take).map(|card| card.id.clone()));
        }
    }

    (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let major_r1 = game.public.revealed.contains(&RoundCard::MajorImprovement);
            let redev_r5 = !require_house_redev_r5
                || game.hidden_round_deck.iter().rev().nth(3)
                    == Some(&RoundCard::HouseRedevelopment);
            (major_r1 && redev_r5).then_some(game)
        })
        .expect("seed with MajorImprovement in round 1 (and HouseRedevelopment in round 5)")
}

fn c140_use_space(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    game.apply(Action { space, detail }).unwrap();
}

fn session_from_game(game: Game) -> Session {
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.pending = None;
    session
}

#[test]
fn c140_web_work_spaces_gate_on_bake_legality_and_replay() {
    use crate::engine::PurchaseMode;
    use crate::model::House;

    let mut game = c140_web_game(3, &["C140"], &["A016"], true);

    // Contrast 0: before C140 is played, neither hint nor action accepts substitution.
    {
        let mut session = session_from_game(game.clone());
        let view = session.view();
        assert!(view["detail_hints"]["meeting_place"]["c140_substitute_bake_bread"].is_null());
        assert!(view["detail_hints"]["major_improvement"]["c140_substitute_bake_bread"].is_null());
        assert!(session
            .play(&json!({"space": Space::MeetingPlace, "detail": "substitute_bake_bread"}))
            .is_err());
    }

    // Round 1: player 0 plays C140 on Lessons (gains 1 grain, still owns no baking facility).
    c140_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C140".into(),
        },
    );
    c140_use_space(&mut game, 1, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 2, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.players[0].supply.grain, 1);

    // Contrast 1 (P1 guard): C140 in play + grain >= 1, but NO baking improvement yet.
    // The canonical engine gate rejects baking, so detail_hints must NOT advertise it.
    {
        let mut session = session_from_game(game.clone());
        let view = session.view();
        assert!(view["detail_hints"]["meeting_place"]["c140_substitute_bake_bread"].is_null());
        assert!(view["detail_hints"]["major_improvement"]["c140_substitute_bake_bread"].is_null());
        assert!(session
            .play(&json!({"space": Space::MeetingPlace, "detail": "substitute_bake_bread"}))
            .is_err());
        assert!(session
            .play(&json!({"space": Space::MajorImprovement, "detail": "substitute_bake_bread"}))
            .is_err());
    }

    // Finish Round 1 and buy Fireplace2 in Round 2 using genuinely gathered clay.
    c140_use_space(&mut game, 0, Space::Hollow, Detail::None); // +1 clay (total 1)
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    assert_eq!(game.public.round, 2);

    c140_use_space(&mut game, 0, Space::ClayPit, Detail::None); // +2 clay (total 3)
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    c140_use_space(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::BuyWithMode {
            improvement: Improvement::Fireplace2,
            instant_baking: vec![],
            mode: PurchaseMode::Pay,
        },
    ); // -2 clay (total 1), now owns Fireplace2
    c140_use_space(&mut game, 1, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 2, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));

    // Round 3: C140 + Fireplace2 + grain == 1.
    // Both MeetingPlace and MajorImprovement must advertise c140_substitute_bake_bread.
    let base_r3 = session_from_game(game.clone());
    let view_r3 = base_r3.view();
    assert_eq!(
        view_r3["detail_hints"]["meeting_place"]["c140_substitute_bake_bread"],
        true
    );
    assert_eq!(
        view_r3["detail_hints"]["major_improvement"]["c140_substitute_bake_bread"],
        true
    );

    // MeetingPlace: accept substitute_bake_bread vs decline (None) vs decline (PlayMinor A016).
    {
        let food_before = base_r3.game.public.players[0].supply.food;
        let meeting_food = base_r3
            .game
            .public
            .accumulations
            .get(&Space::MeetingPlace)
            .copied()
            .unwrap_or(0);

        let mut accept = base_r3.clone();
        accept
            .play(&json!({"space": Space::MeetingPlace, "detail": "substitute_bake_bread"}))
            .unwrap();
        assert_eq!(accept.game.public.players[0].supply.grain, 0);
        assert_eq!(
            accept.game.public.players[0].supply.food,
            food_before + meeting_food + 2
        );
        assert!(!accept.game.has_pending());
        assert_session_replay(&mut accept);

        let mut decline_none = base_r3.clone();
        decline_none
            .play(&json!({"space": Space::MeetingPlace, "detail": "None"}))
            .unwrap();
        assert_eq!(decline_none.game.public.players[0].supply.grain, 1);
        assert_eq!(
            decline_none.game.public.players[0].supply.food,
            food_before + meeting_food
        );
        assert_session_replay(&mut decline_none);

        let mut decline_minor = base_r3.clone();
        decline_minor
            .play(&json!({
                "space": Space::MeetingPlace,
                "detail": {"PlayMinor": {"card_id": "A016"}}
            }))
            .unwrap();
        assert_eq!(decline_minor.game.public.players[0].supply.grain, 1);
        assert!(decline_minor.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A016"));
        assert_session_replay(&mut decline_minor);
    }

    // MajorImprovement: accept substitute_bake_bread vs decline (PlayMinor A016).
    {
        let food_before = base_r3.game.public.players[0].supply.food;
        let mut accept = base_r3.clone();
        accept
            .play(&json!({"space": Space::MajorImprovement, "detail": "substitute_bake_bread"}))
            .unwrap();
        assert_eq!(accept.game.public.players[0].supply.grain, 0);
        assert_eq!(accept.game.public.players[0].supply.food, food_before + 2);
        assert!(!accept.game.has_pending());
        assert_session_replay(&mut accept);

        let mut decline_minor = base_r3.clone();
        decline_minor
            .play(&json!({
                "space": Space::MajorImprovement,
                "detail": {"PlayMinor": {"card_id": "A016"}}
            }))
            .unwrap();
        assert_eq!(decline_minor.game.public.players[0].supply.grain, 1);
        assert!(decline_minor.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A016"));
        assert_session_replay(&mut decline_minor);
    }

    // Contrast 2: C140 + Fireplace2 + grain == 0 must NOT advertise or accept substitution.
    {
        let mut zero_grain = game.clone();
        c140_use_space(
            &mut zero_grain,
            0,
            Space::MajorImprovement,
            Detail::SubstituteBakeBread,
        );
        c140_use_space(&mut zero_grain, 1, Space::Forest, Detail::None);
        c140_use_space(&mut zero_grain, 2, Space::Grove, Detail::None);
        assert_eq!(zero_grain.public.players[0].supply.grain, 0);
        let mut session = session_from_game(zero_grain);
        assert!(
            session.view()["detail_hints"]["meeting_place"]["c140_substitute_bake_bread"].is_null()
        );
        assert!(session
            .play(&json!({"space": Space::MeetingPlace, "detail": "substitute_bake_bread"}))
            .is_err());
    }

    // Advance main line through Round 3 & Round 4 harvest to Round 5 (HouseRedevelopment).
    c140_use_space(&mut game, 0, Space::DayLaborer, Detail::None); // food 2 -> 4
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    c140_use_space(&mut game, 0, Space::Hollow, Detail::None); // clay 1 -> 3
    c140_use_space(&mut game, 1, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 2, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 4);

    // Separate genuine branch: collect a second grain rather than Forest
    // and prove the new typed renovation route does not consume it all.
    {
        use crate::baking_capability::{BakingSource, BakingSourceAllocation};
        let mut typed = game.clone();
        c140_use_space(&mut typed, 0, Space::GrainSeeds, Detail::None);
        c140_use_space(&mut typed, 1, Space::Grove, Detail::None);
        c140_use_space(&mut typed, 2, Space::Fishing, Detail::None);
        c140_use_space(&mut typed, 0, Space::DayLaborer, Detail::None);
        c140_use_space(&mut typed, 1, Space::ClayPit, Detail::None);
        c140_use_space(&mut typed, 2, Space::Hollow, Detail::None);
        assert_eq!(typed.public.round, 5);
        c140_use_space(&mut typed, 0, Space::ReedBank, Detail::None);
        c140_use_space(&mut typed, 1, Space::Forest, Detail::None);
        c140_use_space(&mut typed, 2, Space::Grove, Detail::None);
        let mut typed = session_from_game(typed);
        let before = typed.game.public.players[0].supply.clone();
        assert_eq!(before.grain, 2);
        typed.play(&json!({"space":Space::HouseRedevelopment,"detail":Detail::BakeWithSources {
            baking:vec![BakingSourceAllocation {source:BakingSource::Major(Improvement::Fireplace2),grain:1}]
        }})).unwrap();
        let owner = &typed.game.public.players[0];
        assert_eq!(owner.house, House::Clay);
        assert_eq!(owner.supply.clay, before.clay - 2);
        assert_eq!(owner.supply.reed, before.reed - 1);
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(owner.supply.food, before.food + 2);
        assert_session_replay(&mut typed);
    }

    c140_use_space(&mut game, 0, Space::Forest, Detail::None);
    c140_use_space(&mut game, 1, Space::Grove, Detail::None);
    c140_use_space(&mut game, 2, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 0, Space::DayLaborer, Detail::None); // food 4 -> 6
    c140_use_space(&mut game, 1, Space::ClayPit, Detail::None);
    c140_use_space(&mut game, 2, Space::Hollow, Detail::None);
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(game.public.players[0].supply.clay >= 2);
    assert_eq!(game.public.players[0].supply.grain, 1);

    // Contrast 3: HouseRedevelopment without reed (cannot renovate) must NOT
    // advertise substitution.
    {
        let mut session = session_from_game(game.clone());
        assert!(session.view()["detail_hints"]["house_redevelopment"]
            ["c140_substitute_bake_bread"]
            .is_null());
        assert!(session
            .play(&json!({"space": Space::HouseRedevelopment, "detail": "substitute_bake_bread"}))
            .is_err());
    }

    // Gather reed so player 0 can renovate 2 rooms from Wood to Clay.
    c140_use_space(&mut game, 0, Space::ReedBank, Detail::None);
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    assert!(game.public.players[0].supply.reed >= 1);

    // HouseRedevelopment: accept substitute_bake_bread vs decline (RenovateDetailed).
    {
        let base_r5 = session_from_game(game);
        assert_eq!(
            base_r5.view()["detail_hints"]["house_redevelopment"]["c140_substitute_bake_bread"],
            true
        );
        let clay_before = base_r5.game.public.players[0].supply.clay;
        let reed_before = base_r5.game.public.players[0].supply.reed;
        let food_before = base_r5.game.public.players[0].supply.food;

        let mut accept = base_r5.clone();
        accept
            .play(&json!({"space": Space::HouseRedevelopment, "detail": "substitute_bake_bread"}))
            .unwrap();
        let p_acc = &accept.game.public.players[0];
        assert_eq!(p_acc.house, House::Clay);
        assert_eq!(p_acc.supply.clay, clay_before - 2);
        assert_eq!(p_acc.supply.reed, reed_before - 1);
        assert_eq!(p_acc.supply.grain, 0);
        assert_eq!(p_acc.supply.food, food_before + 2);
        assert_session_replay(&mut accept);

        let mut decline = base_r5;
        decline
            .play(&json!({
                "space": Space::HouseRedevelopment,
                "detail": {
                    "RenovateDetailed": {
                        "bonus_improvement": null,
                        "instant_baking": [],
                        "purchase_mode": "Auto",
                        "pastures": [],
                        "occupancy": null
                    }
                }
            }))
            .unwrap();
        let p_dec = &decline.game.public.players[0];
        assert_eq!(p_dec.house, House::Clay);
        assert_eq!(p_dec.supply.clay, clay_before - 2);
        assert_eq!(p_dec.supply.reed, reed_before - 1);
        assert_eq!(p_dec.supply.grain, 1);
        assert_eq!(p_dec.supply.food, food_before);
        assert_session_replay(&mut decline);
    }
}

#[test]
fn c140_web_e152_round_space_gates_on_oven_and_replays() {
    use crate::engine::PurchaseMode;

    let mut game = c140_web_game(4, &["C140", "E152"], &["A016"], false);

    // Round 1: play C140 (+1 grain, free) and E152 (1 food fee -> 1 food left).
    c140_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C140".into(),
        },
    );
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 3, Space::DayLaborer, Detail::None);
    c140_use_space(
        &mut game,
        0,
        Space::ExtraLessons,
        Detail::PlayOccupation {
            card_id: "E152".into(),
        },
    );
    c140_use_space(&mut game, 1, Space::Grove, Detail::None);
    c140_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    // Final worker of Round 1 triggers Round 2 start and pauses on E152's RoundSpace decision.
    assert_eq!(game.public.active_player, 3);
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(game.public.round, 2);

    // Round 2 opening: C140 + E152 + grain == 1 + food == 1, NO baking facility yet.
    // E152 must NOT offer the C140 bake substitution.
    let mut session = session_from_game(game);
    let offer_r2 = session.view()["decision"].clone();
    assert_eq!(offer_r2["type"], "e152_minor");
    let options_r2 = offer_r2["options"].as_array().unwrap();
    assert!(
        !options_r2.iter().any(|opt| opt == "パンを焼く（C140）"),
        "E152 must not offer C140 bake substitution without a baking facility: {options_r2:?}"
    );
    assert!(offer_r2["c140_baking_sources"].is_null());
    // Decline E152 in Round 2.
    session
        .resolve_decision(&json!({
            "decision_id": offer_r2["decision_id"],
            "e152_minor": null
        }))
        .unwrap();

    // Round 2: gather clay on Hollow (+4 clay in 4p) and buy Fireplace2 on MajorImprovement.
    let mut game = session.game;
    c140_use_space(&mut game, 0, Space::Hollow, Detail::None);
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 3, Space::DayLaborer, Detail::None);
    c140_use_space(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::BuyWithMode {
            improvement: Improvement::Fireplace2,
            instant_baking: vec![],
            mode: PurchaseMode::Pay,
        },
    );
    c140_use_space(&mut game, 1, Space::Grove, Detail::None);
    c140_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    assert_eq!(game.public.active_player, 3);
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(game.public.round, 3);

    // Round 3 opening: C140 + E152 + Fireplace2 + grain == 1 + food == 1.
    // E152 now offers "パンを焼く（C140）".
    let base_r3 = session_from_game(game);
    let offer_r3 = base_r3.view()["decision"].clone();
    assert_eq!(offer_r3["type"], "e152_minor");
    let options_r3 = offer_r3["options"].as_array().unwrap();
    assert!(!options_r3.iter().any(|opt| opt == "パンを焼く（C140）"));
    assert_eq!(
        offer_r3["c140_baking_sources"][0]["source"],
        json!(crate::baking_capability::BakingSource::Major(
            Improvement::Fireplace2
        ))
    );
    let minor_idx = options_r3
        .iter()
        .position(|opt| opt == "A016")
        .expect("E152 offer also includes normal hand minor A016");
    let id = offer_r3["decision_id"].as_u64().unwrap();
    let travelers_before = base_r3
        .game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);

    // Accept C140 substitute through E152.
    let mut accept = base_r3.clone();
    accept
        .resolve_decision(&json!({"decision_id": id, "c140_baking": [
            {"source":crate::baking_capability::BakingSource::Major(Improvement::Fireplace2),"grain":1}
        ]}))
        .unwrap();
    assert_eq!(accept.game.public.players[0].supply.grain, 0);
    // 1 food on hand - 1 E152 deposit + 2 food from baking 1 grain.
    assert_eq!(accept.game.public.players[0].supply.food, 2);
    assert_eq!(
        accept
            .game
            .public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied()
            .unwrap_or(0),
        travelers_before + 1
    );
    assert_session_replay(&mut accept);

    // Decline C140 substitute by playing normal minor A016 through E152.
    let mut play_minor = base_r3.clone();
    play_minor
        .resolve_decision(&json!({"decision_id": id, "e152_minor": minor_idx}))
        .unwrap();
    assert_eq!(play_minor.game.public.players[0].supply.grain, 1);
    assert_eq!(play_minor.game.public.players[0].supply.food, 0);
    assert!(play_minor.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "A016"));
    assert_session_replay(&mut play_minor);

    // Decline E152 entirely.
    let mut decline = base_r3;
    decline
        .resolve_decision(&json!({"decision_id": id, "e152_minor": null}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.grain, 1);
    assert_eq!(decline.game.public.players[0].supply.food, 1);
    assert_session_replay(&mut decline);
}

#[test]
fn b097_empty_hand_reserves_only_a_legal_c140_bake() {
    let mut game = c140_web_game(4, &["C140", "B097"], &[], false);
    let owner = &mut game.public.players[0];
    for id in game.cards.hands[0].drain(..) {
        if matches!(id.as_str(), "B097" | "C140") {
            owner.played_cards.push(id);
        } else {
            game.cards.undealt.push(id);
        }
    }
    owner.house = crate::model::House::Stone;
    owner.improvements.push(Improvement::Fireplace2);
    game.public
        .improvement_market
        .retain(|&imp| imp != Improvement::Fireplace2);
    let mut no_grain = game.clone();
    no_grain.public.players[0].supply.grain = 0;
    no_grain.start_round().unwrap();
    assert!(no_grain.pending().is_none());

    game.public.players[0].supply.grain = 1;
    game.start_round().unwrap();
    let session = session_from_game(game);
    let offer = &session.view()["decision"];
    assert_eq!(offer["type"], "b097_play");
    assert_eq!(offer["c140_baking_sources"].as_array().unwrap().len(), 1);
}

#[test]
fn c140_web_b097_round_space_offers_bake_substitute_only_when_legal() {
    use crate::cards::{card_set_for_game, verified_round_start_cards};
    use crate::model::House;

    let build_b097_session = |with_fireplace: bool| {
        let mut set = card_set_for_game(3, true);
        if set.definition("B097").is_none() {
            let b097 = verified_round_start_cards()
                .into_iter()
                .find(|c| c.id == "B097")
                .expect("B097 definition");
            set.definitions.push(b097);
        }
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 2742,
                additional_action_space_enabled: false,
            },
            set,
        )
        .unwrap();
        for card_id in ["B097", "C140"] {
            game.cards.undealt.retain(|id| id != card_id);
            for hand in &mut game.cards.hands {
                hand.retain(|id| id != card_id);
            }
        }
        if with_fireplace {
            game.public
                .improvement_market
                .retain(|&imp| imp != Improvement::Fireplace2);
            game.public.players[0]
                .improvements
                .push(Improvement::Fireplace2);
        }
        let owner = &mut game.public.players[0];
        owner.played_cards.push("B097".into());
        owner.played_cards.push("C140".into());
        owner.house = House::Stone;
        owner.supply.grain = 1;
        owner.supply.food = 1;
        game.start_round().unwrap();
        session_from_game(game)
    };

    // Without a baking improvement, B097 must not offer the C140 bake substitute.
    let without_oven = build_b097_session(false);
    let offer_no_oven = without_oven.view()["decision"].clone();
    assert_eq!(offer_no_oven["type"], "b097_play");
    assert!(!offer_no_oven["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|opt| opt == "パンを焼く（C140）"));

    assert!(offer_no_oven["c140_baking_sources"].is_null());
    // With Fireplace2 + grain, B097 offers the C140 bake substitute;
    // accepting bakes without spending food.
    let with_oven = build_b097_session(true);
    let offer_with_oven = with_oven.view()["decision"].clone();
    assert_eq!(offer_with_oven["type"], "b097_play");
    assert_eq!(
        offer_with_oven["c140_baking_sources"][0]["source"],
        json!(crate::baking_capability::BakingSource::Major(
            Improvement::Fireplace2
        ))
    );
    let id = offer_with_oven["decision_id"].as_u64().unwrap();

    let mut accept = with_oven.clone();
    accept
        .resolve_decision(&json!({"decision_id": id, "c140_baking": [
            {"source":crate::baking_capability::BakingSource::Major(Improvement::Fireplace2),"grain":1}
        ]}))
        .unwrap();
    assert_eq!(accept.game.public.players[0].supply.grain, 0);
    assert_eq!(accept.game.public.players[0].supply.food, 3);

    let mut decline = with_oven;
    decline
        .resolve_decision(&json!({"decision_id": id, "b097_play": null}))
        .unwrap();
    assert_eq!(decline.game.public.players[0].supply.grain, 1);
    assert_eq!(decline.game.public.players[0].supply.food, 1);
}

#[test]
fn c140_real_web_registered_a060_and_partial_bake() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let mut game = c140_web_game(3, &["C140"], &["A060"], false);
    c140_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C140".into(),
        },
    );
    c140_use_space(&mut game, 1, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 2, Space::DayLaborer, Detail::None);
    c140_use_space(&mut game, 0, Space::Hollow, Detail::None);
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    c140_use_space(&mut game, 0, Space::ClayPit, Detail::None);
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    c140_use_space(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::BuyWithMode {
            improvement: Improvement::Fireplace2,
            instant_baking: vec![],
            mode: crate::engine::PurchaseMode::Pay,
        },
    );
    c140_use_space(&mut game, 1, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 2, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 3);
    c140_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    c140_use_space(&mut game, 1, Space::Forest, Detail::None);
    c140_use_space(&mut game, 2, Space::Grove, Detail::None);
    assert_eq!(game.public.players[0].supply.grain, 2);
    // A physical fireplace also requires an explicit quantity, not max bake.
    let mut physical = session_from_game(game.clone());
    let food_before = physical.game.public.players[0].supply.food;
    let meeting_food = physical
        .game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    physical.play(&json!({"space":Space::MeetingPlace,"detail":Detail::BakeWithSources {
        baking:vec![BakingSourceAllocation {source:BakingSource::Major(Improvement::Fireplace2),grain:1}]
    }})).unwrap();
    assert_eq!(physical.game.public.players[0].supply.grain, 1);
    assert_eq!(
        physical.game.public.players[0].supply.food,
        food_before + meeting_food + 2
    );
    assert_session_replay(&mut physical);
    c140_use_space(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A060".into(),
        },
    );
    assert!(!game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A060"));
    c140_use_space(&mut game, 1, Space::Fishing, Detail::None);
    c140_use_space(&mut game, 2, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert!(game.public.players[0].improvements.is_empty());
    let base = session_from_game(game);
    let source = BakingSource::Minor(MinorBakingSlot::OrientalFireplace);
    let view = base.view();
    for space in ["meeting_place", "major_improvement"] {
        assert_eq!(
            view["detail_hints"][space]["c140_substitute_bake_bread"],
            true
        );
        let hints = view["detail_hints"][space]["c140_baking_sources"]
            .as_array()
            .unwrap();
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0]["source"], json!(source));
    }
    let food = base.game.public.players[0].supply.food;
    for space in [Space::MeetingPlace, Space::MajorImprovement] {
        let mut session = base.clone();
        let before = session.game.state_hash();
        for wrong in [
            vec![BakingSourceAllocation {
                source: BakingSource::Major(Improvement::Fireplace2),
                grain: 1,
            }],
            vec![BakingSourceAllocation { source, grain: 3 }],
            vec![],
        ] {
            assert!(session
                .play(&json!({"space":space, "detail":Detail::BakeWithSources {baking:wrong}}))
                .is_err());
            assert_eq!(session.game.state_hash(), before);
        }
        session
            .play(&json!({"space":space,"detail":Detail::BakeWithSources {
                baking:vec![BakingSourceAllocation {source,grain:1}]
            }}))
            .unwrap();
        assert_eq!(session.game.public.players[0].supply.grain, 1);
        assert_eq!(session.game.public.players[0].supply.food, food + 2);
        assert_session_replay(&mut session);
    }
}

#[test]
fn c140_real_b097_stone_house_round_start_bake_and_decline_replay() {
    use crate::baking_capability::BakingSource;
    use crate::engine::PurchaseMode;
    use crate::model::House;
    let mut game = c140_web_game(4, &["C140", "B097"], &["A016"], true);
    for round in 1..=6 {
        assert_eq!(game.public.round, round);
        let (first, detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C140".into(),
                },
            ),
            2 => (Space::Hollow, Detail::None),
            3 | 4 | 6 => (Space::ResourceMarket, Detail::None),
            5 => (Space::GrainSeeds, Detail::None),
            _ => unreachable!(),
        };
        c140_use_space(&mut game, 0, first, detail);
        for (seat, space) in [Space::Forest, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .enumerate()
        {
            c140_use_space(&mut game, seat + 1, space, Detail::None);
        }
        let (second, detail) = match round {
            1 => (
                Space::ExtraLessons,
                Detail::PlayOccupation {
                    card_id: "B097".into(),
                },
            ),
            2 => (
                Space::MajorImprovement,
                Detail::BuyWithMode {
                    improvement: Improvement::Fireplace2,
                    instant_baking: vec![],
                    mode: PurchaseMode::Pay,
                },
            ),
            3 => (Space::ClayPit, Detail::None),
            4 => (Space::MeetingPlace, Detail::None),
            5 | 6 => (
                Space::HouseRedevelopment,
                Detail::RenovateDetailed {
                    bonus_improvement: None,
                    instant_baking: vec![],
                    purchase_mode: PurchaseMode::Auto,
                    pastures: vec![],
                    occupancy: None,
                },
            ),
            _ => unreachable!(),
        };
        c140_use_space(&mut game, 0, second, detail);
        c140_use_space(&mut game, 1, Space::Grove, Detail::None);
        c140_use_space(&mut game, 2, Space::ReedBank, Detail::None);
        assert_eq!(game.public.active_player, 3);
        if round == 6 {
            assert!(matches!(
                game.apply_with_decisions(Action {
                    space: Space::Copse,
                    detail: Detail::None
                })
                .unwrap(),
                Transition::Paused(_)
            ));
        } else {
            c140_use_space(&mut game, 3, Space::Copse, Detail::None);
        }
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.players[0].house, House::Stone);
    let base = session_from_game(game);
    let grain = base.game.public.players[0].supply.grain;
    let food = base.game.public.players[0].supply.food;
    assert!(grain >= 1);
    let offer = base.view()["decision"].clone();
    assert_eq!(offer["type"], "b097_play");
    assert_eq!(
        offer["c140_baking_sources"][0]["source"],
        json!(BakingSource::Major(Improvement::Fireplace2))
    );
    let id = offer["decision_id"].as_u64().unwrap();
    for take in [true, false] {
        let mut branch = base.clone();
        let input = if take {
            json!({"decision_id":id,"c140_baking":[{"source":BakingSource::Major(Improvement::Fireplace2),"grain":1}]})
        } else {
            json!({"decision_id":id,"b097_play":null})
        };
        branch.resolve_decision(&input).unwrap();
        assert_eq!(
            branch.game.public.players[0].supply.grain,
            grain - u32::from(take)
        );
        assert_eq!(
            branch.game.public.players[0].supply.food,
            food + 2 * u32::from(take)
        );
        assert_session_replay(&mut branch);
    }
}

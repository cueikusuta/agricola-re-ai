use super::*;

#[test]
fn c147_actual_normal_web_owner_selects_native_cattle_offer() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let set = card_set_for_game(4, true);
    let mut hands = vec![vec!["C147".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C147");
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    for (seat, space, detail) in [
        (
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C147".into(),
            },
        ),
        (1, Space::Forest, Detail::None),
        (2, Space::Grove, Detail::None),
        (3, Space::Copse, Detail::None),
        (0, Space::DayLaborer, Detail::None),
        (1, Space::Fishing, Detail::None),
        (2, Space::ClayPit, Detail::None),
        (3, Space::Hollow, Detail::None),
    ] {
        work(&mut game, seat, space, detail);
    }
    for _ in 2..=11 {
        if game.available_spaces().contains(&Space::CattleMarket) {
            break;
        }
        for (seat, space) in [
            (0, Space::DayLaborer),
            (1, Space::Forest),
            (2, Space::Grove),
            (3, Space::Copse),
            (0, Space::GrainSeeds),
            (1, Space::Fishing),
            (2, Space::ClayPit),
            (3, Space::Hollow),
        ] {
            work(&mut game, seat, space, Detail::None);
        }
    }
    assert!((10..=11).contains(&game.public.round));
    assert!(!game.will_harvest_after_work());
    let total = game.public.animal_accumulations[&Space::CattleMarket];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.play(&json!({"space":Space::CattleMarket,"detail":Detail::Animals(AnimalPlan::discard_all(Animal::Cattle,total))})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c147_animal_placement");
    assert_eq!(offer["animal"], json!(Animal::Cattle));
    assert_eq!(offer["amount"], 1);
    let options = offer["options"].as_array().unwrap();
    let pet = options.iter().position(|p| p["pet"] == true).unwrap();
    let before = session.game.save_json().unwrap();
    assert_eq!(
        Game::load_json(&before).unwrap().pending,
        session.game.pending
    );
    let mut forged = session.game.clone();
    let PendingKind::ChooseAnimalPlacement { amount, .. } =
        &mut forged.pending.as_mut().unwrap().kind
    else {
        panic!()
    };
    *amount = 2;
    assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
    assert!(session.resolve_decision(&json!({"decision_id":offer["decision_id"].as_u64().unwrap()+1,"c147_animal_option":pet})).is_err());
    assert!(session
        .resolve_decision(
            &json!({"decision_id":offer["decision_id"],"c147_animal_option":options.len()})
        )
        .is_err());
    assert_eq!(session.game.save_json().unwrap(), before);
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"c147_animal_option":pet}))
        .unwrap();
    assert_eq!(session.game.public.players[0].pet, Some(Animal::Cattle));
    assert_eq!(
        session.game.public.players[0].animal_count(Animal::Cattle),
        1
    );
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn c147_actual_final_web_market_stages_native_animal_before_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let set = card_set_for_game(4, true);
    let mut hands = vec![vec!["C147".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C147");
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=11 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(1, Space::Forest), (2, Space::Grove), (3, Space::Copse)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 1 {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C147".into(),
                },
            );
        } else {
            work(&mut game, 0, Space::DayLaborer, Detail::None);
        }
        for (seat, space) in [(1, Space::Fishing), (2, Space::ClayPit), (3, Space::Hollow)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 11 {
            break;
        }
        work(
            &mut game,
            0,
            if round == 1 {
                Space::DayLaborer
            } else {
                Space::GrainSeeds
            },
            Detail::None,
        );
    }
    assert!(game.available_spaces().contains(&Space::CattleMarket));
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let total = game.public.animal_accumulations[&Space::CattleMarket];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    for keep in [false, true] {
        let mut branch = session.clone();
        branch.play(&json!({"space":Space::CattleMarket,"detail":Detail::Animals(AnimalPlan::discard_all(Animal::Cattle,total))})).unwrap();
        let offer = branch.view()["decision"].clone();
        assert_eq!(offer["type"], "c147_animal_placement");
        assert_eq!(offer["animal"], json!(Animal::Cattle));
        assert!(branch.view()["harvest"].is_null());
        let options = offer["options"].as_array().unwrap();
        let index = options
            .iter()
            .position(|p| {
                if keep {
                    p["pet"] == true
                } else {
                    p["discard"] == 1
                }
            })
            .unwrap();
        assert!(branch
            .resolve_decision(
                &json!({"decision_id":offer["decision_id"],"c147_animal_option":options.len()})
            )
            .is_err());
        assert_eq!(branch.game.public, before);
        branch
            .resolve_decision(
                &json!({"decision_id":offer["decision_id"],"c147_animal_option":index}),
            )
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding must follow C147");
        };
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            preview.players[0].animal_count(Animal::Cattle),
            u32::from(keep)
        );
        assert_eq!(branch.game.public, before);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding follows feeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 12);
        assert_eq!(
            branch.game.public.players[0].animal_count(Animal::Cattle),
            u32::from(keep)
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn c147_actual_cpu_final_market_retains_native_auto_animal_through_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let set = card_set_for_game(4, true);
    let mut hands = vec![Vec::new(), Vec::new(), Vec::new(), vec!["C147".to_owned()]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C147");
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=11 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(0, Space::Forest), (1, Space::Grove), (2, Space::Copse)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 11 {
            // Same real dealt CPU owner, but first worker rather than final.
            // An unhandled native placement cannot remain as an unsupported
            // Web decision once the human's next turn arrives.
            let total = game.public.animal_accumulations[&Space::CattleMarket];
            let market = Action {
                space: Space::CattleMarket,
                detail: Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, total)),
            };
            let mut native = game.clone();
            native.apply(market.clone()).unwrap();
            let mut session = Session::new(game.config.clone()).unwrap();
            session.game = game.clone();
            assert!(!session.game.will_harvest_after_work());
            assert!(session.try_cpu_candidate(&market));
            session.advance_cpu().unwrap();
            assert!(!session.decision_pending());
            assert_eq!(session.game.public.active_player, 0);
            assert_eq!(session.game.public, native.public);
            assert_eq!(session.game.public.players[3].pet, Some(Animal::Cattle));
            assert_eq!(
                Game::load_json(&session.game.save_json().unwrap())
                    .unwrap()
                    .public,
                session.game.public
            );
        }
        if round == 1 {
            work(
                &mut game,
                3,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C147".into(),
                },
            );
        } else {
            work(&mut game, 3, Space::DayLaborer, Detail::None);
        }
        for (seat, space) in [(0, Space::Fishing), (1, Space::ClayPit), (2, Space::Hollow)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 11 {
            break;
        }
        work(
            &mut game,
            3,
            if round == 1 {
                Space::DayLaborer
            } else {
                Space::GrainSeeds
            },
            Detail::None,
        );
    }
    assert!(game.available_spaces().contains(&Space::CattleMarket));
    assert_eq!(game.public.active_player, 3);
    assert!(game.will_harvest_after_work());
    let total = game.public.animal_accumulations[&Space::CattleMarket];
    let market = Action {
        space: Space::CattleMarket,
        detail: Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, total)),
    };
    // The committed native headless action is the authority. The Web
    // projection and manually committed harvest must preserve its C147 gain.
    let mut native = game.clone();
    native.apply(market.clone()).unwrap();
    assert_eq!(native.public.round, 12);
    assert_eq!(native.public.players[3].pet, Some(Animal::Cattle));
    assert_eq!(native.public.players[3].animal_count(Animal::Cattle), 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    assert!(session.try_cpu_candidate(&market));
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU final market must offer manual feeding");
    };
    let HarvestWork::PostWorkSequence { action, answers } = work else {
        panic!("CPU final C147 must record its native answer");
    };
    assert_eq!(answers.len(), 1);
    let forged = HarvestWork::PostWorkSequence {
        action: action.clone(),
        answers: vec![PendingResolution::ChooseAnimalPlacement {
            plan: AnimalPlan::discard_all(Animal::Cattle, 1),
        }],
    };
    assert!(forged.preview(&session.game, None).is_err());
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[3].pet, Some(Animal::Cattle));
    assert_eq!(projected.players[3].animal_count(Animal::Cattle), 1);
    assert_eq!(session.game.public, before);
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding follows feeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 12);
    assert_eq!(
        session.game.public.players[3].pet,
        native.public.players[3].pet
    );
    assert_eq!(
        session.game.public.players[3].animal_count(Animal::Cattle),
        native.public.players[3].animal_count(Animal::Cattle)
    );
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn c147_d164_actual_cpu_final_cattle_market_matches_native_compound_order() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let set = card_set_for_game(4, true);
    let featured = ["C147", "D164"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![
        Vec::new(),
        Vec::new(),
        Vec::new(),
        featured.map(str::to_owned).to_vec(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=11 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(0, Space::Forest), (1, Space::Grove), (2, Space::Copse)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 1 || round == 2 {
            work(
                &mut game,
                3,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: (if round == 1 { "C147" } else { "D164" }).into(),
                },
            );
        } else {
            work(&mut game, 3, Space::DayLaborer, Detail::None);
        }
        for (seat, space) in [(0, Space::Fishing), (1, Space::ClayPit), (2, Space::Hollow)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 11 {
            break;
        }
        work(
            &mut game,
            3,
            if round == 1 {
                Space::DayLaborer
            } else {
                Space::GrainSeeds
            },
            Detail::None,
        );
    }
    assert!(game.available_spaces().contains(&Space::CattleMarket));
    assert_eq!(game.public.active_player, 3);
    assert!(game.will_harvest_after_work());
    let owner = &game.public.players[3];
    assert!(featured.iter().all(|id| owner
        .played_cards
        .iter()
        .any(|played| played.as_str() == *id)));
    assert_eq!(owner.pet, None);
    let total = game.public.animal_accumulations[&Space::CattleMarket];
    let market = Action {
        space: Space::CattleMarket,
        detail: Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, total)),
    };
    // The one-shot native API intentionally rejects the simultaneous
    // interrupt. Answer its real offer with the existing headless resolution.
    let mut native = game.clone();
    let mut step = native.apply_with_decisions(market.clone()).unwrap();
    assert!(matches!(&step, Transition::Paused(p) if p.is_c147_d164_cattle_order()));
    let mut native_answers = Vec::new();
    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
        let Transition::Paused(p) = &step else {
            break;
        };
        let answer = p.headless_default_resolution().unwrap();
        step = native.resolve_pending_and_resume(answer.clone()).unwrap();
        native_answers.push(answer);
    }
    assert!(matches!(step, Transition::Completed));
    assert_eq!(native.public.round, 12);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let before = session.game.public.clone();
    assert!(session.try_cpu_candidate(&market));
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("CPU compound cattle market must offer manual feeding");
    };
    let HarvestWork::PostWorkSequence { action, answers } = work else {
        panic!("CPU compound order must be recorded");
    };
    assert_eq!(answers, &native_answers);
    let forged = HarvestWork::PostWorkSequence {
        action: action.clone(),
        answers: vec![PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![1, 0],
        }],
    };
    assert!(forged.preview(&session.game, None).is_err());
    let projected = work.preview(&session.game, None).unwrap();
    for animal in [Animal::Sheep, Animal::Cattle] {
        assert_eq!(
            projected.players[3].animal_count(animal),
            native.public.players[3].animal_count(animal)
        );
    }
    assert_eq!(projected.players[3].pet, native.public.players[3].pet);
    assert_eq!(session.game.public, before);
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding follows feeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert_eq!(session.game.public, native.public);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn c147_d164_actual_human_final_cattle_market_orders_both_native_effects() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let set = card_set_for_game(4, true);
    let featured = ["C147", "D164"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![
        featured.map(str::to_owned).to_vec(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 19,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=11 {
        assert_eq!(game.public.round, round);
        for (seat, space) in [(1, Space::Forest), (2, Space::Grove), (3, Space::Copse)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 1 || round == 2 {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: (if round == 1 { "C147" } else { "D164" }).into(),
                },
            );
        } else {
            work(&mut game, 0, Space::DayLaborer, Detail::None);
        }
        for (seat, space) in [(1, Space::Fishing), (2, Space::ClayPit), (3, Space::Hollow)] {
            work(&mut game, seat, space, Detail::None);
        }
        if round == 11 {
            break;
        }
        work(
            &mut game,
            0,
            if round == 1 {
                Space::DayLaborer
            } else {
                Space::GrainSeeds
            },
            Detail::None,
        );
    }
    assert!(game.available_spaces().contains(&Space::CattleMarket));
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let owner = &game.public.players[0];
    assert!(featured.iter().all(|id| owner
        .played_cards
        .iter()
        .any(|played| played.as_str() == *id)));
    assert_eq!(owner.pet, None);
    let total = game.public.animal_accumulations[&Space::CattleMarket];
    let market = Action {
        space: Space::CattleMarket,
        detail: Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, total)),
    };
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game.clone();
    let before = session.game.public.clone();
    for order in [vec![0, 1], vec![1, 0]] {
        let mut native = game.clone();
        let Transition::Paused(p) = native.apply_with_decisions(market.clone()).unwrap() else {
            panic!("native two-card order");
        };
        assert!(p.is_c147_d164_cattle_order());
        let mut native_step = native
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: order.clone(),
            })
            .unwrap();
        let mut child_plans = Vec::new();
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(offer) = &native_step else {
                break;
            };
            assert!(
                matches!(&offer.kind, PendingKind::ChooseAnimalPlacement {
                    source_card, animal: Animal::Cattle, amount: 1,
                } if source_card == "C147"),
                "unexpected native child: {:?}",
                offer.kind
            );
            let answer = offer.headless_default_resolution().unwrap();
            let PendingResolution::ChooseAnimalPlacement { plan } = &answer else {
                panic!("native C147 animal plan");
            };
            child_plans.push(plan.clone());
            native_step = native.resolve_pending_and_resume(answer).unwrap();
        }
        assert!(matches!(native_step, Transition::Completed));
        let mut branch = session.clone();
        branch
            .play(&json!({"space":market.space,"detail":market.detail}))
            .unwrap();
        let offer = branch.view()["decision"].clone();
        assert_eq!(offer["type"], "c147_trigger_order");
        assert_eq!(offer["cards"].as_array().unwrap().len(), 2);
        assert!(branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],"order":[0,0]
            }))
            .is_err());
        assert_eq!(branch.game.public, before);
        branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],"order":order
            }))
            .unwrap();
        for plan in child_plans {
            let offer = branch.view()["decision"].clone();
            assert_eq!(offer["type"], "c147_animal_placement");
            let options = offer["options"].as_array().unwrap();
            let index = options
                .iter()
                .position(|option| *option == json!(plan))
                .expect("native plan in the actual owner placement quote");
            branch
                .resolve_decision(&json!({
                    "decision_id":offer["decision_id"],
                    "c147_animal_option":index
                }))
                .unwrap();
        }
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding follows owner order");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(projected.players[0].pet, native.public.players[0].pet);
        assert_eq!(branch.game.public, before);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding follows feeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        // The human is seat zero and the next round starts at seat one:
        // Web runs the three rival turns before handing control back.
        // Compare the complete owner state at that common boundary, then
        // independently verify the complete actually logged Web state.
        assert_eq!(branch.game.public.round, native.public.round);
        assert_eq!(branch.game.public.players[0], native.public.players[0]);
        assert!(branch.game.public.used_by_player[0].is_empty());
        assert!(native.public.used.is_empty());
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

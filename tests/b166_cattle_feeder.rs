use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::web::Session;
use agricola_re_ai::{Config, Game};
use serde_json::json;

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn owner_at_grain_seeds() -> Game {
    dealt_owner(false)
}

fn dealt_owner(with_crier: bool) -> Game {
    dealt_with_grain_effects(with_crier, false)
}

fn dealt_with_grain_effects(with_crier: bool, with_greengrocer: bool) -> Game {
    let additional: Vec<_> = [("C142", with_crier), ("B142", with_greengrocer)]
        .into_iter()
        .filter_map(|(id, include)| include.then_some(id))
        .collect();
    let set = card_set_for_game(4, true);
    let mut hands = vec![Vec::new(); 4];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone())
            .collect();
        if kind == CardKind::Occupation {
            let index = ids.iter().position(|id| id == "B166").unwrap();
            ids.swap(0, index);
            for (i, card_id) in additional.iter().enumerate() {
                let index = ids.iter().position(|id| id == *card_id).unwrap();
                ids.swap(i + 1, index);
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend_from_slice(&ids[seat * 7..(seat + 1) * 7]);
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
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
            card_id: "B166".into(),
        },
    })
    .unwrap();
    let mut other = game.clone();
    assert!(matches!(
        other.apply_with_decisions(work(Space::GrainSeeds)).unwrap(),
        Transition::Completed
    ));
    for space in [Space::Fishing, Space::Forest, Space::ReedBank] {
        game.apply(work(space)).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    for (i, card_id) in additional.iter().enumerate() {
        for space in [
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Hollow,
            Space::Copse,
        ] {
            game.apply(work(space)).unwrap();
        }
        assert_eq!(
            (usize::from(game.public.round), game.public.active_player),
            (i + 2, 0)
        );
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: (*card_id).into(),
            },
        })
        .unwrap();
        for space in [Space::Fishing, Space::Forest, Space::ReedBank] {
            game.apply(work(space)).unwrap();
        }
    }
    game
}

#[test]
fn b166_owner_purchase_decline_replay_and_four_player_gate() {
    assert!(card_set_for_game(2, true).definition("B166").is_none());
    assert!(card_set_for_game(3, true).definition("B166").is_none());
    let original = owner_at_grain_seeds();
    let initial_food = original.public.players[0].supply.food;
    let mut selected = original.clone();
    let Transition::Paused(choice) = selected
        .apply_with_decisions(work(Space::GrainSeeds))
        .unwrap()
    else {
        panic!("the owner must decide")
    };
    assert_eq!(choice.player, 0);
    let before = selected.save_json().unwrap();
    assert!(selected
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"option":999}),
        })
        .is_err());
    assert_eq!(selected.save_json().unwrap(), before);
    selected
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"option":0}),
        })
        .unwrap();
    assert_eq!(selected.public.players[0].pet, Some(Animal::Cattle));
    assert_eq!(selected.public.players[0].supply.food + 1, initial_food);
    let saved = selected.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    let mut declined = Game::load_json(&before).unwrap();
    declined
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"option":null}),
        })
        .unwrap();
    assert_eq!(declined.public.players[0].pet, None);
    assert_eq!(declined.public.players[0].supply.food, initial_food);
    let mut headless = original;
    headless.apply(work(Space::GrainSeeds)).unwrap();
    assert_eq!(declined.save_json().unwrap(), headless.save_json().unwrap());
}

#[test]
fn b166_web_cattle_destination_and_stale_response() {
    let g = owner_at_grain_seeds();
    let mut session = Session::new(g.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&g.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    session
        .play(&json!({"space":"grain_seeds","detail":"None"}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b166_cattle_purchase");
    assert_eq!(offer["cost"], 1);
    let id = offer["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"option":0}))
        .is_err());
    assert_eq!(session.view()["decision"], offer);
    session
        .resolve_decision(&json!({"decision_id":id,"option":0}))
        .unwrap();
    let save = session.export_save().unwrap();
    let end = Game::load_json(&save["game"].to_string()).unwrap();
    assert_eq!(end.public.players[0].pet, Some(Animal::Cattle));
}

#[test]
fn b166_does_not_offer_unpayable_or_discard_only_cattle() {
    let seed = owner_at_grain_seeds();
    for (food, pet) in [(0, None), (2, Some(Animal::Sheep))] {
        let mut game = seed.clone();
        game.public.players[0].supply.food = food;
        game.public.players[0].pet = pet;
        assert!(matches!(
            game.apply_with_decisions(work(Space::GrainSeeds)).unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.players[0].supply.food, food);
        assert_eq!(game.public.players[0].pet, pet);
    }
}

#[test]
fn b166_full_farm_may_legally_cook_the_purchased_cattle() {
    use agricola_re_ai::model::Improvement;
    let mut game = owner_at_grain_seeds();
    game.public.players[0].pet = Some(Animal::Sheep);
    game.public.players[0]
        .improvements
        .push(Improvement::Hearth4);
    let food = game.public.players[0].supply.food;
    let Transition::Paused(decision) = game.apply_with_decisions(work(Space::GrainSeeds)).unwrap()
    else {
        panic!("an immediately cooked cow is legal")
    };
    assert_eq!(decision.context["options"].as_array().unwrap().len(), 1);
    assert_eq!(decision.context["options"][0]["cook"], 1);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"option":0}),
    })
    .unwrap();
    assert_eq!(game.public.players[0].pet, Some(Animal::Sheep));
    assert_eq!(game.public.players[0].supply.food, food + 3);
}

#[test]
fn b166_and_c142_preserve_both_real_engine_choices_in_either_order() {
    let original = dealt_owner(true);
    for cattle_first in [false, true] {
        let mut g = original.clone();
        let Transition::Paused(ordered) = g.apply_with_decisions(work(Space::GrainSeeds)).unwrap()
        else {
            panic!("two separate effects need an order")
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = &ordered.kind else {
            panic!("expected a genuine trigger-order choice")
        };
        let cattle = triggers.iter().position(|(id, _, _)| id == "B166").unwrap();
        let crier = triggers.iter().position(|(id, _, _)| id == "C142").unwrap();
        let chosen_order = if cattle_first {
            vec![cattle, crier]
        } else {
            vec![crier, cattle]
        };
        let mut step = g
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
            .unwrap();
        for choose_cattle in [cattle_first, !cattle_first] {
            let Transition::Paused(decision) = step else {
                panic!("both own effects must still pause")
            };
            let PendingKind::Custom { source_card, .. } = &decision.kind else {
                panic!("expected card decision")
            };
            assert_eq!(source_card, if choose_cattle { "B166" } else { "C142" });
            let payload = if choose_cattle {
                json!({"option":0})
            } else {
                json!({"confirmed":true})
            };
            step = g
                .resolve_pending_and_resume(PendingResolution::Custom { payload })
                .unwrap();
        }
        assert_eq!(step, Transition::Completed);
        let owner = &g.public.players[0];
        let before = &original.public.players[0];
        assert_eq!(owner.pet, Some(Animal::Cattle));
        assert_eq!(owner.supply.food + 1, before.supply.food);
        assert_eq!(owner.supply.grain, before.supply.grain + 2);
        assert_eq!(owner.supply.vegetable, before.supply.vegetable + 1);
        for (before, after) in original
            .public
            .players
            .iter()
            .zip(&g.public.players)
            .skip(1)
        {
            assert_eq!(after.supply.grain, before.supply.grain + 1);
        }
        let save = g.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}

#[test]
fn b166_web_purchase_on_last_worker_uses_the_selected_cow_in_harvest_preview() {
    let mut g = owner_at_grain_seeds();
    for _ in 0..32 {
        if g.public.round == 4 && g.public.active_player == 0 && g.will_harvest_after_work() {
            break;
        }
        let legal = g.legal_spaces();
        let mut spaces = vec![
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::Hollow,
            Space::ResourceMarket,
            Space::ReedBank,
            Space::ClayPit,
            Space::Grove,
            Space::Copse,
        ];
        if g.public.round == 3 && g.public.active_player == 1 {
            spaces.insert(0, Space::MeetingPlace);
        }
        let space = spaces
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap();
        g.apply(work(space)).unwrap();
    }
    assert_eq!((g.public.round, g.public.active_player), (4, 0));
    assert!(g.will_harvest_after_work());
    let mut session = Session::new(g.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&g.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    session
        .play(&json!({"space":"grain_seeds","detail":"None"}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "b166_cattle_purchase");
    let id = offer["decision_id"].as_u64().unwrap();
    for option in [json!(0), json!(null)] {
        let mut choice = session.clone();
        choice
            .resolve_decision(&json!({"decision_id":id,"option":option}))
            .unwrap();
        assert!(choice.view()["decision"].is_null());
        assert!(choice.view()["harvest"].is_object());
    }
}

#[test]
fn b166_web_order_preserves_c142_and_does_not_commit_until_both_answered() {
    let original = dealt_owner(true);
    for cattle_first in [false, true] {
        let mut session = Session::new(original.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&original.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        session
            .play(&json!({"space":"grain_seeds","detail":"None"}))
            .unwrap();
        assert!(session.export_save().is_err());
        let order = session.view()["decision"].clone();
        assert_eq!(order["type"], "b166_trigger_order");
        let first = order["cards"]
            .as_array()
            .unwrap()
            .iter()
            .position(|source| source == if cattle_first { "B166" } else { "C142" })
            .unwrap();
        session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"first":first}))
            .unwrap();
        assert!(session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"first":first}))
            .is_err());
        let mut cancelled = session.clone();
        let staged = cancelled.view()["decision"].clone();
        cancelled
            .resolve_decision(&json!({"decision_id":staged["decision_id"],"cancel":true}))
            .unwrap();
        assert_eq!(cancelled.export_save().unwrap()["game"], wrapper["game"]);
        for cattle in [cattle_first, !cattle_first] {
            let offer = session.view()["decision"].clone();
            let id = &offer["decision_id"];
            if cattle {
                assert_eq!(offer["type"], "b166_cattle_purchase");
                session
                    .resolve_decision(&json!({"decision_id":id,"option":0}))
                    .unwrap();
            } else {
                assert_eq!(offer["type"], "b166_c142_choice");
                session
                    .resolve_decision(&json!({"decision_id":id,"confirmed":true}))
                    .unwrap();
            }
        }
        let save = session.export_save().unwrap();
        let game = Game::load_json(&save["game"].to_string()).unwrap();
        assert_eq!(game.public.players[0].pet, Some(Animal::Cattle));
        assert_eq!(game.public.players[0].supply.grain, 2);
        assert_eq!(game.public.players[0].supply.vegetable, 1);
    }
}

#[test]
fn b166_and_c142_continue_from_final_worker_through_web_harvest() {
    use agricola_re_ai::{breeding::BreedingPlan, harvest::FeedingPlan};
    let mut original = dealt_owner(true);
    for _ in 0..32 {
        if original.public.round == 4
            && original.public.active_player == 0
            && original.will_harvest_after_work()
        {
            break;
        }
        let legal = original.legal_spaces();
        let mut spaces = vec![
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::Hollow,
            Space::ResourceMarket,
            Space::ReedBank,
            Space::ClayPit,
            Space::Grove,
            Space::Copse,
        ];
        if original.public.round == 3 && original.public.active_player == 1 {
            spaces.insert(0, Space::MeetingPlace);
        }
        original
            .apply(work(
                spaces
                    .into_iter()
                    .find(|space| legal.contains(space))
                    .unwrap(),
            ))
            .unwrap();
    }
    assert_eq!(
        (original.public.round, original.public.active_player),
        (4, 0)
    );
    assert!(original.will_harvest_after_work());

    for cattle_first in [false, true] {
        let mut session = Session::new(original.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&original.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        session
            .play(&json!({"space":"grain_seeds","detail":"None"}))
            .unwrap();
        let order = session.view()["decision"].clone();
        assert_eq!(order["type"], "b166_trigger_order");
        let first = order["cards"]
            .as_array()
            .unwrap()
            .iter()
            .position(|source| source == if cattle_first { "B166" } else { "C142" })
            .unwrap();
        session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"first":first}))
            .unwrap();
        for cattle in [cattle_first, !cattle_first] {
            let offer = session.view()["decision"].clone();
            let id = &offer["decision_id"];
            if cattle {
                assert_eq!(offer["type"], "b166_cattle_purchase");
                session
                    .resolve_decision(&json!({"decision_id":id,"option":0}))
                    .unwrap();
            } else {
                assert_eq!(offer["type"], "b166_c142_choice");
                session
                    .resolve_decision(&json!({"decision_id":id,"confirmed":true}))
                    .unwrap();
            }
        }
        assert!(session.view()["decision"].is_null());
        assert!(
            session.export_save().is_err(),
            "the answers must not be lost before harvest"
        );
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        session
            .harvest(&json!({"breeding":BreedingPlan { births: vec![], before_birth: None, e090_plows: 0, d115_sows: vec![] }}))
            .unwrap();
        let save = session.export_save().unwrap();
        let game = Game::load_json(&save["game"].to_string()).unwrap();
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].pet, Some(Animal::Cattle));
        assert_eq!(game.public.players[0].supply.vegetable, 1);
    }
}

#[test]
fn b166_web_presents_greengrocer_and_preserves_all_three_grain_effects() {
    for with_crier in [false, true] {
        let original = dealt_with_grain_effects(with_crier, true);
        let mut session = Session::new(original.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&original.save_json().unwrap()).unwrap();
        session.import_save(&wrapper).unwrap();
        session
            .play(&json!({"space":"grain_seeds","detail":"None"}))
            .unwrap();
        let order = session.view()["decision"].clone();
        assert_eq!(order["type"], "b166_trigger_order");
        let cards = order["cards"].as_array().unwrap();
        assert_eq!(cards.len(), if with_crier { 3 } else { 2 });
        let mut choices: Vec<_> = ["B142", "B166", "C142"]
            .into_iter()
            .filter_map(|card| cards.iter().position(|id| id.as_str() == Some(card)))
            .collect();
        assert_eq!(choices.len(), cards.len());
        let correct = choices.clone();
        choices[1] = choices[0];
        assert!(session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"order":choices}))
            .is_err());
        assert_eq!(session.view()["decision"], order);
        session
            .resolve_decision(&json!({"decision_id":order["decision_id"],"order":correct}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b166_cattle_purchase");
        session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"option":0}))
            .unwrap();
        if with_crier {
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "b166_c142_choice");
            session
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"confirmed":true}))
                .unwrap();
        }
        let saved = session.export_save().unwrap()["game"].to_string();
        let replay = Game::load_json(&saved).unwrap();
        let owner = &replay.public.players[0];
        assert_eq!(owner.pet, Some(Animal::Cattle));
        assert_eq!(owner.supply.vegetable, 1 + u32::from(with_crier));
        assert_eq!(owner.supply.grain, 1 + u32::from(with_crier));
    }
}

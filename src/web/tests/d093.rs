use super::*;

fn d093_real_web_before_second_r4_worker(start: usize) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    use crate::model::{Animal, RoundCard};

    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D093");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=128)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                start,
            )
            .unwrap();
            game.public
                .revealed
                .contains(&RoundCard::SheepMarket)
                .then_some(game)
        })
        .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        if start == 1 {
            work(&mut game, 1, Space::Forest, Detail::None);
        }
        if round == 1 {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D093".into(),
                },
            );
        } else {
            work(&mut game, 0, Space::Fishing, Detail::None);
        }
        if start == 0 {
            work(&mut game, 1, Space::Forest, Detail::None);
        } else {
            work(&mut game, 1, Space::ClayPit, Detail::None);
        }
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        if start == 0 {
            work(&mut game, 1, Space::ClayPit, Detail::None);
        }
    }
    assert_eq!(game.public.round, 4);
    if start == 1 {
        work(&mut game, 1, Space::Forest, Detail::None);
    }
    work(
        &mut game,
        0,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 3,
            to_cards: vec![],
        }),
    );
    work(
        &mut game,
        1,
        if start == 1 {
            Space::ClayPit
        } else {
            Space::Forest
        },
        Detail::None,
    );
    game
}

#[test]
fn d093_real_web_nonfinal_live_offer_survives_native_save() {
    use crate::model::Animal;

    let game = d093_real_web_before_second_r4_worker(0);
    assert!(!game.will_harvest_after_work());
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    assert!(session.pending.is_none());
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d093_return_placed_person_home");
    let saved = session.export_save().unwrap();
    let mut replay = Session::new(session.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.view()["decision"], offer);
    replay
        .resolve_decision(
            &json!({"decision_id":offer["decision_id"],"return_space":Space::SheepMarket}),
        )
        .unwrap();
    assert_eq!(replay.game.public.round, 4);
    assert_eq!(replay.game.public.active_player, 0);
    assert_eq!(replay.game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(replay.game.public.workers_placed[0], 1);
}

#[test]
fn d093_real_web_last_worker_return_reopens_work_or_declines_into_manual_harvest() {
    use crate::model::Animal;

    let game = d093_real_web_before_second_r4_worker(1);
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.active_player, 0);
    let before = game.public.players[0].supply.food;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d093_return_placed_person_home");
    assert_eq!(offer["candidates"], json!([Space::SheepMarket]));
    let id = offer["decision_id"].as_u64().unwrap();
    for invalid in [
        json!({"decision_id":id+1,"return_space":Space::SheepMarket}),
        json!({"decision_id":id,"return_space":Space::Forest}),
        json!({"decision_id":id}),
    ] {
        assert!(session.resolve_decision(&invalid).is_err());
        assert_eq!(session.view()["decision"], offer);
    }
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id":id,"return_space":null}))
        .unwrap();
    assert_eq!(declined.view()["harvest"]["phase"], "feeding");
    assert_eq!(
        declined.view()["harvest"]["preview"]["players"][0]["supply"]["food"],
        before + 2
    );
    let mut accepted = session;
    accepted
        .resolve_decision(&json!({"decision_id":id,"return_space":Space::SheepMarket}))
        .unwrap();
    assert_eq!(accepted.game.public.round, 4);
    assert_eq!(accepted.game.public.active_player, 0);
    assert!(accepted.pending.is_none());
    assert!(!accepted.game.public.used.contains(&Space::SheepMarket));
    assert_eq!(accepted.game.public.workers_placed[0], 1);
    let owner = &accepted.game.public.players[0];
    assert_eq!(owner.supply.food, before);
    assert_eq!(owner.animal_count(Animal::Sheep), 0);
    let saved = accepted.export_save().unwrap();
    let mut replay = Session::new(accepted.game.config.clone()).unwrap();
    replay.import_save(&saved).unwrap();
    assert_eq!(replay.game.public, accepted.game.public);
    accepted
        .play(&json!({"space":Space::Fishing,"detail":Detail::None}))
        .unwrap();
    assert_eq!(accepted.view()["harvest"]["phase"], "feeding");
    for branch in [&mut declined, &mut accepted] {
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &branch.pending else {
            panic!("ordinary manual breeding must follow");
        };
        let preview = action.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&preview.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        let saved = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&saved).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}

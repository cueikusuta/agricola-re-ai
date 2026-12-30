use super::*;

fn after_worker_web_game(card_id: &str) -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 2,
        seed: 17,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    assert!(
        set.definition(card_id).is_some(),
        "{card_id} must be registered in the game pool"
    );
    let kind_of = set.definition(card_id).unwrap().kind;
    let mut hands = vec![vec![card_id.to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != card_id);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == kind_of { 6 } else { 7 };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

fn play_minor_and_work(session: &mut Session, card_id: &str, space: Space) {
    use crate::engine::Detail;

    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: card_id.to_owned() }
        }))
        .unwrap();
    assert!(
        session.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == card_id),
        "{card_id} must be in the owner's played area"
    );
    assert_eq!(session.game.public.active_player, 0);
    session
        .play(&json!({"space": space, "detail": Detail::None}))
        .unwrap();
}

#[test]
fn b017_web_offers_and_applies_the_optional_paid_plow_after_forest() {
    use crate::model::Tile;

    let mut game = after_worker_web_game("B017");
    game.public.players[0].supply.wood = 3;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    play_minor_and_work(&mut session, "B017", Space::Forest);

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "after_worker_optional");
    assert_eq!(decision["source_card"], "B017");
    assert_eq!(decision["action"], "spend_plow_field");
    assert_eq!(decision["cost_good"], "wood");
    assert_eq!(decision["cost_amount"], 2);
    assert_eq!(decision["plow"], 1);
    let id = decision["decision_id"].as_u64().unwrap();

    let before = session.game.public.players[0].clone();
    let fields_before = before
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "confirmed": true}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "confirmed": "yes"}))
        .is_err());
    assert_eq!(session.view()["decision"], decision);

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    let after_decline = &declined.game.public.players[0];
    assert_eq!(after_decline.supply.wood, before.supply.wood);
    assert_eq!(
        after_decline
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
            .count(),
        fields_before
    );
    assert!(!declined.game.has_pending());

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    let after = &session.game.public.players[0];
    assert_eq!(after.supply.wood, before.supply.wood - 2);
    assert_eq!(
        after
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
            .count(),
        fields_before + 1
    );
    assert!(!session.game.has_pending());
    // A stale decision id is refused after the answer is applied.
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .is_err());
}

#[test]
fn b060_web_offers_and_applies_the_optional_scheduled_food_after_fishing() {
    use crate::model::Good;

    let mut game = after_worker_web_game("B060");
    game.public.players[0].supply.grain = 2;
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    play_minor_and_work(&mut session, "B060", Space::Fishing);

    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "after_worker_optional");
    assert_eq!(decision["source_card"], "B060");
    assert_eq!(decision["action"], "pay_to_schedule_food");
    assert_eq!(decision["cost_good"], "grain");
    assert_eq!(decision["cost_amount"], 1);
    assert_eq!(decision["rounds"], 6);
    let id = decision["decision_id"].as_u64().unwrap();

    let round = session.game.public.round;
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    assert_eq!(declined.game.public.players[0].supply.get(Good::Grain), 2);
    assert!(
        (round + 1..=round + 6).all(|target| !declined
            .game
            .delayed_well
            .get(&target)
            .is_some_and(|seats| seats.contains(&0))),
        "declining places no food on future round spaces"
    );

    let food_before = session.game.public.players[0].supply.get(Good::Food);
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(
        session.game.public.round,
        round + 1,
        "resolving the last placement ends the round"
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        food_before + 1,
        "the scheduled food for the round that just started is paid out"
    );
    for target in round + 2..=round + 6 {
        assert!(
            session
                .game
                .delayed_well
                .get(&target)
                .is_some_and(|seats| seats.contains(&0)),
            "round {target} keeps one scheduled food"
        );
    }
    assert!(!session.game.has_pending());
}

#[test]
fn c003_web_offers_the_optional_extra_placement_when_playing_the_minor() {
    use crate::engine::Detail;

    let game = after_worker_web_game("C003");
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::MeetingPlace,
            "detail": Detail::PlayMinor { card_id: "C003".into() }
        }))
        .unwrap();
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c003_extra_placement");
    assert_eq!(decision["source_card"], "C003");
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "confirmed": true}))
        .is_err());

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    assert!(!declined.game.has_pending());
    assert!(declined.game.cards.hands[1]
        .iter()
        .any(|card| card == "C003"));
    assert!(!declined.game.cards.hands[0]
        .iter()
        .any(|card| card == "C003"));

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    assert!(!session.game.has_pending());
    assert!(session.game.cards.hands[1]
        .iter()
        .any(|card| card == "C003"));
    assert_eq!(session.game.public.active_player, 0);
    assert!(
        session.game.public.workers_placed[0] < session.game.public.work_quota[0],
        "the confirmed offer leaves the owner an immediate placement"
    );
}

fn after_worker_web_game_3p(card_id: &str) -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 3,
        seed: 147,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(3, true);
    assert!(
        set.definition(card_id).is_some(),
        "{card_id} must be registered in the 3-player pool"
    );
    let kind_of = set.definition(card_id).unwrap().kind;
    let mut hands = vec![vec![card_id.to_owned()], Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != card_id);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == kind_of { 6 } else { 7 };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

#[test]
fn a147_web_final_worker_purchase_uses_public_offer_id() {
    use crate::engine::{AnimalPlan, Detail};
    use crate::model::{Good, RoundCard};

    let mut game = after_worker_web_game_3p("A147");
    game.cards.hands[0].retain(|id| id != "A147");
    game.public.players[0].played_cards.push("A147".into());
    game.public.players[0].supply.set(Good::Food, 5);
    game.public.round = 4;
    game.public.work_quota = vec![1, 1, 1];
    game.public.workers_placed = vec![0, 1, 1];
    game.public.active_player = 0;
    if !game.public.revealed.contains(&RoundCard::SheepMarket) {
        game.public.revealed.push(RoundCard::SheepMarket);
    }
    game.public
        .animal_accumulations
        .insert(Space::SheepMarket, 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.game.will_harvest_after_work());
    session
        .play(&json!({
            "space": Space::SheepMarket,
            "detail": Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 1,
                to_cards: vec![],
            }),
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a147_animal_purchase");
    let offer_id = offer["decision_id"].as_u64().unwrap();
    let engine_id = match &session.pending {
        Some(PendingHarvest::PostWorkSequence { game, .. }) => {
            game.pending().expect("staged A147 decision").id
        }
        _ => panic!("A147 final-worker decision must stage before harvest"),
    };
    assert_ne!(
        offer_id, engine_id,
        "the published Web offer id differs from the engine pending id"
    );
    assert!(session
        .resolve_decision(&json!({"decision_id": engine_id, "option": 0}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": offer_id, "option": 99}))
        .is_err());
    assert_eq!(session.view()["decision"], offer);

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": offer_id, "option": null}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &declined.pending else {
        panic!("declining A147 must continue to feeding");
    };
    let settled = work.preview(&declined.game, None).unwrap();
    assert_eq!(settled.players[0].supply.food, 5);
    assert_eq!(settled.players[0].animal_count(Animal::Sheep), 0);

    session
        .resolve_decision(&json!({"decision_id": offer_id, "option": 0}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("buying via A147 must continue to feeding");
    };
    let settled = work.preview(&session.game, None).unwrap();
    assert_eq!(settled.players[0].supply.food, 4);
    assert_eq!(settled.players[0].animal_count(Animal::Sheep), 1);
}

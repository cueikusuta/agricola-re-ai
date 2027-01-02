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

fn after_worker_web_game_3p(card_id: &str, seed: u64, start_player: usize) -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 3,
        seed,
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
    Game::with_cards_and_hands_with_start_player(config, set, hands, start_player).unwrap()
}

fn a147_reached_real_r4_final_worker(seed: u64) -> Option<Game> {
    use crate::engine::{Action, Detail};
    use crate::model::RoundCard;

    let mut game = after_worker_web_game_3p("A147", seed, 1);
    let work = |game: &mut Game, space: Space, detail: Detail| {
        assert!(
            game.available_spaces().contains(&space),
            "{space:?} must be available at round {} for player {}",
            game.public.round,
            game.public.active_player
        );
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let second = if round == 1 {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A147".into(),
                },
            )
        } else {
            (Space::GrainSeeds, Detail::None)
        };
        for (index, space) in [
            Space::Forest,
            Space::ClayPit,
            Space::Lessons,
            Space::Fishing,
            Space::ReedBank,
            Space::DayLaborer,
        ]
        .into_iter()
        .enumerate()
        {
            if index == 2 {
                work(&mut game, second.0, second.1.clone());
            } else {
                work(&mut game, space, Detail::None);
            }
        }
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
    ] {
        work(&mut game, space, Detail::None);
    }
    if game.public.revealed.contains(&RoundCard::SheepMarket)
        && game
            .public
            .animal_accumulations
            .get(&Space::SheepMarket)
            .copied()
            .unwrap_or(0)
            > 0
        && game.public.active_player == 0
        && game.will_harvest_after_work()
    {
        Some(game)
    } else {
        None
    }
}

#[test]
fn a147_web_final_worker_purchase_uses_public_offer_id_and_replays_after_harvest() {
    use crate::breeding::BreedingPlan;
    use crate::engine::AnimalPlan;
    use crate::harvest::FeedingPlan;
    use crate::model::Good;

    let game = (1..=256)
        .find_map(a147_reached_real_r4_final_worker)
        .expect("a standard 3-player deal reaches a real round-4 final worker on the Sheep Market");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A147"));
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    let food_before = game.public.players[0].supply.get(Good::Food);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::SheepMarket,
            "detail": Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: sheep,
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
        panic!("declining A147 must continue to manual feeding");
    };
    let preview = work.preview(&declined.game, None).unwrap();
    assert_eq!(preview.players[0].supply.food, food_before);
    assert_eq!(preview.players[0].animal_count(Animal::Sheep), 0);

    session
        .resolve_decision(&json!({"decision_id": offer_id, "option": 0}))
        .unwrap();
    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("buying via A147 must continue to manual feeding");
    };
    let preview = work.preview(&session.game, None).unwrap();
    let purchase_food = preview.players[0].supply.food;
    assert_eq!(purchase_food, food_before - 1);
    assert_eq!(preview.players[0].animal_count(Animal::Sheep), 1);
    session
        .harvest(&json!({"feeding": FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual feeding must lead to ordinary breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding": BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    assert!(!session.game.has_pending());
    assert_eq!(
        session.game.public.players[0].supply.food,
        purchase_food - 4
    );
    assert_eq!(
        session.game.public.players[0].animal_count(Animal::Sheep),
        1
    );
    let save = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).unwrap();
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    assert_eq!(
        restored.game.public.players[0].supply.food,
        purchase_food - 4,
        "save and restore must not charge the purchase twice"
    );
    assert_eq!(
        restored.game.public.players[0].animal_count(Animal::Sheep),
        1
    );
    assert!(restored.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A147"));
}

// C022 籠椅子 (Basket Chair): the printed optional move of the first person
// placed this work phase onto the card, plus the immediate placement that
// follows it. The tests drive the real Session route (`play` / `view` /
// `resolve_decision`) so a Web answer is settled by the engine's own resume,
// exactly as the browser does it.

fn c022_hosted_workers(game: &Game, player: usize) -> usize {
    game.public
        .round_placement_history
        .card_hosted_workers
        .iter()
        .filter(|worker| worker.player == player && worker.card_id == "C022")
        .count()
}

fn c022_place(game: &mut Game, space: Space) {
    use crate::engine::{Action, Detail};

    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn c022_web_session() -> Session {
    use crate::engine::{Action, Detail};

    let mut game = c022_dealt_game();
    // Gather six wood and two reed, build a room, then grow once all
    // stage-two spaces are open. Seat 1 keeps the starting player token.
    for round in 1..=7 {
        assert_eq!(game.public.round, round);
        c022_place(&mut game, Space::Fishing);
        match round {
            1 | 2 => c022_place(&mut game, Space::Forest),
            3 => {
                let cell = game.detail_hints(Space::FarmExpansion).room_cells[0];
                game.apply(Action {
                    space: Space::FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![cell],
                        stables: vec![],
                    },
                })
                .unwrap();
            }
            _ => c022_place(&mut game, Space::ReedBank),
        }
        c022_place(&mut game, Space::ClayPit);
        let last = match round {
            1 | 2 => Space::ReedBank,
            7 => Space::FamilyGrowthWithRoom,
            _ => Space::DayLaborer,
        };
        c022_place(&mut game, last);
    }
    assert_eq!(game.public.round, 8);
    assert_eq!(game.public.work_quota[0], 3);
    for space in [Space::Fishing, Space::Forest, Space::ClayPit] {
        c022_place(&mut game, space);
    }
    assert_eq!(game.public.workers_placed, vec![1, 2]);
    game.validate().unwrap();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
}

fn c022_restore(session: &Session) -> Session {
    let mut restored = session.clone();
    super::replay::assert_session_replay(&mut restored);
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    restored
}

// Play C022 with the owner's current person on whichever minor-improvement
// space is free (both are "Major or Minor Improvement" spaces).
fn c022_web_play(session: &mut Session) -> Space {
    use crate::engine::Detail;

    let legal = session.game.legal_spaces();
    for space in [Space::MeetingPlace, Space::MajorImprovement] {
        if legal.contains(&space) {
            session
                .play(&json!({
                    "space": space,
                    "detail": Detail::PlayMinor { card_id: "C022".into() }
                }))
                .unwrap();
            return space;
        }
    }
    panic!("no minor-improvement space is free for C022");
}

// A plain filler placement for the owner's immediate extra person.
fn c022_web_filler(session: &mut Session) -> Space {
    use crate::engine::Detail;

    let legal = session.game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::ClayPit,
        Space::ReedBank,
        Space::Forest,
        Space::GrainSeeds,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("a filler space stays legal for the extra person");
    session
        .play(&json!({"space": space, "detail": Detail::None}))
        .unwrap();
    space
}

fn c022_web_open_offer(session: &mut Session) -> (Space, u64) {
    assert_eq!(session.game.public.active_player, 0);
    let played_at = c022_web_play(session);
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c022_first_person");
    assert_eq!(decision["source_card"], "C022");
    assert_eq!(decision["player"], 0);
    assert_eq!(
        decision["from_space"],
        json!("forest"),
        "the offer names the first person's place"
    );
    let id = decision["decision_id"]
        .as_u64()
        .expect("the offer has a decision id");
    (played_at, id)
}

#[test]
fn c022_web_offers_the_move_and_a_decline_keeps_the_placement() {
    let mut session = c022_web_session();
    let (played_at, id) = c022_web_open_offer(&mut session);

    // A stale id and a non-boolean answer are refused and keep the offer.
    assert!(
        session
            .resolve_decision(&json!({"decision_id": id + 1, "confirmed": true}))
            .is_err(),
        "a stale decision id is refused"
    );
    assert!(
        session
            .resolve_decision(&json!({"decision_id": id, "confirmed": "yes"}))
            .is_err(),
        "a non-boolean answer is refused"
    );
    assert_eq!(
        session.view()["decision"]["decision_id"],
        json!(id),
        "a refused answer leaves the same offer on screen"
    );

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    assert!(!session.game.has_pending());
    assert_eq!(c022_hosted_workers(&session.game, 0), 0);
    assert!(
        session.game.public.used.contains(&Space::Forest),
        "the first person keeps its space"
    );
    assert_eq!(
        session.game.public.space_occupants.get(&Space::Forest),
        Some(&1)
    );
    assert!(session.game.public.used_by_player[0].contains(&Space::Forest));
    assert_eq!(
        session.game.public.workers_placed,
        vec![2, 2],
        "the first person and the C022 space hold the owner's two persons"
    );
    assert_eq!(
        session.view()["public"]["active_player"],
        json!(0),
        "the decline leaves the owner's remaining person"
    );
    assert!(session.view()["legal"]
        .as_array()
        .is_some_and(|legal| !legal.is_empty()));
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "C022"));
    assert!(session.game.public.used.contains(&played_at));
    let mut restored = c022_restore(&session);
    c022_web_filler(&mut restored);
    assert_eq!(restored.game.public.round, 9);
    c022_restore(&restored);
}

#[test]
fn c022_web_confirm_moves_only_the_first_person_and_adds_a_placement() {
    let mut session = c022_web_session();
    let (played_at, id) = c022_web_open_offer(&mut session);

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    assert!(!session.game.has_pending(), "the offer is consumed");
    assert_eq!(
        session.game.public.active_player, 0,
        "the owner keeps the turn for the immediate placement"
    );
    assert_eq!(
        session.game.public.workers_placed,
        vec![2, 2],
        "only the first person moved onto the card"
    );
    assert_eq!(c022_hosted_workers(&session.game, 0), 1);
    assert!(
        !session.game.public.used.contains(&Space::Forest),
        "the first person's space is vacated"
    );
    assert_eq!(
        session.game.public.space_occupants.get(&Space::Forest),
        None
    );
    assert!(!session.game.public.used_by_player[0].contains(&Space::Forest));
    assert!(session.game.public.used.contains(&played_at));
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "C022"));
    assert!(
        !session.game.legal_spaces().is_empty(),
        "the immediate placement is legal"
    );

    let mut restored = c022_restore(&session);
    assert_eq!(c022_hosted_workers(&restored.game, 0), 1);

    // The immediate placement is an ordinary move and closes the work phase.
    assert_eq!(
        c022_web_filler(&mut session),
        c022_web_filler(&mut restored)
    );
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    c022_restore(&session);
    assert_eq!(
        session.game.public.round, 9,
        "the extra placement finished the round"
    );
    assert_eq!(
        c022_hosted_workers(&session.game, 0),
        0,
        "the hosted person comes home with the round"
    );
}

#[test]
fn c022_web_rejects_a_foreign_seat_offer_and_shows_no_decision() {
    let mut session = c022_web_session();
    let (_, id) = c022_web_open_offer(&mut session);
    let mut foreign = session.clone();
    if let Some(pending) = foreign.game.pending_mut() {
        pending.player = 1;
    }
    assert_eq!(
        foreign.view()["decision"],
        Value::Null,
        "another seat's offer is never shown to this seat"
    );
    assert!(foreign
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .is_err());
    assert!(foreign
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .is_err());
}

fn c022_dealt_game() -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 2,
        seed: 17,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["C022".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        // A drafted hand holds seven occupations and seven minor improvements;
        // C022 already fills one of the owner's minor slots.
        let owner_count = if kind == CardKind::Occupation { 7 } else { 6 };
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C022");
        hands[0].extend(pool.by_ref().take(owner_count).map(|card| card.id.clone()));
        hands[1].extend(pool.by_ref().take(7).map(|card| card.id.clone()));
    }
    // Seat 1 starts until the owner takes Meeting Place.
    Game::with_cards_and_hands_with_start_player(config, set, hands, 1).unwrap()
}

#[test]
fn c022_web_first_placement_on_meeting_place_has_no_move_to_accept() {
    let mut game = c022_dealt_game();
    for space in [
        Space::Fishing,
        Space::ReedBank,
        Space::Forest,
        Space::DayLaborer,
        Space::Fishing,
    ] {
        c022_place(&mut game, space);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.workers_placed, vec![0, 1]);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;

    assert_eq!(c022_web_play(&mut session), Space::MeetingPlace);
    assert!(session.view()["decision"].is_null());
    assert!(!session.game.has_pending());
    let public = &session.game.public;
    assert!(public.players[0].played_cards.iter().any(|id| id == "C022"));
    assert_eq!(public.workers_placed[0], 1);
    assert!(public.used.contains(&Space::MeetingPlace));
    assert_eq!(c022_hosted_workers(&session.game, 0), 0);
    c022_restore(&session);
}

#[test]
fn c022_web_last_placement_of_a_harvest_round_moves_the_person_and_feeds() {
    let mut game = c022_dealt_game();
    for _ in 1..=3 {
        for space in [
            Space::Fishing,
            Space::ReedBank,
            Space::Forest,
            Space::DayLaborer,
        ] {
            c022_place(&mut game, space);
        }
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        c022_place(&mut game, space);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.workers_placed, vec![1, 2]);
    assert!(game.will_harvest_after_work());

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let played_at = c022_web_play(&mut session);
    assert_eq!(played_at, Space::MeetingPlace);
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c022_first_person");
    assert_eq!(decision["from_space"], json!("clay_pit"));
    let id = decision["decision_id"].as_u64().unwrap();

    let food = session.game.public.players[0].supply.food;
    let reed = session.game.public.players[0].supply.reed;
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id": id, "confirmed": confirmed}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("the final placement must lead to feeding");
        };
        // Replay the staged answers before returning home. The committed
        // game still holds the anchor preceding the final placement.
        let trial = work.final_work_projection(&branch.game).unwrap();
        assert_eq!(trial.public.workers_placed, vec![2, 2]);
        assert_eq!(c022_hosted_workers(&trial, 0), usize::from(confirmed));
        assert_eq!(trial.public.used.contains(&Space::ClayPit), !confirmed);
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        assert_eq!(branch.view()["harvest"]["preview"], json!(preview));
        assert_eq!(preview.players[0].supply.reed, reed - 1);
        assert_eq!(
            preview
                .round_placement_history
                .returned_card_workers
                .iter()
                .any(|worker| worker.player == 0 && worker.card_id == "C022"),
            confirmed
        );

        branch
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("feeding must lead to breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding": BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(c022_hosted_workers(&branch.game, 0), 0);
        assert_eq!(branch.game.public.workers_placed, vec![0, 0]);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.food, food - 4);
        assert_eq!(owner.supply.reed, reed - 1);
        assert!(owner.played_cards.iter().any(|card| card == "C022"));
        c022_restore(&branch);
    }
}

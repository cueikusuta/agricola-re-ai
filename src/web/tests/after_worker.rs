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
// follows it. The tests drive the real Session path (`play` / `view` /
// `resolve_decision`) so a Web answer is settled by the engine's resume.
fn c022_hosted_workers(game: &Game, player: usize) -> usize {
    game.public
        .round_placement_history
        .card_hosted_workers
        .iter()
        .filter(|worker| worker.player == player && worker.card_id == "C022")
        .count()
}

fn c022_web_game(card_id: &str, family: u8) -> Game {
    let mut game = after_worker_web_game(card_id);
    game.public.players[0].family = family;
    game.public.work_quota[0] = family;
    game.public.players[0].supply.reed = 2;
    game
}

// Play C022 with the owner's current person on whichever minor-improvement
// space the CPU seats left free (both are "Major or Minor Improvement").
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
    .expect("a filler space must stay legal for the extra person");
    session
        .play(&json!({"space": space, "detail": Detail::None}))
        .unwrap();
    space
}

#[test]
fn c022_web_offers_the_first_person_move_and_the_immediate_placement() {
    use crate::engine::Detail;

    // A third household member keeps the round alive after the answer, so the
    // host/time bookkeeping of the confirm is observable before the round ends.
    let game = c022_web_game("C022", 3);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;

    // The first person of the work phase goes to Forest before C022 is played.
    session
        .play(&json!({"space": Space::Forest, "detail": Detail::None}))
        .unwrap();
    assert_eq!(
        session.game.public.active_player, 0,
        "the CPU seat acts in between the owner's turns"
    );
    assert_eq!(
        session
            .game
            .public
            .round_placement_history
            .player_placement_count(0),
        1
    );

    let _played_at = c022_web_play(&mut session);
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c022_first_person");
    assert_eq!(decision["source_card"], "C022");
    assert_eq!(decision["player"], 0);
    assert_eq!(
        decision["from_space"],
        json!("forest"),
        "the offer names the first person's space"
    );
    let id = decision["decision_id"].as_u64().unwrap();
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
        session.view()["decision"],
        decision,
        "a refused answer leaves the same offer on screen"
    );

    // Decline: the first person stays on Forest and nothing is hosted.
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    assert!(!declined.game.has_pending());
    assert_eq!(c022_hosted_workers(&declined.game, 0), 0);
    assert!(declined.game.public.used.contains(&Space::Forest));
    assert_eq!(
        declined.game.public.space_occupants.get(&Space::Forest),
        Some(&1),
        "the declined offer keeps the first person on its space"
    );
    assert!(declined.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "C022"));

    // Confirm: only the first person moves onto the card, its space is
    // vacated, and the owner places again immediately.
    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    assert!(!session.game.has_pending());
    assert_eq!(c022_hosted_workers(&session.game, 0), 1);
    assert!(
        !session.game.public.used.contains(&Space::Forest),
        "the origin space is vacated"
    );
    assert_eq!(
        session.game.public.space_occupants.get(&Space::Forest),
        None
    );
    assert!(!session.game.public.used_by_player[0].contains(&Space::Forest));
    assert!(session.game.public.used.contains(&Space::MeetingPlace));
    assert_eq!(session.game.public.workers_placed[0], 2);
    assert_eq!(session.game.public.work_quota[0], 3);
    assert_eq!(
        session.game.public.active_player, 0,
        "the confirmed offer leaves the owner an immediate placement"
    );
    assert!(!session.game.legal_spaces().is_empty());
    assert!(
        session
            .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
            .is_err(),
        "the answered offer cannot be replayed"
    );

    // The immediate placement is an ordinary legal move; finishing the last
    // person ends the round and returns the card-hosted worker home.
    c022_web_filler(&mut session);
    assert_eq!(session.game.public.round, 2, "the round finished normally");
    assert_eq!(
        c022_hosted_workers(&session.game, 0),
        0,
        "the hosted person returns home at the end of the round"
    );
    assert_eq!(session.game.public.workers_placed, vec![0, 0]);
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "C022"));

    // Canonical save → restore → replay keeps the settle identical.
    let save = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).unwrap();
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
}

#[test]
fn c022_web_rejects_a_foreign_seat_offer_and_shows_no_decision() {
    use crate::engine::Detail;

    let game = c022_web_game("C022", 3);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Forest, "detail": Detail::None}))
        .unwrap();
    c022_web_play(&mut session);
    let id = session.view()["decision"]["decision_id"]
        .as_u64()
        .expect("the owner sees the C022 offer");

    // The offer belongs to the owner: another seat cannot answer it, and the
    // owner's view is the only one that renders it.
    let mut foreign = session.clone();
    let mut pending = foreign.game.pending().unwrap().clone();
    pending.player = 1;
    foreign.game.pending = Some(pending);
    assert!(
        foreign.view()["decision"]["type"] != json!("c022_first_person"),
        "a foreign-seat offer is never presented as the human's decision"
    );
    assert!(foreign
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .is_err());
    assert_eq!(c022_hosted_workers(&foreign.game, 0), 0);
}

// C022 at the end of a harvest round: the owner's last placement of the round
// still resolves the offer, feeds, and brings the card-hosted person home.
fn c022_harvest_boundary_game() -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 2,
        seed: 17,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["C022".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C022");
        hands[0].extend(pool.by_ref().take(6).map(|card| card.id.clone()));
        hands[1].extend(pool.by_ref().take(7).map(|card| card.id.clone()));
    }
    // Seat 1 starts every round in this fixture, so seat 0 places last.
    Game::with_cards_and_hands_with_start_player(config, set, hands, 1).unwrap()
}

#[test]
fn c022_web_last_placement_of_a_harvest_round_moves_the_person_and_feeds() {
    use crate::engine::{Action, Detail};

    let mut game = c022_harvest_boundary_game();
    game.public.players[0].supply.reed = 2;
    game.public.players[0].supply.food = 20;
    let plain = |space| Action {
        space,
        detail: Detail::None,
    };
    // Rounds 1-3 use four accumulation spaces in the fixed seat order 1,0,1,0.
    for _ in 1..=3 {
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ] {
            game.apply(plain(space)).unwrap();
        }
    }
    assert_eq!(game.public.round, 4);
    // Round 4: seat 1's two placements, then the owner's first person.
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        game.apply(plain(space)).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.workers_placed, vec![1, 2]);
    assert!(game.will_harvest_after_work());

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let played_at = c022_web_play(&mut session);
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "c022_first_person");
    assert_eq!(decision["from_space"], json!("clay_pit"));
    assert_eq!(played_at, Space::MeetingPlace);
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "confirmed": true}))
        .is_err());

    // Declining leaves the first person in place and still feeds.
    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({"decision_id": id, "confirmed": false}))
        .unwrap();
    assert_eq!(c022_hosted_workers(&declined.game, 0), 0);
    assert_eq!(declined.view()["harvest"]["phase"], "feeding");
    assert!(!declined.game.has_pending());

    session
        .resolve_decision(&json!({"decision_id": id, "confirmed": true}))
        .unwrap();
    assert!(!session.game.has_pending());
    assert_eq!(c022_hosted_workers(&session.game, 0), 1);
    assert!(
        !session.game.public.used.contains(&Space::ClayPit),
        "the first person's space is vacated at the harvest boundary too"
    );
    assert_eq!(
        session.game.public.workers_placed,
        vec![2, 2],
        "the last placement still counts and grants no extra turn"
    );
    assert_eq!(
        session.view()["harvest"]["phase"],
        "feeding",
        "the last placement of a harvest round feeds right after the offer"
    );

    session
        .harvest(&json!({ "feeding": FeedingPlan::default() }))
        .unwrap();
    assert_eq!(session.view()["harvest"]["phase"], "breeding");
    session
        .harvest(&json!({ "breeding": BreedingPlan::simple(&session.game.public.players[0]) }))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(
        c022_hosted_workers(&session.game, 0),
        0,
        "the hosted person comes home when the round ends"
    );
    assert_eq!(session.game.public.workers_placed, vec![0, 0]);
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == "C022"));

    let save = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).unwrap();
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
}

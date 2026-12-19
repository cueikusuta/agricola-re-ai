use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::PendingResolution;
use agricola_re_ai::registry::build_default_registry;

fn start(card_id: &str, players: usize) -> Game {
    start_with_second_occupation(card_id, players, None)
}

fn start_with_second_occupation(card_id: &str, players: usize, second: Option<&str>) -> Game {
    start_with_setup(card_id, players, second, 0)
}

fn start_with_setup(card_id: &str, players: usize, second: Option<&str>, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    if set.definition(card_id).is_none() {
        let registry = build_default_registry().unwrap();
        set.definitions.push(
            registry
                .get_by_external(card_id)
                .unwrap()
                .to_card_definition(),
        );
    }
    let mut hands = vec![vec![]; players];
    hands[0].push(card_id.into());
    if let Some(second) = second {
        assert!(set.definition(second).is_some());
        hands[1].push(second.into());
    }
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut defs = set.definitions.iter().filter(|card| {
            card.kind == kind && card.id != card_id && Some(card.id.as_str()) != second
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n =
                if (seat == 0 || (seat == 1 && second.is_some())) && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
            hand.extend(defs.by_ref().take(n).map(|card| card.id.clone()));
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
            card_id: card_id.into(),
        },
    })
    .unwrap();
    game
}

#[test]
fn a160_actual_other_player_traveling_players_triggers_printed_base_reward() {
    let mut game = start("A160", 4);
    let actor = game.public.active_player;
    assert_ne!(actor, 0);
    let before = &game.public.players[0].supply;
    let (food, wood) = (before.food, before.wood);
    let offered = game.public.accumulations[&Space::TravelingPlayers];
    let actor_food = game.public.players[actor].supply.food;
    game.apply_with_decisions(Action {
        space: Space::TravelingPlayers,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[actor].supply.food, actor_food + offered);
    let after = &game.public.players[0].supply;
    assert_eq!((after.food, after.wood), (food + 1, wood + 1), "other player used Traveling Players; owner should get the mandatory 1 food and 1 wood before the optional purchase");
    assert_eq!(game.pending().unwrap().player, 0);
    assert_crop_choices(&game, food + 1, false);
}

#[test]
fn a142_affordable_owner_retains_the_printed_free_grain_choice() {
    let mut game = start("A142", 4);
    while game.public.round < 2 {
        let available = game.available_spaces();
        let space = [
            Space::DayLaborer,
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
            Space::Grove,
            Space::TravelingPlayers,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.accumulations[&Space::ReedBank] >= 2);
    let before = game.public.players[0].supply.food;
    assert!(before >= 2);
    game.apply_with_decisions(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    assert!(
        game.has_pending(),
        "A142 should let the owner choose grain rather than automatically buying"
    );
    assert_eq!(game.public.players[0].supply.food, before);
    assert_crop_choices(&game, before, true);
}

fn assert_crop_choices(game: &Game, before_food: u32, grain_on_no: bool) {
    let saved = game.save_json().unwrap();
    for buy in [false, true] {
        let mut branch = Game::load_json(&saved).unwrap();
        branch
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"buy_vegetable":buy}),
            })
            .unwrap();
        let supply = &branch.public.players[0].supply;
        assert_eq!(supply.food, before_food - if buy { 2 } else { 0 });
        assert_eq!(supply.grain, u32::from(!buy && grain_on_no));
        assert_eq!(supply.vegetable, u32::from(buy));
        let final_save = branch.save_json().unwrap();
        assert_eq!(
            Game::load_json(&final_save).unwrap().save_json().unwrap(),
            final_save
        );
    }
}
#[test]
fn a147_ordinary_markets_owner_purchase_or_decline() {
    use agricola_re_ai::{
        engine::AnimalPlan,
        model::Animal,
        pending::{PendingKind, PendingResolution, Transition},
    };
    for (market, kind, name) in [
        (Space::SheepMarket, Animal::Sheep, "sheep"),
        (Space::PigMarket, Animal::Boar, "boar"),
        (Space::CattleMarket, Animal::Cattle, "cattle"),
    ] {
        let mut game = start("A147", 2);
        loop {
            let available = game.available_spaces();
            if game.public.active_player == 0 && available.contains(&market) {
                break;
            }
            assert!(game.public.round <= 11, "{market:?} never revealed");
            let space = [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .unwrap();
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        let offered = game.public.animal_accumulations[&market];
        assert!(offered >= 1);
        let before = game.public.players[0].supply.food;
        assert!(before >= 1);
        // Keep temporary housing available for the purchased animal, independently
        // of whether the player can keep all the animals taken from market.
        let Transition::Paused(pending) = game
            .apply_with_decisions(Action {
                space: market,
                detail: Detail::Animals(AnimalPlan::discard_all(kind, offered)),
            })
            .unwrap()
        else {
            panic!("{market:?}: missing A147 follow-up");
        };
        assert_eq!(pending.player, 0);
        assert!(
            matches!(pending.kind, PendingKind::Custom {source_card, ..} if source_card == "A147")
        );
        let paused = game.save_json().unwrap();
        for accept in [false, true] {
            let mut branch = Game::load_json(&paused).unwrap();
            let payload = if accept {
                serde_json::json!({"animal":name})
            } else {
                serde_json::json!({"confirmed":false})
            };
            branch
                .resolve_pending_and_resume(PendingResolution::Custom { payload })
                .unwrap();
            assert_eq!(branch.public.active_player, 1);
            assert_eq!(
                branch.public.players[0].supply.food,
                before - u32::from(accept)
            );
            assert_eq!(
                branch.public.players[0].animal_count(kind),
                u32::from(accept)
            );
            assert_eq!(
                branch
                    .public
                    .animal_accumulations
                    .get(&market)
                    .copied()
                    .unwrap_or(0),
                0
            );
            let final_save = branch.save_json().unwrap();
            assert_eq!(
                Game::load_json(&final_save).unwrap().save_json().unwrap(),
                final_save
            );
        }
    }
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn a142_checks_reed_pile_and_awards_the_other_seat_only() {
    let mut early = start("A142", 4);
    assert_eq!(early.public.accumulations[&Space::ReedBank], 1);
    early.apply_with_decisions(work(Space::ReedBank)).unwrap();
    assert!(early.pending().is_none());

    let mut game = start("A142", 4);
    while game.public.round < 2 {
        let available = game.available_spaces();
        let space = [
            Space::Forest,
            Space::ClayPit,
            Space::Fishing,
            Space::DayLaborer,
            Space::Grove,
            Space::TravelingPlayers,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .unwrap();
        game.apply(work(space)).unwrap();
    }
    game.apply(work(Space::Forest)).unwrap();
    let user = game.public.active_player;
    assert_ne!(user, 0);
    let reed = game.public.accumulations[&Space::ReedBank];
    let user_reed = game.public.players[user].supply.reed;
    let owner_reed = game.public.players[0].supply.reed;
    let food = game.public.players[0].supply.food;
    game.apply_with_decisions(work(Space::ReedBank)).unwrap();
    assert_eq!(game.pending().unwrap().player, 0);
    assert_eq!(game.public.players[user].supply.reed, user_reed + reed);
    assert_eq!(game.public.players[0].supply.reed, owner_reed);
    assert_crop_choices(&game, food, true);
}

#[test]
fn a160_on_last_opponent_worker_answers_before_the_real_harvest() {
    let mut game = a160_before_last_worker();
    assert_ne!(game.public.active_player, 0);
    let before = game.public.players[0].supply.clone();
    assert!(before.food >= 1);
    game.apply_with_decisions(work(Space::TravelingPlayers))
        .unwrap();
    assert_eq!(game.public.round, 4);
    assert_eq!(game.pending().unwrap().player, 0);
    assert_eq!(game.public.players[0].supply.food, before.food + 1);
    assert_eq!(game.public.players[0].supply.wood, before.wood + 1);
    let saved = game.save_json().unwrap();
    for buy in [false, true] {
        let mut actual = Game::load_json(&saved).unwrap();
        actual
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"buy_vegetable":buy}),
            })
            .unwrap();
        assert_eq!(actual.public.round, 5);
        assert_eq!(actual.public.players[0].supply.wood, before.wood + 1);
        assert_eq!(
            actual.public.players[0].supply.vegetable,
            before.vegetable + u32::from(buy)
        );
        let after = actual.save_json().unwrap();
        assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
    }
}

#[test]
fn a142_web_worker_shows_owned_choices_and_rejects_a_stale_answer() {
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};

    let mut game = start("A142", 4);
    while game.public.round < 2 {
        let available = game.available_spaces();
        let space = [
            Space::Forest,
            Space::ClayPit,
            Space::Fishing,
            Space::DayLaborer,
            Space::Grove,
            Space::TravelingPlayers,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .unwrap();
        game.apply(work(space)).unwrap();
    }
    let mut session = Session::new(Config::default()).unwrap();
    let mut carrier = session.export_save().unwrap();
    carrier["game"] = serde_json::from_str::<Value>(&game.save_json().unwrap()).unwrap();
    session.import_save(&carrier).unwrap();
    assert_eq!(game.public.active_player, 0);
    session
        .play(&json!({"space":Space::ReedBank,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "crop_reaction");
    assert_eq!(offer["source_card"], "A142");
    assert_eq!(offer["can_buy_vegetable"], true);
    let pending_view = session.view();
    assert!(session
        .resolve_decision(
            &json!({"decision_id":offer["decision_id"].as_u64().unwrap()+1,"buy_vegetable":true})
        )
        .is_err());
    assert_eq!(session.view(), pending_view);
    for buy in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"buy_vegetable":buy}))
            .unwrap();
        assert!(branch.view()["decision"].is_null());
        let saved = branch.export_save().unwrap();
        let actual = Game::load_json(&serde_json::to_string(&saved["game"]).unwrap()).unwrap();
        assert_eq!(actual.public.players[0].supply.grain, u32::from(!buy));
        assert_eq!(actual.public.players[0].supply.vegetable, u32::from(buy));
    }
}

#[test]
fn a160_keeps_the_recipient_separate_after_a149_answers_first() {
    use agricola_re_ai::pending::{PendingKind, Transition};

    let mut game = start_with_second_occupation("A160", 4, Some("A149"));
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::ExtraLessons,
        detail: Detail::PlayOccupation {
            card_id: "A149".into(),
        },
    })
    .unwrap();
    let actor = 1;
    loop {
        let available = game.available_spaces();
        let supply = &game.public.players[actor].supply;
        if game.public.active_player == actor && supply.wood >= 5 && supply.reed >= 1 {
            break;
        }
        assert!(game.public.round <= 4);
        let fallback = || {
            [
                Space::DayLaborer,
                Space::Fishing,
                Space::ClayPit,
                Space::Grove,
                Space::Copse,
                Space::Hollow,
                Space::GrainSeeds,
                Space::Forest,
                Space::ReedBank,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .unwrap()
        };
        let space = if game.public.active_player == actor
            && supply.wood < 5
            && available.contains(&Space::Forest)
        {
            Space::Forest
        } else if game.public.active_player == actor
            && supply.reed < 1
            && available.contains(&Space::ReedBank)
        {
            Space::ReedBank
        } else {
            fallback()
        };
        game.apply(work(space)).unwrap();
    }
    let before = game.public.players[0].supply.clone();
    let Transition::Paused(first) = game
        .apply_with_decisions(work(Space::TravelingPlayers))
        .unwrap()
    else {
        panic!("A149 must answer first");
    };
    assert_eq!(first.player, actor);
    let PendingKind::BuildRooms {
        source_card,
        default_sites,
        ..
    } = &first.kind
    else {
        panic!("A149 build pending");
    };
    assert_eq!(source_card, "A149");
    let site = default_sites[0];
    assert_eq!(game.public.players[0].supply.food, before.food + 1);
    assert_eq!(game.public.players[0].supply.wood, before.wood + 1);
    let rooms = game.public.players[actor].rooms();
    for build in [false, true] {
        let mut branch = game.clone();
        let Transition::Paused(second) = branch
            .resolve_pending_and_resume(PendingResolution::BuildRooms {
                sites: if build { vec![site] } else { vec![] },
            })
            .unwrap()
        else {
            panic!("A160 must answer second");
        };
        assert_eq!(second.player, 0);
        assert_eq!(
            branch.public.players[actor].rooms(),
            rooms + usize::from(build)
        );
        assert_eq!(branch.public.players[0].supply.wood, before.wood + 1);
        assert_crop_choices(&branch, before.food + 1, false);
    }
}

fn a160_before_last_worker() -> Game {
    a160_before_last_worker_for_seed(0)
}

fn a160_before_last_worker_for_seed(seed: u64) -> Game {
    let mut game = start_with_setup("A160", 4, None, seed);
    while game.public.round < 4 || !game.will_harvest_after_work() {
        let available = game.available_spaces();
        let last_cpu = game.public.active_player == 3;
        let priorities = if game.public.round == 4 {
            [
                Space::Forest,
                Space::Hollow,
                Space::Grove,
                Space::Copse,
                Space::GrainSeeds,
                Space::Fishing,
                Space::ResourceMarket,
                Space::DayLaborer,
                Space::ClayPit,
                Space::Farmland,
            ]
        } else {
            [
                Space::DayLaborer,
                Space::Forest,
                Space::ClayPit,
                Space::Fishing,
                Space::Hollow,
                Space::Copse,
                Space::Grove,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::Farmland,
            ]
        };
        let space = priorities
            .into_iter()
            .find(|space| {
                available.contains(space)
                    && (!last_cpu || !matches!(space, Space::DayLaborer | Space::Fishing))
            })
            .unwrap();
        game.apply(work(space)).unwrap();
    }
    game
}

#[test]
fn a160_cpu_last_worker_keeps_the_web_harvest_manual() {
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let game = a160_before_last_worker();
    let mut session = Session::new(Config::default()).unwrap();
    let mut carrier = session.export_save().unwrap();
    carrier["game"] = serde_json::from_str::<Value>(&game.save_json().unwrap()).unwrap();
    session.import_save(&carrier).unwrap();
    session.advance_cpu().unwrap();
    let view = session.view();
    let offer = &view["decision"];
    assert_eq!(offer["source_card"], "A160");
    for buy in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"buy_vegetable":buy}))
            .unwrap();
        assert_eq!(branch.view()["harvest"]["phase"], "feeding");
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        assert_eq!(branch.view()["harvest"]["phase"], "breeding");
        branch
            .harvest(&json!({"breeding":json!({"births":[]})}))
            .unwrap();
        let save = branch.export_save().unwrap();
        let actual = Game::load_json(&serde_json::to_string(&save["game"]).unwrap()).unwrap();
        assert_eq!(actual.public.round, 5);
        assert_eq!(actual.public.players[0].supply.vegetable, u32::from(buy));
        branch.import_save(&save).unwrap();
        assert_eq!(branch.export_save().unwrap(), save);
    }
}

#[test]
fn a160_browser_fixture_uses_a_real_human_then_cpu_last_worker() {
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let mut game = start("A160", 4);
    while game.public.round < 4 || game.public.workers_placed.iter().copied().sum::<u8>() < 6 {
        let available = game.available_spaces();
        let actor = game.public.active_player;
        let priorities = if game.public.round == 4 {
            [
                Space::Forest,
                Space::Hollow,
                Space::Grove,
                Space::Copse,
                Space::GrainSeeds,
                Space::Fishing,
                Space::ResourceMarket,
                Space::DayLaborer,
                Space::ClayPit,
                Space::Farmland,
            ]
        } else {
            [
                Space::DayLaborer,
                Space::Forest,
                Space::ClayPit,
                Space::Fishing,
                Space::Hollow,
                Space::Copse,
                Space::Grove,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::Farmland,
            ]
        };
        let space =
            if game.public.round == 3 && actor == 2 && available.contains(&Space::MeetingPlace) {
                Space::MeetingPlace
            } else {
                priorities
                    .into_iter()
                    .find(|space| {
                        available.contains(space)
                            && (actor != 1 || !matches!(space, Space::DayLaborer | Space::Fishing))
                    })
                    .unwrap()
            };
        game.apply(work(space)).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.round, 4);
    let mut session = Session::new(Config::default()).unwrap();
    let mut carrier = session.export_save().unwrap();
    carrier["game"] = serde_json::from_str::<Value>(&game.save_json().unwrap()).unwrap();
    session.import_save(&carrier).unwrap();
    let human = Space::ResourceMarket;
    session
        .play(&json!({"space":human,"detail":Detail::None}))
        .unwrap();
    let view = session.view();
    assert_eq!(
        view["decision"]["source_card"], "A160",
        "CPU used {:?}",
        view["harvest"]["preview"]["used_by_player"][1]
    );
    let offer = view["decision"]["decision_id"].clone();
    let mut branch = session.clone();
    branch
        .resolve_decision(&json!({"decision_id":offer,"buy_vegetable":false}))
        .unwrap();
    assert_eq!(branch.view()["harvest"]["phase"], "feeding");
    if let Ok(path) = std::env::var("A160_BROWSER_FIXTURE_OUT") {
        std::fs::write(path, serde_json::to_vec(&carrier).unwrap()).unwrap();
    }
}

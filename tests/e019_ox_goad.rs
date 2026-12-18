use agricola_re_ai::cards::{card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Config, Game, RoundCard, Space};
use agricola_re_ai::web::Session;
use serde_json::{json, Value};

fn lessons(card: &str) -> (Space, Detail) {
    (
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: card.into(),
        },
    )
}

fn play_goad() -> (Space, Detail) {
    (
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E019".into(),
        },
    )
}

fn as_action((space, detail): (Space, Detail)) -> Action {
    Action { space, detail }
}

fn actual_hands(deck: &CardSet, third: &str, players: usize) -> Vec<Vec<String>> {
    let reserved = ["A085", "A122", third, "E019"];
    let mut hands = vec![vec![]; players];
    hands[0] = reserved.iter().map(|s| (*s).into()).collect();
    for (kind, held) in [(CardKind::Occupation, 3), (CardKind::MinorImprovement, 1)] {
        let mut pool = deck
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !reserved.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(7 - if seat == 0 { held } else { 0 })
                    .map(|c| c.id.clone()),
            );
        }
    }
    hands
}

fn board_before_market(third: &str, before_harvest: bool) -> Game {
    // Both Cattle Market companions are printed for 3+ players.
    let players = if matches!(third, "A147" | "C147") {
        3
    } else {
        2
    };
    let deck = card_set_for_game(players, true);
    let hands = actual_hands(&deck, third, players);
    let round = if before_harvest { 11 } else { 10 };
    let mut board = (0..64)
        .find_map(|seed| {
            let board = Game::with_cards_and_hands_with_start_player(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                deck.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let reveal = board
                .hidden_round_deck
                .iter()
                .rev()
                .nth(usize::from(round - 2));
            (reveal == Some(&RoundCard::CattleMarket)).then_some(board)
        })
        .expect("seed with chosen Cattle Market round");
    loop {
        let seat = board.public.active_player;
        let first = board.public.workers_placed[seat] == 0;
        let this_round = board.public.round;
        if this_round == round
            && seat == 0
            && (!before_harvest
                || board
                    .public
                    .workers_placed
                    .iter()
                    .map(|n| usize::from(*n))
                    .sum::<usize>()
                    == 2 * players - 1)
        {
            break;
        }
        if (this_round, seat, first) == (2, 0, true) {
            let saved = board.save_json().unwrap();
            let mut premature = board.clone();
            assert!(premature.apply(as_action(play_goad())).is_err());
            assert_eq!(premature.save_json().unwrap(), saved);
        }
        let chosen = match (this_round, seat, first) {
            (1, 0, true) => Some(lessons("A085")),
            (1, 0, false) => Some((Space::Forest, Detail::None)),
            (2, 0, true) => Some(lessons("A122")),
            (3, 0, true) => Some(lessons(third)),
            (3, 0, false) => Some(play_goad()),
            (5, 0, true) if matches!(third, "A147" | "C147") => Some((
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![10],
                },
            )),
            (10, 1, true) if before_harvest => Some((Space::MeetingPlace, Detail::None)),
            _ => None,
        };
        let action = as_action(chosen.unwrap_or_else(|| {
            let choices = if seat == 0 {
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::GrainSeeds,
                    Space::ClayPit,
                    Space::Hollow,
                    Space::Grove,
                    Space::TravelingPlayers,
                ]
            } else {
                [
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::GrainSeeds,
                    Space::Forest,
                    Space::Hollow,
                    Space::Grove,
                    Space::TravelingPlayers,
                ]
            };
            (
                choices
                    .into_iter()
                    .find(|s| board.legal_spaces().contains(s))
                    .unwrap(),
                Detail::None,
            )
        }));
        let details = format!("R{this_round} player {seat} {action:?}");
        board
            .apply(action)
            .unwrap_or_else(|err| panic!("{details}: {err}"));
    }
    assert!(board.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "E019"));
    assert_eq!(board.card_set.definition("E019").unwrap().points, 1);
    assert!(board.public.players[0].supply.food >= 3);
    assert_eq!(board.public.players[0].farm_fields(), 0);
    board
}

fn market(board: &Game) -> Action {
    let count = board.public.animal_accumulations[&Space::CattleMarket];
    as_action((
        Space::CattleMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Cattle,
            pet: true,
            cook: 0,
            discard: count - 1,
            to_cards: vec![],
            to_stables: vec![],
            to_pastures: vec![],
        }),
    ))
}

fn session_for(board: &Game) -> Session {
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    web
}

fn replay(web: &Session) -> Game {
    let saved = web.export_save().unwrap();
    let board = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(session_for(&board).export_save().unwrap(), saved);
    board
}

fn plow(web: &mut Session, accept: bool) {
    let before = web.view();
    let offer = &before["decision"];
    assert_eq!(offer["type"], "ox_goad_paid_plow");
    assert_eq!(offer["food_cost"], 2);
    assert!(web
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"ox_goad_cell":150}))
        .is_err());
    assert_eq!(web.view(), before);
    let chosen = if accept {
        offer["cells"][0].clone()
    } else {
        Value::Null
    };
    web.resolve_decision(&json!({"decision_id":offer["decision_id"],"ox_goad_cell":chosen}))
        .unwrap();
}

#[test]
fn e019_ordinary_owner_pays_only_on_accept_and_headless_never_pays() {
    let board = board_before_market("E113", false);
    let food = board.public.players[0].supply.food;
    let action = market(&board);
    let mut other_action = session_for(&board);
    other_action
        .play(&json!(as_action((Space::ClayPit, Detail::None))))
        .unwrap();
    assert!(other_action.view()["decision"].is_null());
    for accept in [false, true] {
        let mut web = session_for(&board);
        let baseline = web.export_save().unwrap();
        web.play(&json!(action)).unwrap();
        let cancelled = web.view()["decision"]["decision_id"].clone();
        web.resolve_decision(&json!({"decision_id":cancelled,"cancel":true}))
            .unwrap();
        assert_eq!(web.export_save().unwrap(), baseline);
        web.play(&json!(action)).unwrap();
        let before = web.view();
        assert!(web
            .resolve_decision(&json!({"decision_id":cancelled,"ox_goad_cell":null}))
            .is_err());
        assert_eq!(web.view(), before);
        plow(&mut web, accept);
        let replay = replay(&web);
        let owner = &replay.public.players[0];
        assert_eq!(owner.supply.food, food - 2 * u32::from(accept));
        assert_eq!(owner.farm_fields(), usize::from(accept));
        assert_eq!(owner.animal_count(Animal::Cattle), 1);
    }
    let mut non_owner = board.clone();
    non_owner
        .apply(as_action((Space::DayLaborer, Detail::None)))
        .unwrap();
    assert_eq!(non_owner.public.active_player, 1);
    let use_market = market(&non_owner);
    non_owner.apply(use_market).unwrap();
    assert_eq!(non_owner.public.players[0].farm_fields(), 0);
    assert_eq!(non_owner.public.players[0].supply.food, food + 2);
    assert_eq!(non_owner.public.players[1].animal_count(Animal::Cattle), 1);
    let mut cpu = board.clone();
    cpu.apply(action).unwrap();
    assert_eq!(cpu.public.players[0].supply.food, food);
    assert_eq!(cpu.public.players[0].farm_fields(), 0);
    assert_eq!(
        Game::load_json(&cpu.save_json().unwrap()).unwrap().public,
        cpu.public
    );
}

fn finish_manual_harvest(web: &mut Session, food: u32, cattle_breeding: bool) {
    let feeding = web.view();
    assert_eq!(feeding["harvest"]["phase"], "feeding");
    assert_eq!(
        feeding["harvest"]["preview"]["players"][0]["supply"]["food"],
        food
    );
    web.harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    assert_eq!(web.view()["harvest"]["phase"], "breeding");
    let births = if cattle_breeding {
        json!([{"species":"cattle","destination":"Discard"}])
    } else {
        json!([])
    };
    web.harvest(&json!({"breeding":{"births":births,"before_birth":null}}))
        .unwrap();
}

#[test]
fn e019_keeps_a147_optional_and_preserves_both_orders_at_the_r11_harvest() {
    let board = board_before_market("A147", true);
    let food = board.public.players[0].supply.food;
    for ox_first in [false, true] {
        for buy in [false, true] {
            let mut web = session_for(&board);
            web.play(&json!(market(&board))).unwrap();
            let shown = web.view();
            let offer = &shown["decision"];
            assert_eq!(offer["type"], "ox_goad_trigger_order");
            let cards = offer["cards"].as_array().unwrap();
            let ox = cards.iter().position(|id| id == "E019").unwrap();
            let cow = cards.iter().position(|id| id == "A147").unwrap();
            let order = if ox_first { [ox, cow] } else { [cow, ox] };
            web.resolve_decision(&json!({"decision_id":offer["decision_id"],"order":order}))
                .unwrap();
            for ox in [ox_first, !ox_first] {
                if ox {
                    plow(&mut web, true);
                } else {
                    let view = web.view();
                    let option = &view["decision"];
                    assert_eq!(option["type"], "ox_goad_market_placement");
                    assert_eq!(option["purchase"], true);
                    assert_eq!(option["cost"], 1);
                    let index = option["options"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .position(|p| p["to_stables"] == json!([10]))
                        .unwrap();
                    assert!(web
                        .resolve_decision(
                            &json!({"decision_id":option["decision_id"],"option":900})
                        )
                        .is_err());
                    assert_eq!(web.view(), view);
                    let choice = if buy { json!(index) } else { Value::Null };
                    web.resolve_decision(
                        &json!({"decision_id":option["decision_id"],"option":choice}),
                    )
                    .unwrap();
                }
            }
            finish_manual_harvest(&mut web, food - 2 - u32::from(buy), buy);
            let board = replay(&web);
            assert_eq!(board.public.round, 12);
            assert_eq!(board.public.players[0].farm_fields(), 1);
            assert_eq!(
                board.public.players[0].animal_count(Animal::Cattle),
                1 + u32::from(buy)
            );
        }
    }
    let mut cpu = board.clone();
    cpu.apply(market(&board)).unwrap();
    assert_eq!(cpu.public.round, 12);
    assert_eq!(cpu.public.players[0].farm_fields(), 0);
    assert_eq!(cpu.public.players[0].animal_count(Animal::Cattle), 1);
}

#[test]
fn e019_and_mandatory_c147_both_resolve_after_the_same_market_use() {
    for before_harvest in [false, true] {
        let board = board_before_market("C147", before_harvest);
        let food = board.public.players[0].supply.food;
        for ox_first in [false, true] {
            let mut web = session_for(&board);
            web.play(&json!(market(&board))).unwrap();
            let shown = web.view();
            let offer = &shown["decision"];
            assert_eq!(offer["type"], "ox_goad_trigger_order");
            let cards = offer["cards"].as_array().unwrap();
            let ox = cards.iter().position(|id| id == "E019").unwrap();
            let cow = cards.iter().position(|id| id == "C147").unwrap();
            let order = if ox_first { [ox, cow] } else { [cow, ox] };
            web.resolve_decision(&json!({"decision_id":offer["decision_id"],"order":order}))
                .unwrap();
            for ox in [ox_first, !ox_first] {
                if ox {
                    plow(&mut web, true);
                } else {
                    let view = web.view();
                    let option = &view["decision"];
                    assert_eq!(option["type"], "ox_goad_market_placement");
                    assert_eq!(option["purchase"], false);
                    let index = option["options"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .position(|p| p["to_stables"] == json!([10]))
                        .unwrap();
                    assert!(web
                        .resolve_decision(
                            &json!({"decision_id":option["decision_id"],"option":null})
                        )
                        .is_err());
                    assert_eq!(web.view(), view);
                    web.resolve_decision(
                        &json!({"decision_id":option["decision_id"],"option":index}),
                    )
                    .unwrap();
                }
            }
            if before_harvest {
                finish_manual_harvest(&mut web, food - 2, true);
            }
            let result = replay(&web);
            assert_eq!(result.public.round, if before_harvest { 12 } else { 10 });
            let owner = &result.public.players[0];
            if !before_harvest {
                assert_eq!(owner.supply.food, food - 2);
            }
            assert_eq!(owner.farm_fields(), 1);
            assert_eq!(owner.animal_count(Animal::Cattle), 2);
        }
        let mut cpu = board.clone();
        cpu.apply(market(&board)).unwrap_or_else(|e| {
            panic!(
                "C147 at R{} (harvest={before_harvest}): {e}",
                board.public.round
            )
        });
        assert_eq!(
            Game::load_json(&cpu.save_json().unwrap()).unwrap().public,
            cpu.public
        );
        if !before_harvest {
            assert_eq!(cpu.public.players[0].supply.food, food);
        }
        assert_eq!(cpu.public.round, if before_harvest { 12 } else { 10 });
        assert_eq!(cpu.public.players[0].farm_fields(), 0);
        assert_eq!(cpu.public.players[0].animal_count(Animal::Cattle), 2);
    }
}

#[test]
fn e019_real_unified_deals_are_available_to_every_supported_seat() {
    for players in 2..=4 {
        let deck = card_set_for_game(players, true);
        assert!(deck.definition("E019").is_some());
        let mut seats = vec![false; players];
        for seed in 0..128 {
            let board = Game::with_cards(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                deck.clone(),
            )
            .unwrap();
            let held: Vec<_> = board
                .cards
                .hands
                .iter()
                .enumerate()
                .filter_map(|(seat, hand)| hand.iter().any(|id| id == "E019").then_some(seat))
                .collect();
            assert!(held.len() <= 1, "card is never duplicated");
            if let Some(&seat) = held.first() {
                seats[seat] = true;
            }
        }
        assert!(seats.into_iter().all(|seen| seen), "{players} player pool");
        assert!(card_set_for_game(players, false)
            .definition("E019")
            .is_none());
    }
}

#[test]
#[ignore = "generates opaque browser saves when an explicit output path is provided"]
fn generate_ox_goad_browser_saves() {
    let ordinary = session_for(&board_before_market("E113", false))
        .export_save()
        .unwrap();
    let harvest = session_for(&board_before_market("A147", true))
        .export_save()
        .unwrap();
    let saves = json!({"ordinary":ordinary.to_string(),"harvest":harvest.to_string()});
    std::fs::write(
        std::env::var("AGRICOLA_E019_BROWSER_SAVES").unwrap(),
        saves.to_string(),
    )
    .unwrap();
}

/// Diagnose the observed M7 eval/random stopping case on the newly dealt pool.
/// Keep the real policy, configuration, and both seat orders. On failure show
/// the action, both played-card lists, and the pending selection, not just the
/// generic one-shot error.
#[test]
fn e019_seeded_cpu_fence_followups_complete() {
    use agricola_re_ai::benchmark::SeatPolicies;
    use agricola_re_ai::evaluation::{DetailAwareEvaluationPolicy, WeightedEvaluationPolicy};
    use agricola_re_ai::model::Observation;
    use agricola_re_ai::policy::{play_to_end, CardChoiceDetails, DetailPolicy, RandomPolicy};
    use std::cell::RefCell;

    #[derive(Default)]
    struct ObservedDetails(RefCell<Option<Action>>);
    impl DetailPolicy for ObservedDetails {
        fn produce(&self, observation: &Observation, space: Space) -> Option<Action> {
            let action = CardChoiceDetails.produce(observation, space);
            self.0.replace(action.clone());
            action
        }
    }

    let details = CardChoiceDetails;
    let evaluation = DetailAwareEvaluationPolicy {
        weights: WeightedEvaluationPolicy {
            prior_weight: 0.5,
            state_weight: 2.0,
        },
        details: &details,
    };
    let deck = card_set_for_game(2, true);
    for seed in 901..=910 {
        for swapped in [false, true] {
            let mut game = Game::with_cards(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: true,
                },
                deck.clone(),
            )
            .unwrap();
            let policies = if swapped {
                SeatPolicies {
                    seats: [&RandomPolicy, &evaluation],
                }
            } else {
                SeatPolicies {
                    seats: [&evaluation, &RandomPolicy],
                }
            };
            let watcher = ObservedDetails::default();
            if let Err(error) = play_to_end(&mut game, &policies, &watcher) {
                let action = watcher.0.into_inner();
                let pending = game.pending().cloned().or_else(|| {
                    let mut copy = game.clone();
                    copy.apply_with_decisions(action.clone()?).ok()?;
                    copy.pending().cloned()
                });
                panic!(
                    "M7 eval/random seed {seed}, swapped={swapped}, R{} seat {}                      cards={:?}, action={action:?}, pending={:?}: {error}",
                    game.public.round,
                    game.public.active_player,
                    game.public
                        .players
                        .iter()
                        .map(|p| p.played_cards.as_slice())
                        .collect::<Vec<_>>(),
                    pending.as_ref().map(|p| (&p.kind, &p.context))
                );
            }
        }
    }
}

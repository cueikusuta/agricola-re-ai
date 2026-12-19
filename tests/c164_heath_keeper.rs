use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Space, Tile};

fn game_with(owner_cards: &[&str], players: usize) -> Game {
    let mut deck = card_set_for_game(players, true);
    assert!(deck.definition("C164").is_none());
    deck.definitions
        .push(agricola_re_ai::cards::CardDefinition {
            id: "C164".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                agricola_re_ai::cards::CardEffect::Prerequisite {
                    rule: agricola_re_ai::cards::CardRequirement::MinimumPlayers(4),
                },
                agricola_re_ai::cards::CardEffect::AfterAnyWorkerAnimalDelivery {
                    space: Space::PigMarket,
                    animal: Animal::Sheep,
                },
            ],
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
        });
    let mut hands = vec![Vec::new(); players];
    hands[0].extend(owner_cards.iter().map(|id| id.to_string()));
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = deck
            .definitions
            .iter()
            .filter(|d| d.kind == kind && !owner_cards.contains(&d.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                owner_cards
                    .iter()
                    .filter(|id| deck.definition(id).unwrap().kind == kind)
                    .count()
            } else {
                0
            };
            hand.extend(cards.by_ref().take(7 - reserved).map(|d| d.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            ..Config::default()
        },
        deck,
        hands,
        0,
    )
    .unwrap()
}

fn take(game: &mut Game, space: Space, detail: Detail) {
    let (round, actor) = (game.public.round, game.public.active_player);
    game.apply(Action { space, detail })
        .unwrap_or_else(|err| panic!("R{round} seat{actor} {space:?}: {err}"));
}

fn filler(game: &Game) -> Space {
    let legal = game.legal_spaces();
    [
        Space::DayLaborer,
        Space::Forest,
        Space::GrainSeeds,
        Space::ReedBank,
        Space::ClayPit,
        Space::Fishing,
        Space::Grove,
        Space::Copse,
        Space::Hollow,
        Space::TravelingPlayers,
        Space::MeetingPlace,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .unwrap()
}

#[test]
fn c164_four_player_owner_gets_sheep_when_an_opponent_uses_pig_market() {
    for players in 2..=4 {
        assert!(card_set_for_game(players, true)
            .definition("C164")
            .is_none());
    }
    let mut game = game_with(&["C164"], 4);
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    loop {
        assert!(game.public.round < 11);
        if game.public.active_player != 0 && game.legal_spaces().contains(&Space::PigMarket) {
            let actor = game.public.active_player;
            let qty = game
                .public
                .animal_accumulations
                .get(&Space::PigMarket)
                .copied()
                .unwrap();
            let sheep = game.public.players[0].animal_count(Animal::Sheep);
            take(
                &mut game,
                Space::PigMarket,
                Detail::Animals(AnimalPlan {
                    animal: Animal::Boar,
                    to_pastures: vec![],
                    to_stables: vec![],
                    to_cards: vec![],
                    pet: false,
                    cook: 0,
                    discard: qty,
                }),
            );
            assert_eq!(
                game.public.players[0].animal_count(Animal::Sheep),
                sheep + 1
            );
            assert_eq!(game.public.players[actor].animal_count(Animal::Sheep), 0);
            break;
        }
        let s = filler(&game);
        take(&mut game, s, Detail::None);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    }
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn c164_self_visits_pig_market_and_uses_only_legal_sheep_housing_or_cooking() {
    use agricola_re_ai::model::Improvement;
    for (take_boar, buy_fireplace) in [(false, false), (true, false), (true, true)] {
        let mut game = game_with(&["C164"], 4);
        take(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C164".into(),
            },
        );
        loop {
            assert!(game.public.round < 11);
            let actor = game.public.active_player;
            let legal = game.legal_spaces();
            let owns = game.public.players[0]
                .improvements
                .contains(&Improvement::Fireplace2);
            if actor == 0
                && buy_fireplace
                && !owns
                && game.public.players[0].supply.clay >= 2
                && legal.contains(&Space::MajorImprovement)
            {
                take(
                    &mut game,
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                );
            } else if actor == 0 && legal.contains(&Space::PigMarket) && (!buy_fireplace || owns) {
                let count = game.public.animal_accumulations[&Space::PigMarket];
                assert!(count > 0);
                assert!(game.public.players[0].pet.is_none());
                let food = game.public.players[0].supply.food;
                take(
                    &mut game,
                    Space::PigMarket,
                    Detail::Animals(AnimalPlan {
                        animal: Animal::Boar,
                        to_pastures: vec![],
                        to_stables: vec![],
                        to_cards: vec![],
                        pet: take_boar,
                        cook: 0,
                        discard: count - u32::from(take_boar),
                    }),
                );
                let p = &game.public.players[0];
                assert_eq!(
                    p.pet,
                    Some(if take_boar {
                        Animal::Boar
                    } else {
                        Animal::Sheep
                    })
                );
                assert_eq!(p.supply.food, food + if buy_fireplace { 2 } else { 0 });
                assert!(game.public.players[1..]
                    .iter()
                    .all(|p| p.animal_count(Animal::Sheep) == 0));
                let save = game.save_json().unwrap();
                assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
                break;
            } else {
                let s = if actor == 0 && buy_fireplace && !owns && legal.contains(&Space::ClayPit) {
                    Space::ClayPit
                } else {
                    filler(&game)
                };
                take(&mut game, s, Detail::None);
            }
        }
    }
}

fn web_from_game(game: &Game) -> agricola_re_ai::web::Session {
    use serde_json::{json, Value};
    let mut session = agricola_re_ai::web::Session::new(Config::default()).unwrap();
    session
        .import_save(&json!({
            "format":"agricola-web-save", "schema_version":1,
            "session":{"mcts":false,"budget":8},
            "game":serde_json::from_str::<Value>(&game.save_json().unwrap()).unwrap(),
        }))
        .unwrap();
    session
}

fn saved_web_game(web: &agricola_re_ai::web::Session) -> Game {
    Game::load_json(&web.export_save().unwrap()["game"].to_string()).unwrap()
}

#[test]
fn c164_ordinary_web_offers_the_owner_the_sheep_after_the_pig_plan() {
    use serde_json::json;
    let mut game = game_with(&["C164"], 4);
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    loop {
        assert!(game.public.round < 11);
        if game.public.active_player == 0
            && game.legal_spaces().contains(&Space::PigMarket)
            && !game.will_harvest_after_work()
        {
            break;
        }
        let space = filler(&game);
        take(&mut game, space, Detail::None);
    }
    let mut web = web_from_game(&game);
    let count = game.public.animal_accumulations[&Space::PigMarket];
    assert!(count > 0);
    for (keep_boar, expected_pet) in [(false, Animal::Sheep), (true, Animal::Boar)] {
        let mut branch = web.clone();
        branch
            .play(
                &json!({"space":Space::PigMarket, "detail":Detail::Animals(AnimalPlan{
                    animal:Animal::Boar, to_pastures:vec![], to_stables:vec![], to_cards:vec![],
                    pet:keep_boar, cook:0, discard:count-u32::from(keep_boar),
                })}),
            )
            .unwrap();
        let offer = branch.view()["decision"].clone();
        assert_eq!(offer["type"], "c164_receipt");
        let saved_pending = branch.export_save().unwrap();
        branch.import_save(&saved_pending).unwrap();
        assert_eq!(branch.view()["decision"], offer);
        assert!(branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],"c164_receipt":999
            }))
            .is_err());
        assert_eq!(branch.export_save().unwrap(), saved_pending);
        let wanted = if keep_boar {
            "新しい羊を放す"
        } else {
            "新しい羊を家に置く"
        };
        let choice = offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|label| label == wanted)
            .unwrap();
        branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],"c164_receipt":choice
            }))
            .unwrap();
        assert_eq!(
            branch.view()["public"]["players"][0]["pet"],
            json!(expected_pet)
        );
        let saved = saved_web_game(&branch);
        assert_eq!(saved.public.players[0].pet, Some(expected_pet));
    }
    // A normal save is sufficient to reopen this very same visible offer.
    let export = web.export_save().unwrap();
    web.import_save(&export).unwrap();
    assert_eq!(
        web.view()["public"]["players"][0]["pet"],
        serde_json::Value::Null
    );
}

#[test]
fn c164_other_farmer_pig_market_pauses_for_the_owner_and_replays() {
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use serde_json::json;
    let mut game = game_with(&["C164"], 4);
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    while game.public.active_player == 0 || !game.legal_spaces().contains(&Space::PigMarket) {
        assert!(game.public.round < 11);
        let space = filler(&game);
        take(&mut game, space, Detail::None);
    }
    let actor = game.public.active_player;
    let count = game.public.animal_accumulations[&Space::PigMarket];
    let choice = game
        .apply_with_decisions(Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan::discard_all(Animal::Boar, count)),
        })
        .unwrap();
    let Transition::Paused(offer) = choice else {
        panic!("missing C164 answer");
    };
    assert_eq!(offer.player, 0);
    assert_eq!(game.public.active_player, actor);
    let mut web = web_from_game(&game);
    let visible = web.view()["decision"].clone();
    assert_eq!(visible["type"], "c164_receipt");
    let take_sheep = visible["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|label| label == "新しい羊を家に置く")
        .unwrap();
    web.resolve_decision(&json!({"decision_id":visible["decision_id"],"c164_receipt":take_sheep}))
        .unwrap();
    assert_eq!(
        saved_web_game(&web).public.players[0].pet,
        Some(Animal::Sheep)
    );
    let mid = game.save_json().unwrap();
    let mut resumed = Game::load_json(&mid).unwrap();
    let mut place = AnimalPlan::discard_all(Animal::Sheep, 0);
    place.pet = true;
    resumed
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"placement":place}),
        })
        .unwrap();
    assert_eq!(resumed.public.players[0].pet, Some(Animal::Sheep));
    assert_eq!(resumed.public.players[actor].pet, None);
    let end = resumed.save_json().unwrap();
    assert_eq!(Game::load_json(&end).unwrap().save_json().unwrap(), end);
}

#[test]
fn c164_last_market_worker_waits_for_the_receipt_before_harvest_and_replay() {
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use serde_json::json;
    let mut game = game_with(&["C164"], 4);
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    while game.public.round != 9 || !game.will_harvest_after_work() {
        assert!(game.public.round <= 9);
        let space = filler(&game);
        take(&mut game, space, Detail::None);
    }
    assert!(game.legal_spaces().contains(&Space::PigMarket));
    let count = game.public.animal_accumulations[&Space::PigMarket];
    let step = game
        .apply_with_decisions(Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan::discard_all(Animal::Boar, count)),
        })
        .unwrap();
    let Transition::Paused(offer) = step else {
        panic!("harvest ran before C164");
    };
    assert_eq!(offer.player, 0);
    assert_eq!(game.public.round, 9);
    let save = game.save_json().unwrap();
    let mut restored = Game::load_json(&save).unwrap();
    let mut placement = AnimalPlan::discard_all(Animal::Sheep, 0);
    placement.pet = true;
    restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"placement":placement}),
        })
        .unwrap();
    assert_eq!(restored.public.round, 10);
    assert_eq!(restored.public.players[0].pet, Some(Animal::Sheep));
    let save = restored.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn c164_web_last_worker_can_move_the_boar_then_feed_and_save() {
    use agricola_re_ai::{engine::FreeAction, harvest::FeedingPlan, model::Player};
    use serde_json::json;
    let mut game = game_with(&["C164", "A066"], 4);
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    let mut stable = false;
    let mut a066 = false;
    while game.public.round != 9 || !game.will_harvest_after_work() {
        assert!(game.public.round <= 9);
        let actor = game.public.active_player;
        let legal = game.legal_spaces();
        if game.public.round == 8 && actor == 1 && legal.contains(&Space::MeetingPlace) {
            take(&mut game, Space::MeetingPlace, Detail::None);
        } else if !a066
            && actor == 0
            && game.public.round < 8
            && game.public.players[0].supply.wood > 0
            && legal.contains(&Space::MeetingPlace)
        {
            take(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A066".into(),
                },
            );
            a066 = true;
        } else if (!stable || !a066)
            && actor == 0
            && game.public.players[0].supply.wood < if stable { 1 } else { 2 }
            && legal.contains(&Space::Forest)
        {
            take(&mut game, Space::Forest, Detail::None);
        } else if !stable
            && actor == 0
            && game.public.players[0].supply.wood >= 2
            && legal.contains(&Space::FarmExpansion)
        {
            take(
                &mut game,
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![9],
                },
            );
            stable = true;
        } else {
            let space = filler(&game);
            take(&mut game, space, Detail::None);
        }
    }
    assert!(stable && a066);
    assert_eq!(game.public.active_player, 0);
    let count = game.public.animal_accumulations[&Space::PigMarket];
    assert!(count > 0);
    let mut web = web_from_game(&game);
    let grain = game.public.players[0].supply.grain;
    if let Ok(path) = std::env::var("C164_BROWSER_FIXTURE") {
        std::fs::write(
            path,
            json!({
                "save_text": web.export_save().unwrap().to_string(),
                "pigs": count,
                "grain": grain,
            })
            .to_string(),
        )
        .unwrap();
    }
    let mut pigs = AnimalPlan::discard_all(Animal::Boar, count - 1);
    pigs.pet = true;
    web.play(&json!({"space":Space::PigMarket,"detail":Detail::Animals(pigs)}))
        .unwrap();
    let offer = web.view()["decision"].clone();
    assert_eq!(offer["type"], "c164_receipt");
    assert_eq!(offer["pet"], "boar");
    assert!(web.export_save().is_err());
    let mut sheep = AnimalPlan::discard_all(Animal::Sheep, 0);
    sheep.pet = true;
    let final_layout = FreeAction::RearrangeAnimals {
        pasture: vec![],
        stables: vec![(9, Animal::Boar)],
        pet: None,
        stable_extras: vec![],
        cards: vec![],
    };
    web.resolve_decision(&json!({
        "decision_id":offer["decision_id"],
        "c164_arrangement":{"before_placement":[final_layout],"placement":sheep}
    }))
    .unwrap();
    assert_eq!(web.view()["harvest"]["phase"], "feeding");
    assert_eq!(
        web.view()["harvest"]["preview"]["players"][0]["supply"]["grain"],
        grain + 1
    );
    web.harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let view = web.view();
    assert_eq!(view["harvest"]["phase"], "breeding");
    let owner: Player =
        serde_json::from_value(view["harvest"]["preview"]["players"][0].clone()).unwrap();
    assert_eq!(owner.pet, Some(Animal::Sheep));
    assert_eq!(owner.farm[9].stable_animal, Some(Animal::Boar));
    web.harvest(&json!({"breeding":{"births":[]}})).unwrap();
    let saved = saved_web_game(&web);
    assert_eq!(saved.public.round, 10);
    assert_eq!(saved.public.players[0].pet, Some(Animal::Sheep));
    assert_eq!(
        saved.public.players[0].farm[9].stable_animal,
        Some(Animal::Boar)
    );
}

#[test]
fn c164_after_real_a066_d055_choice() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use serde_json::json;
    let mut game = game_with(&["C164", "A066", "D055"], 4);
    take(&mut game, Space::Forest, Detail::None);
    while game.public.active_player != 0 {
        let space = filler(&game);
        take(&mut game, space, Detail::None);
    }
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    let (mut first, mut second, mut shifted) = (false, false, false);
    let mut ordinary = None;
    while game.public.round != 9 || !game.will_harvest_after_work() {
        assert!(game.public.round <= 9);
        let round = game.public.round;
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let p = &game.public.players[0];
        if first
            && second
            && ordinary.is_none()
            && seat == 0
            && !game.will_harvest_after_work()
            && legal.contains(&Space::PigMarket)
        {
            ordinary = Some(game.clone());
        }
        if seat == 0 && !first && p.supply.clay == 0 && legal.contains(&Space::ClayPit) {
            take(&mut game, Space::ClayPit, Detail::None);
        } else if seat == 0
            && !first
            && p.supply.clay >= 1
            && p.supply.wood >= 1
            && legal.contains(&Space::MeetingPlace)
        {
            take(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D055".into(),
                },
            );
            first = true;
        } else if seat == 0
            && first
            && !second
            && p.supply.wood >= 1
            && legal.contains(&Space::MeetingPlace)
        {
            take(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A066".into(),
                },
            );
            second = true;
        } else if seat == 1 && round == 8 && !shifted && legal.contains(&Space::MeetingPlace) {
            take(&mut game, Space::MeetingPlace, Detail::None);
            shifted = true;
        } else {
            let space = filler(&game);
            take(&mut game, space, Detail::None);
        }
    }
    assert!(first && second && shifted);
    assert_eq!(game.public.active_player, 0);
    let bases = [(ordinary.expect("nonharvest market"), false), (game, true)];
    if let Ok(path) = std::env::var("C164_ORDER_BROWSER_FIXTURE") {
        let scenes = bases
            .iter()
            .map(|(base, harvest)| {
                let web = web_from_game(base);
                json!({
                    "save_text":web.export_save().unwrap().to_string(),
                    "pigs":base.public.animal_accumulations[&Space::PigMarket],
                    "grain":base.public.players[0].supply.grain,
                    "food":base.public.players[0].supply.food,
                    "harvest":harvest,
                })
            })
            .collect::<Vec<_>>();
        std::fs::write(path, json!(scenes).to_string()).unwrap();
    }
    for (base, harvest) in bases {
        let count = base.public.animal_accumulations[&Space::PigMarket];
        assert!(count > 0);
        let mut pigs = AnimalPlan::discard_all(Animal::Boar, count - 1);
        pigs.pet = true;
        let action = Action {
            space: Space::PigMarket,
            detail: Detail::Animals(pigs),
        };
        let grain = base.public.players[0].supply.grain;
        let food = base.public.players[0].supply.food;
        for order in [vec![0, 1], vec![1, 0]] {
            let mut play = base.clone();
            let Transition::Paused(first) = play.apply_with_decisions(action.clone()).unwrap()
            else {
                panic!("ordered card choice was not offered");
            };
            let PendingKind::ChooseTriggerOrder { triggers, .. } = &first.kind else {
                panic!("{:?}", first.kind);
            };
            let ids = triggers.iter().map(|t| t.0.as_str()).collect::<Vec<_>>();
            assert_eq!(ids, vec!["D055", "A066"]);
            let Transition::Paused(receipt) = play
                .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order: order.clone(),
                })
                .unwrap()
            else {
                panic!("C164 not offered after the chosen order");
            };
            assert_eq!(receipt.player, 0);
            assert!(
                matches!(receipt.kind,PendingKind::Custom{source_card,..} if source_card=="C164")
            );
            assert_eq!(play.public.players[0].supply.grain, grain + 1);
            assert_eq!(play.public.players[0].supply.food, food + 1);
            let mid = play.save_json().unwrap();
            assert_eq!(Game::load_json(&mid).unwrap().save_json().unwrap(), mid);
            play.resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"placement":AnimalPlan::discard_all(Animal::Sheep,1)}),
            })
            .unwrap();
            assert_eq!(play.public.players[0].sheep_gained_excluding_breeding, 1);
            let done = play.save_json().unwrap();
            assert_eq!(Game::load_json(&done).unwrap().save_json().unwrap(), done);

            let mut web = web_from_game(&base);
            web.play(&json!({"space":action.space,"detail":action.detail}))
                .unwrap();
            let first = web.view()["decision"].clone();
            assert_eq!(first["type"], "c164_trigger_order");
            assert_eq!(first["cards"], json!(["D055", "A066"]));
            assert!(web
                .resolve_decision(&json!({
                    "decision_id":first["decision_id"],"c164_order":[0,0],
                }))
                .is_err());
            assert_eq!(web.view()["decision"], first);
            web.resolve_decision(&json!({
                "decision_id":first["decision_id"],"c164_order":order,
            }))
            .unwrap();
            let receipt = web.view()["decision"].clone();
            assert_eq!(receipt["type"], "c164_receipt");
            assert_ne!(receipt["decision_id"], first["decision_id"]);
            let option = receipt["options"]
                .as_array()
                .unwrap()
                .iter()
                .position(|label| label == "新しい羊を放す")
                .unwrap();
            assert!(web
                .resolve_decision(&json!({
                    "decision_id":first["decision_id"],"c164_receipt":option,
                }))
                .is_err());
            web.resolve_decision(&json!({
                "decision_id":receipt["decision_id"],"c164_receipt":option,
            }))
            .unwrap();
            if harvest {
                let fed = web.view();
                assert_eq!(fed["harvest"]["phase"], "feeding");
                assert_eq!(
                    fed["harvest"]["preview"]["players"][0]["supply"]["grain"],
                    grain + 1
                );
                assert_eq!(
                    fed["harvest"]["preview"]["players"][0]["supply"]["food"],
                    food + 1
                );
                web.harvest(&json!({"feeding":agricola_re_ai::harvest::FeedingPlan::default()}))
                    .unwrap();
                web.harvest(&json!({"breeding":{"births":[]}})).unwrap();
            }
            let restored = saved_web_game(&web);
            assert_eq!(
                restored.public.players[0].sheep_gained_excluding_breeding,
                1
            );
            assert_eq!(restored.public.players[0].pet, Some(Animal::Boar));
            if harvest {
                assert_eq!(restored.public.round, 10);
            }
        }
    }
}

#[test]
fn c164_web_answers_actual_a017_between_chosen_order_and_receipt() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use serde_json::json;
    let mut game = game_with(&["C164", "A066", "D055", "A017"], 4);
    take(&mut game, Space::Forest, Detail::None);
    while game.public.active_player != 0 {
        let space = filler(&game);
        take(&mut game, space, Detail::None);
    }
    take(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C164".into(),
        },
    );
    let (mut first, mut second, mut shifted) = (false, false, false);
    let mut ordinary = None;
    let mut plow = false;
    let mut stable = false;
    while game.public.round != 9 || !game.will_harvest_after_work() {
        assert!(game.public.round <= 9);
        let round = game.public.round;
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let p = &game.public.players[0];
        if first
            && second
            && plow
            && stable
            && ordinary.is_none()
            && seat == 0
            && !game.will_harvest_after_work()
            && legal.contains(&Space::PigMarket)
        {
            ordinary = Some(game.clone());
        }
        if seat == 0 && !first && p.supply.clay == 0 && legal.contains(&Space::ClayPit) {
            take(&mut game, Space::ClayPit, Detail::None);
        } else if seat == 0
            && !first
            && p.supply.clay >= 1
            && p.supply.wood >= 1
            && legal.contains(&Space::MeetingPlace)
        {
            take(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D055".into(),
                },
            );
            first = true;
        } else if seat == 0
            && first
            && !second
            && p.supply.wood >= 1
            && legal.contains(&Space::MeetingPlace)
        {
            take(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A066".into(),
                },
            );
            second = true;
        } else if seat == 0
            && first
            && second
            && !plow
            && p.supply.wood >= 1
            && legal.contains(&Space::MeetingPlace)
        {
            take(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A017".into(),
                },
            );
            plow = true;
        } else if seat == 0
            && !stable
            && plow
            && p.supply.wood >= 2
            && legal.contains(&Space::FarmExpansion)
        {
            take(
                &mut game,
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![9],
                },
            );
            stable = true;
        } else if seat == 0 && !stable && p.supply.wood < 2 && legal.contains(&Space::Forest) {
            take(&mut game, Space::Forest, Detail::None);
        } else if seat == 1 && round == 8 && !shifted && legal.contains(&Space::MeetingPlace) {
            take(&mut game, Space::MeetingPlace, Detail::None);
            shifted = true;
        } else {
            let space = filler(&game);
            take(&mut game, space, Detail::None);
        }
    }
    assert!(first && second && shifted && plow && stable);
    assert_eq!(game.public.active_player, 0);

    let bases = [(ordinary.expect("nonharvest market"), false), (game, true)];
    if let Ok(path) = std::env::var("C164_A017_BROWSER_FIXTURE") {
        let scenes = bases
            .iter()
            .map(|(base, harvest)| {
                let web = web_from_game(base);
                json!({
                    "save_text":web.export_save().unwrap().to_string(),
                    "pigs":base.public.animal_accumulations[&Space::PigMarket],
                    "harvest":harvest,
                })
            })
            .collect::<Vec<_>>();
        std::fs::write(path, json!(scenes).to_string()).unwrap();
    }
    for (base, harvest) in bases {
        let count = base.public.animal_accumulations[&Space::PigMarket];
        assert!((1..=2).contains(&count));
        let mut pigs = AnimalPlan::discard_all(Animal::Boar, 0);
        pigs.pet = true;
        if count > 1 {
            pigs.to_stables.push(9);
        }
        let action = Action {
            space: Space::PigMarket,
            detail: Detail::Animals(pigs),
        };
        let mut probe = base.clone();
        let Transition::Paused(first) = probe.apply_with_decisions(action.clone()).unwrap() else {
            panic!("no order");
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = &first.kind else {
            panic!("{:?}", first.kind);
        };
        let ids = triggers.iter().map(|t| t.0.clone()).collect::<Vec<_>>();
        println!("harvest={harvest}, order candidates={ids:?}");
        assert!(ids.iter().any(|x| x == "A017"));
        for names in [["A017", "A066", "D055"], ["D055", "A066", "A017"]] {
            let mut play = probe.clone();
            let order = names
                .map(|id| ids.iter().position(|s| s == id).unwrap())
                .to_vec();
            let result = play.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: order.clone(),
            });
            println!(
                "harvest={harvest}, names={names:?}, after order={:?}",
                play.pending().map(|p| &p.kind)
            );
            let Transition::Paused(p) = result.unwrap() else {
                panic!("A017 missing");
            };
            let PendingKind::PlowFields {
                source_card,
                valid_sites,
                ..
            } = &p.kind
            else {
                panic!("unexpected {:?}", p.kind);
            };
            assert_eq!(source_card, "A017");
            let mid = play.save_json().unwrap();
            assert_eq!(Game::load_json(&mid).unwrap().save_json().unwrap(), mid);
            for site_indices in [vec![], vec![valid_sites[0]]] {
                let mut branch = play.clone();
                let step = branch
                    .resolve_pending_and_resume(PendingResolution::PlowFields {
                        site_indices: site_indices.clone(),
                    })
                    .unwrap();
                let Transition::Paused(receipt) = step else {
                    panic!("C164 receipt missing after A017");
                };
                assert!(
                    matches!(receipt.kind, PendingKind::Custom{source_card,..} if source_card=="C164")
                );
                assert_eq!(branch.public.players[0].fields(), site_indices.len());
                branch
                    .resolve_pending_and_resume(PendingResolution::Custom {
                        payload: json!({"placement":AnimalPlan::discard_all(Animal::Sheep,1)}),
                    })
                    .unwrap();
                let final_save = branch.save_json().unwrap();
                assert_eq!(
                    Game::load_json(&final_save).unwrap().save_json().unwrap(),
                    final_save
                );
            }
            for accept_plow in [true, false] {
                let mut web = web_from_game(&base);
                web.play(&json!({"space":action.space,"detail":action.detail}))
                    .unwrap();
                let selected_order = web.view()["decision"].clone();
                assert_eq!(selected_order["type"], "c164_trigger_order");
                web.resolve_decision(&json!({
                    "decision_id":selected_order["decision_id"], "c164_order":order,
                }))
                .unwrap();
                let plow = web.view()["decision"].clone();
                assert_eq!(plow["type"], "additional_plow");
                assert_eq!(plow["source_card"], "A017");
                assert_eq!(plow["c164_followup"], true);
                assert_ne!(plow["decision_id"], selected_order["decision_id"]);
                if harvest {
                    assert!(web.export_save().is_err());
                } else {
                    let saved = web.export_save().unwrap();
                    web.import_save(&saved).unwrap();
                    assert_eq!(web.view()["decision"], plow);
                }
                for invalid in [
                    json!({"decision_id":selected_order["decision_id"],"c164_a017_cell":null}),
                    json!({"decision_id":plow["decision_id"],"c164_a017_cell":999}),
                    json!({"decision_id":plow["decision_id"],"c164_a017_cell":null,"c164_receipt":0}),
                ] {
                    assert!(web.resolve_decision(&invalid).is_err());
                    assert_eq!(web.view()["decision"], plow);
                }
                let cell = plow["valid_sites"][0].as_u64().unwrap() as usize;
                let answer = if accept_plow {
                    json!(cell)
                } else {
                    serde_json::Value::Null
                };
                web.resolve_decision(&json!({
                    "decision_id":plow["decision_id"], "c164_a017_cell":answer,
                }))
                .unwrap();
                let receipt = web.view()["decision"].clone();
                assert_eq!(receipt["type"], "c164_receipt");
                assert_ne!(receipt["decision_id"], plow["decision_id"]);
                let index = receipt["options"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .position(|label| label == "新しい羊を放す")
                    .unwrap();
                web.resolve_decision(&json!({
                    "decision_id":receipt["decision_id"],"c164_receipt":index,
                }))
                .unwrap();
                if harvest {
                    assert_eq!(web.view()["harvest"]["phase"], "feeding");
                    web.harvest(
                        &json!({"feeding":agricola_re_ai::harvest::FeedingPlan::default()}),
                    )
                    .unwrap();
                    let preview: Vec<agricola_re_ai::model::Player> =
                        serde_json::from_value(web.view()["harvest"]["preview"]["players"].clone())
                            .unwrap();
                    let birth = agricola_re_ai::breeding::BreedingPlan::simple(&preview[0]);
                    web.harvest(&json!({"breeding":birth})).unwrap();
                }
                let game = saved_web_game(&web);
                assert_eq!(game.public.players[0].fields(), usize::from(accept_plow));
                assert_eq!(
                    matches!(game.public.players[0].farm[cell].tile, Tile::Field { .. }),
                    accept_plow
                );
                assert_eq!(game.public.players[0].sheep_gained_excluding_breeding, 1);
                if harvest {
                    assert_eq!(game.public.round, 10);
                }
            }
        }
    }
}

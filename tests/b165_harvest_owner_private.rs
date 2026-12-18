use agricola_re_ai::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::game_provider_harvest::{Choice, GrainField};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn before_r4_last(owner_last: bool) -> (Game, Action) {
    for seed in 20..28 {
        let mut deck = card_set_for_game(4, true);
        assert!(deck.definition("B165").is_none());
        deck.definitions.push(CardDefinition {
            id: "B165".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![],
        });
        let mut hands = vec![vec!["B165".into()], vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = deck
                .definitions
                .iter()
                .filter(|c| c.id != "B165" && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    pool.by_ref()
                        .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                        .map(|c| c.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed,
                ..Config::default()
            },
            deck,
            hands,
            usize::from(owner_last),
        )
        .unwrap();
        let mut planted = false;
        loop {
            let legal = game.legal_spaces();
            let owner = game.public.active_player == 0;
            let first = game.public.workers_placed[0] == 0;
            let (space, detail) = match (game.public.round, owner, first) {
                (1, true, true) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "B165".into(),
                    },
                ),
                (1, true, false) => (Space::Farmland, Detail::Plow { cell: 2 }),
                (2, true, true) => (Space::GrainSeeds, Detail::None),
                (2..=4, true, _)
                    if !planted
                        && game.public.players[0].supply.grain > 0
                        && legal.contains(&Space::GrainUtilization) =>
                {
                    planted = true;
                    (
                        Space::GrainUtilization,
                        Detail::Sow {
                            plantings: vec![Plant {
                                cell: 2,
                                crop: Crop::Grain,
                                extra: false,
                            }],
                            bake: 0,
                        },
                    )
                }
                _ => {
                    let space = [
                        Space::DayLaborer,
                        Space::Fishing,
                        Space::Forest,
                        Space::ClayPit,
                        Space::ReedBank,
                        Space::Grove,
                        Space::Copse,
                        Space::TravelingPlayers,
                        Space::Hollow,
                        Space::MeetingPlace,
                    ]
                    .into_iter()
                    .find(|s| legal.contains(s))
                    .unwrap();
                    (space, Detail::None)
                }
            };
            let action = Action { space, detail };
            if game.public.round == 4 && game.public.workers_placed.iter().sum::<u8>() == 7 {
                if !planted {
                    break;
                }
                if owner_last {
                    assert_eq!(game.public.active_player, 0);
                }
                return (game, action);
            }
            game.apply(action).unwrap();
        }
    }
    panic!("no R4 fixture with revealed Grain Utilization");
}

#[test]
fn ordinary_final_worker_pauses_for_real_owner_before_r4_fields() {
    let (mut open, last) = before_r4_last(false);
    let Transition::Paused(p) = open.apply_with_decisions(last).unwrap() else {
        panic!("missing pre-harvest owner decision")
    };
    assert_eq!(p.player, 0);
    assert_eq!(
        p.kind,
        PendingKind::GameProvider {
            fields: vec![GrainField::Farm(2)]
        }
    );
    let bytes = open.save_json().unwrap();
    let restored = Game::load_json(&bytes).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    for accept in [false, true] {
        let mut game = restored.clone();
        let mut receipt = AnimalPlan::discard_all(Animal::Boar, 1);
        receipt.pet = true;
        receipt.discard = 0;
        let aborted = game.resolve_pending_and_resume(PendingResolution::GameProvider {
            refresh_plans: false,
            choice: Some(Choice {
                payment: vec![GrainField::Farm(7)],
                boars: receipt.clone(),
            }),
        });
        assert!(aborted.is_err());
        assert_eq!(game.save_json().unwrap(), bytes);
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::GameProvider {
                refresh_plans: false,
                choice: accept.then_some(Choice {
                    payment: vec![GrainField::Farm(2)],
                    boars: receipt
                })
            })
            .unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].pet, accept.then_some(Animal::Boar));
        let final_bytes = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&final_bytes).unwrap().save_json().unwrap(),
            final_bytes
        );
    }
}

#[test]
fn web_b165_reestimates_feeding_and_breeding_after_the_owners_choice() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let (board, last) = before_r4_last(true);
    let mut original = Session::new(board.config.clone()).unwrap();
    let mut wrapper = original.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    original.import_save(&wrapper).unwrap();
    original.play(&json!(last)).unwrap();
    let offered = original.view()["decision"].clone();
    assert_eq!(offered["type"], "game_provider");
    assert_eq!(original.view()["harvest"], Value::Null);
    let mut result = Vec::new();
    for accept in [false, true] {
        let mut web = original.clone();
        assert!(web.resolve_decision(&json!({"decision_id":offered["decision_id"],"game_provider":[{"kind":"farm","field":99}]})).is_err());
        assert_eq!(web.view()["decision"], offered);
        web.resolve_decision(&json!({"decision_id":offered["decision_id"],"game_provider":if accept {offered["fields"].clone()} else {Value::Null}})).unwrap();
        let feeding = web.view()["harvest"].clone();
        assert_eq!(feeding["phase"], "feeding");
        assert_ne!(feeding["decision_id"], offered["decision_id"]);
        let owner = &feeding["preview"]["players"][0];
        assert_eq!(
            owner["pet"],
            if accept { json!("boar") } else { Value::Null }
        );
        result.push(owner["supply"]["grain"].as_u64().unwrap());
        let preview: agricola_re_ai::model::PublicState =
            serde_json::from_value(feeding["preview"].clone()).unwrap();
        assert_eq!(
            preview.players[0].farm[2].tile,
            agricola_re_ai::model::Tile::Field {
                crop: Some(Crop::Grain),
                remaining: if accept { 1 } else { 2 }
            }
        );
        web.harvest(&json!({"decision_id":feeding["decision_id"],"cube_cutter":true,"feeding":FeedingPlan::default()})).unwrap();
        let breeding = web.view()["harvest"].clone();
        assert_eq!(breeding["phase"], "breeding");
        web.harvest(&json!({"decision_id":breeding["decision_id"],"cube_cutter":true,"breeding":BreedingPlan { births: vec![], before_birth: None }})).unwrap();
        let saved = web.export_save().unwrap();
        let actual = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(actual.public.round, 5);
        assert_eq!(
            serde_json::from_str::<Value>(&actual.save_json().unwrap()).unwrap(),
            saved["game"]
        );
    }
    assert_eq!(
        result[0], result[1],
        "payment removes one token from the stack but does not itself place grain in hand"
    );
}

#[test]
#[ignore = "generate the private browser save fixture"]
fn export_b165_owner_browser_fixture() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let (board, last) = before_r4_last(true);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    println!(
        "B165_PRIVATE_FIXTURE={}",
        json!({"save_text":web.export_save().unwrap().to_string(),"space":last.space})
    );
}

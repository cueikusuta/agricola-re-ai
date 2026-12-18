use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
fn r4_fixture(players: usize, seed: u64) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B003".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B003");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                deck.by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement))
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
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
    let mut changed_starter = false;
    while !g.will_harvest_after_work() {
        let seat = g.public.active_player;
        let round = g.public.round;
        let legal = g.legal_spaces();
        let space = if round == 3 && seat == 1 && !changed_starter {
            changed_starter = true;
            Space::MeetingPlace
        } else {
            [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::Copse,
                Space::Grove,
                Space::TravelingPlayers,
                Space::Farmland,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("filler for every seat")
        };
        let detail = if space == Space::Farmland {
            Detail::Plow { cell: 0 }
        } else {
            Detail::None
        };
        g.apply(Action { space, detail }).unwrap();
    }
    assert!(changed_starter);
    assert_eq!(g.public.round, 4);
    assert_eq!(g.public.active_player, 0);
    assert!(g.legal_spaces().contains(&Space::MeetingPlace));
    assert!(g.cards.hands[0].iter().any(|card| card == "B003"));
    g
}

#[test]
fn the_last_worker_can_save_the_private_draw_then_pass_and_finish_harvest() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [3, 4] {
        for seed in [7, 17, 27] {
            let game = r4_fixture(players, seed);
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut save = session.export_save().unwrap();
            save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&save).unwrap();
            session
                .play(&json!({"space":"meeting_place","detail":{"PlayMinor":{"card_id":"B003"}}}))
                .unwrap();
            let offer = session.view()["decision"].clone();
            let drawn = offer["drawn_card"].as_str().unwrap();
            assert_eq!(offer["type"], "b003_moonshine");
            let paused = session.export_save().unwrap();
            let mut restored = Session::new(game.config.clone()).unwrap();
            restored.import_save(&paused).unwrap();
            assert_eq!(restored.view()["decision"], offer);
            assert!(restored
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"cancel":true}))
                .is_err());
            assert_eq!(restored.view()["decision"], offer);
            restored
                .resolve_decision(
                    &json!({"decision_id":offer["decision_id"],"moonshine_pay":false}),
                )
                .unwrap();
            assert_eq!(restored.view()["harvest"]["phase"], "feeding");
            restored
                .harvest(&json!({"feeding":agricola_re_ai::harvest::FeedingPlan::default()}))
                .unwrap();
            assert_eq!(restored.view()["harvest"]["phase"], "breeding");
            restored
                .harvest(&json!({"breeding":{"births":[]}}))
                .unwrap();
            let saved = restored.export_save().unwrap();
            let state = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(state.public.round, 5);
            assert!(state.cards.hands[1].iter().any(|id| id == drawn));
            assert!(state.cards.hands[1].iter().any(|id| id == "B003"));
            assert!(!state.cards.hands[0].iter().any(|id| id == drawn));
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&state.save_json().unwrap()).unwrap(),
                saved["game"]
            );
        }
    }
}

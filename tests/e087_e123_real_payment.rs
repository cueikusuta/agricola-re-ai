//! True E087/E123 compound payment through the normal round-seven Web path.

use agricola_re_ai::card_stack::{get_stack, CardStackToken};
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Config, Game, Good, House, PublicState, Space};
use agricola_re_ai::web::Session;
use serde_json::json;

fn stack(state: &PublicState) -> Vec<Good> {
    get_stack(&state.card_stacks, 0, "E123")
        .expect("the actually played E123 card has a pile")
        .items
        .iter()
        .map(|token| match token {
            CardStackToken::Good(good) => *good,
            _ => panic!("E123 must contain building resources"),
        })
        .collect()
}

fn work(game: &mut Game, player: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, player);
    game.apply(Action { space, detail }).unwrap();
}

#[test]
fn e087_e123_real_r7_discount_spends_actual_top_clay_and_replays() {
    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["E087".to_owned(), "E123".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards.definitions.iter().filter(|card| {
            card.kind == kind && !["E087", "E123"].contains(&card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = if seat == 0 && kind == CardKind::Occupation {
                2
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 87123,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, cards, hands, 1).unwrap();
    for round in 1..=7 {
        assert_eq!(game.public.round, round);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        if round <= 2 {
            let card_id = if round == 1 { "E087" } else { "E123" };
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: card_id.to_owned(),
                },
            );
        } else {
            work(&mut game, 0, Space::ReedBank, Detail::None);
        }
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        if round == 7 {
            break;
        }
        work(&mut game, 0, Space::DayLaborer, Detail::None);
    }
    assert_eq!(game.public.active_player, 0);
    let owner = &game.public.players[0];
    assert_eq!(owner.house, House::Wood);
    assert_eq!(owner.rooms(), 2);
    assert_eq!(owner.supply.clay, 0, "no direct clay or clay gathering");
    assert!(owner.supply.reed >= 1);
    for id in ["E087", "E123"] {
        assert!(owner.played_cards.iter().any(|card| card == id));
    }
    let full = vec![
        Good::Stone,
        Good::Clay,
        Good::Stone,
        Good::Reed,
        Good::Wood,
        Good::Clay,
    ];
    assert_eq!(stack(&game.public), full);

    // Use the ordinary Web last-worker path from a genuine replayable save.
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "work_phase_end_renovate");
    assert_eq!(offer["source_card"], "E087");
    let id = offer["decision_id"].as_u64().unwrap();
    let choices = offer["options"].as_array().unwrap();
    let material = choices
        .iter()
        .find(|option| option["choice"] == "material" && option["target_house"] == "clay")
        .expect("one top clay from E123 and one reed from stock are sufficient");
    assert_eq!(material["e123_pile"], json!([{"good":"clay","amount":1}]));
    assert_eq!(material["stock"], json!([{"good":"reed","amount":1}]));
    assert!(
        !choices.iter().any(|option| option["choice"] == "reed"),
        "two clay are not payable: the next E123 item is wood"
    );

    let paused = session.export_save().unwrap();
    let before: PublicState = serde_json::from_value(session.view()["public"].clone()).unwrap();
    assert_eq!(stack(&before), full);
    let illegal = json!({"decision_id":id,"e087_choice":"reed","target_house":"clay"});
    assert!(session.resolve_decision(&illegal).is_err());
    assert_eq!(session.export_save().unwrap()["game"], paused["game"]);

    for accept in [false, true] {
        let mut restored = Session::new(game.config.clone()).unwrap();
        restored.import_save(&paused).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        let answer = if accept {
            json!({"decision_id":id,"e087_choice":"material","target_house":"clay"})
        } else {
            json!({"decision_id":id,"e087_choice":"decline"})
        };
        restored.resolve_decision(&answer).unwrap();
        let after: PublicState = serde_json::from_value(restored.view()["public"].clone()).unwrap();
        assert_eq!(
            after.players[0].house,
            if accept { House::Clay } else { House::Wood }
        );
        assert_eq!(after.players[0].supply.clay, 0);
        assert_eq!(
            after.players[0].supply.reed,
            before.players[0].supply.reed - u32::from(accept)
        );
        assert_eq!(stack(&after), full[..full.len() - usize::from(accept)]);
        assert_eq!(after.workers_placed, before.workers_placed);
        assert_eq!(after.players[1].supply, before.players[1].supply);
        assert_eq!(restored.view()["harvest"]["phase"], "feeding");
        restored
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        assert_eq!(restored.view()["harvest"]["phase"], "breeding");
        restored
            .harvest(&json!({"breeding":{"births":[]}}))
            .unwrap();
        assert_eq!(restored.view()["public"]["round"], 8);
        let completed = restored.export_save().unwrap();
        let replayed = Game::load_json(&completed["game"].to_string()).unwrap();
        assert_eq!(stack(&replayed.public), full[..full.len() - usize::from(accept)]);
        let public = restored.view()["public"].clone();
        restored.import_save(&completed).unwrap();
        assert_eq!(restored.view()["public"], public);
        assert_eq!(
            Game::load_json(&restored.export_save().unwrap()["game"].to_string())
                .unwrap()
                .state_hash(),
            replayed.state_hash()
        );
    }
}

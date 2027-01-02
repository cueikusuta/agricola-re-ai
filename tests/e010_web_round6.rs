//! Real R6 Straw Hat relocation through the public Web Session and save replay.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::Transition;
use agricola_re_ai::web::Session;
use serde_json::{json, Value};

fn work(game: &mut Game, actor: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, actor);
    game.apply(Action { space, detail }).unwrap();
}

fn r6_offer() -> Session {
    let set = card_set_for_game(2, true);
    assert!(set.definition("E010").is_some());
    let mut hands = vec![vec!["E010".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E010");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 10003,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E010".to_owned(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    for round in 2..=5 {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let space = if round == 2 || round == 5 {
            Space::ReedBank
        } else {
            Space::DayLaborer
        };
        work(&mut game, 0, space, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
    }
    assert_eq!(game.public.round, 6);
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.active_player, 1);
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        }).unwrap(),
        Transition::Paused(ref decision) if decision.player == 0
    ));
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    session
}

#[test]
fn e010_real_r6_web_owner_build_food_decline_and_save_replay() {
    let mut session = r6_offer();
    let view = session.view();
    let decision = &view["decision"];
    assert_eq!(decision["source_card"], "E010");
    assert_eq!(decision["op"]["op"], "relocate_farmland_worker_or_food");
    assert_eq!(view["public"]["round"], 6);
    assert!(decision["options"].as_array().unwrap().contains(&json!("farm_expansion")));
    assert!(!decision["options"].as_array().unwrap().contains(&json!("farmland")));
    let id = decision["decision_id"].as_u64().unwrap();
    let before = session.export_save().unwrap();
    let game = Game::load_json(&before["game"].to_string()).unwrap();
    let owner = &game.public.players[0];
    assert!(owner.supply.wood >= 5 && owner.supply.reed >= 2);
    assert_eq!(owner.rooms(), 2);
    assert!(session.resolve_decision(&json!({
        "decision_id":id,
        "returning_home_response":{"space":"farm_expansion","detail":"None"}
    })).is_err());
    assert_eq!(session.export_save().unwrap()["game"], before["game"]);

    for choice in [
        json!({"space":"farm_expansion","detail":{"Build":{"rooms":[1],"stables":[]}}}),
        json!("food"),
        Value::Null,
    ] {
        let mut restored = Session::new(game.config.clone()).unwrap();
        restored.import_save(&before).unwrap();
        assert_eq!(restored.view()["decision"], *decision);
        restored.resolve_decision(&json!({
            "decision_id":id,"returning_home_response":choice.clone()
        })).unwrap();
        let after = restored.export_save().unwrap();
        let played = Game::load_json(&after["game"].to_string()).unwrap();
        let result = &played.public.players[0];
        assert_eq!(played.public.round, 7);
        assert_eq!(result.rooms(), 2 + usize::from(choice.is_object()));
        assert_eq!(result.supply.wood, owner.supply.wood - 5 * u32::from(choice.is_object()));
        assert_eq!(result.supply.reed, owner.supply.reed - 2 * u32::from(choice.is_object()));
        assert_eq!(result.supply.food, owner.supply.food + u32::from(choice == "food"));
        assert_eq!(played.public.players[1].supply, game.public.players[1].supply);
        assert_eq!(played.public.players[1].rooms(), game.public.players[1].rooms());
        let mut replay = Session::new(game.config.clone()).unwrap();
        replay.import_save(&after).unwrap();
        assert_eq!(replay.view()["public"], restored.view()["public"]);
        assert_eq!(Game::load_json(&replay.export_save().unwrap()["game"].to_string()).unwrap().state_hash(), played.state_hash());
    }
}

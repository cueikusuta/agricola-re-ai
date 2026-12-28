use super::*;

#[test]
fn d102_real_return_stable_web_parent_and_minor_child_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| !["D102", "B008"].contains(&card.id.as_str()));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 102,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, space, detail| {
        game.apply(Action { space, detail }).unwrap();
    };
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::ClayPit, Detail::None);
    work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D102".into(),
        },
    );
    work(&mut game, Space::Fishing, Detail::None);
    assert_eq!(game.public.round, 2);
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::ClayPit, Detail::None);
    work(
        &mut game,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![1, 2],
        },
    );
    assert_eq!(game.public.players[0].supply.grain, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));
    let parent = session.view()["decision"].clone();
    assert_eq!(parent["type"], "return_stable_for_minor");
    assert_eq!(parent["cells"], json!([1, 2]));
    let parent_id = parent["decision_id"].as_u64().unwrap();
    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], parent);
    let owner_before = restored.game.public.players[0].supply.clone();
    assert!(restored
        .resolve_decision(&json!({"decision_id":parent_id,"return_stable_cell":0}))
        .is_err());
    assert_eq!(restored.export_save().unwrap(), saved);

    let mut declined = restored.clone();
    declined
        .resolve_decision(&json!({"decision_id":parent_id}))
        .unwrap();
    assert_eq!(declined.game.public.round, 3);
    assert_eq!(declined.game.public.players[0].supply, owner_before);
    assert!(declined.game.public.players[0].farm[1].stable);
    assert!(declined.game.public.players[0].farm[2].stable);

    restored
        .resolve_decision(&json!({"decision_id":parent_id,"return_stable_cell":2}))
        .unwrap();
    let owner = &restored.game.public.players[0];
    assert!(owner.farm[1].stable);
    assert!(!owner.farm[2].stable);
    assert_eq!(owner.supply.wood, owner_before.wood + 1);
    assert_eq!(owner.supply.grain, 1);
    assert_eq!(owner.supply.food, owner_before.food + 1);
    let child = restored.view()["decision"].clone();
    assert_eq!(child["type"], "d102_minor_improvement");
    assert_eq!(child["declinable"], true);
    let child_id = child["decision_id"].as_u64().unwrap();
    let b008 = child["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["card_id"] == "B008")
        .unwrap();
    let index = b008["index"].as_u64().unwrap();
    let child_save = restored.export_save().unwrap();
    for accept in [false, true] {
        let mut branch = Session::new(restored.game.config.clone()).unwrap();
        branch.import_save(&child_save).unwrap();
        assert_eq!(branch.view()["decision"], child);
        for invalid in [
            json!({"decision_id":child_id,"option":999}),
            json!({"decision_id":child_id}),
            json!({"decision_id":parent_id,"option":index}),
        ] {
            assert!(branch.resolve_decision(&invalid).is_err());
            assert_eq!(branch.export_save().unwrap(), child_save);
        }
        branch
            .resolve_decision(&json!({
                "decision_id":child_id,
                "option":accept.then_some(index),
            }))
            .unwrap();
        assert_eq!(branch.game.public.round, 3);
        let owner = &branch.game.public.players[0];
        assert!(owner.farm[1].stable);
        assert!(!owner.farm[2].stable);
        assert_eq!(owner.supply.grain, u32::from(!accept));
        assert_eq!(owner.supply.vegetable, u32::from(accept));
        assert_eq!(
            branch.game.cards.hands[1].iter().any(|id| id == "B008"),
            accept
        );
        let save = branch.export_save().unwrap();
        let mut replay = Session::new(branch.game.config.clone()).unwrap();
        replay.import_save(&save).unwrap();
        assert_eq!(replay.game.public, branch.game.public);
    }
}

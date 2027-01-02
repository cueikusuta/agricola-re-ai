use super::*;
use crate::pending::{PendingKind, PendingResolution, Transition};

fn e005_filler(kind: crate::cards::CardKind, index: usize) -> crate::cards::CardDefinition {
    crate::cards::CardDefinition {
        use_limit: None,
        id: format!("E005_WEB_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: match kind {
            crate::cards::CardKind::Occupation => vec![],
            crate::cards::CardKind::MinorImprovement => vec![(Good::Food, 20)],
            crate::cards::CardKind::MultiType => vec![],
        },
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

fn real_card(players: usize, id: &str) -> crate::cards::CardDefinition {
    crate::cards::card_set_for_game(players, true)
        .definitions
        .iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must exist in the {players}-player pool"))
        .clone()
}

fn two_player_e005_game() -> Game {
    let mut definitions = vec![real_card(2, "E005")];
    for kind in [
        crate::cards::CardKind::Occupation,
        crate::cards::CardKind::MinorImprovement,
    ] {
        for index in 0..14 {
            definitions.push(e005_filler(kind, index));
        }
    }
    let set = crate::cards::CardSet { definitions };
    set.validate(2)
        .expect("the two-player E005 web set must be valid");
    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| e005_filler(crate::cards::CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| e005_filler(crate::cards::CardKind::MinorImprovement, index).id)
            .collect()
    };
    let mut seat0 = occupations(0..7);
    seat0.push("E005".to_string());
    seat0.extend(minors(0..6));
    let seat1: Vec<String> = occupations(7..14)
        .into_iter()
        .chain(minors(6..13))
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 5,
            additional_action_space_enabled: false,
        },
        set,
        vec![seat0, seat1],
        0,
    )
    .expect("the two-player E005 web game must set up")
}

fn three_player_b131_e005_game() -> Game {
    let mut definitions = vec![real_card(3, "B131"), real_card(3, "E005")];
    for kind in [
        crate::cards::CardKind::Occupation,
        crate::cards::CardKind::MinorImprovement,
    ] {
        for index in 0..20 {
            definitions.push(e005_filler(kind, index));
        }
    }
    let set = crate::cards::CardSet { definitions };
    set.validate(3)
        .expect("the three-player B131 and E005 web set must be valid");
    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| e005_filler(crate::cards::CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| e005_filler(crate::cards::CardKind::MinorImprovement, index).id)
            .collect()
    };
    let mut seat0 = vec!["B131".to_string()];
    seat0.extend(occupations(0..6));
    seat0.push("E005".to_string());
    seat0.extend(minors(0..6));
    let seat1: Vec<String> = occupations(6..13)
        .into_iter()
        .chain(minors(6..13))
        .collect();
    let seat2: Vec<String> = occupations(13..20)
        .into_iter()
        .chain(minors(13..20))
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 11,
            additional_action_space_enabled: false,
        },
        set,
        vec![seat0, seat1, seat2],
        0,
    )
    .expect("the three-player B131 and E005 web game must set up")
}

fn reach_b131_forest_pending(game: &mut Game) {
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B131".to_string(),
            },
        })
        .expect("B131 must be playable at Lessons");
    assert!(matches!(transition, Transition::Completed));
    for space in [Space::Fishing, Space::DayLaborer] {
        let transition = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|err| panic!("filler {space:?} failed: {err}"));
        assert!(matches!(transition, Transition::Completed));
    }
    assert_eq!(game.public.active_player, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest must be legal on seat 0's second turn");
    assert!(
        matches!(transition, Transition::Paused(_)),
        "B131 must pause after Forest: {transition:?}"
    );
    assert!(matches!(
        &game.pending().expect("B131 pending").kind,
        PendingKind::GrantedAction {
            source_card,
            action: crate::turn_flow_ops::GrantedActionKind::PlayMinorImprovement,
            trigger_space: Space::Forest,
            optional: true,
        } if source_card == "B131"
    ));
}

/// Another seat's E005 NightLoot decision is never exposed to the human seat,
/// and the Web answer endpoint rejects it without touching the saved state.
#[test]
fn e005_web_rejects_a_foreign_owners_night_loot_answer() {
    let mut game = two_player_e005_game();
    let transition = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E005".to_string(),
            },
        })
        .expect("seat 0 must be able to play E005 on Meeting Place");
    assert!(matches!(transition, Transition::Paused(_)));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "e005_night_loot");
    let id = decision["decision_id"].as_u64().unwrap();
    let offered = decision["available_goods"]
        .as_array()
        .expect("offered goods")
        .iter()
        .map(|good| serde_json::from_value::<Good>(good.clone()).unwrap())
        .collect::<Vec<_>>();
    assert!(offered.len() >= 3);
    let chosen = vec![offered[offered.len() - 2], offered[offered.len() - 1]];

    let mut foreign = session.clone();
    foreign.game.pending_mut().unwrap().player = 1;
    assert_eq!(
        foreign.view()["decision"],
        Value::Null,
        "another seat's E005 decision is never shown to the human seat"
    );
    let foreign_before = foreign.export_save().unwrap();
    for input in [
        json!({"decision_id": id, "goods": chosen}),
        json!({"decision_id": id, "goods": [chosen[0], chosen[0]]}),
    ] {
        assert!(foreign.resolve_decision(&input).is_err());
        assert_eq!(foreign.export_save().unwrap(), foreign_before);
    }
    assert_eq!(foreign.game.pending().unwrap().player, 1);
    assert_eq!(
        foreign.game.pending().unwrap().kind,
        PendingKind::NightLoot {
            source_card: "E005".into(),
            available_goods: offered.clone(),
            count: 2,
            trigger_space: Space::MeetingPlace,
        }
    );

    let before_answer = session.game.public.players[0].supply.clone();
    session
        .resolve_decision(&json!({"decision_id": id, "goods": chosen.clone()}))
        .unwrap();
    assert_eq!(session.view()["decision"], Value::Null);
    let after_answer = &session.game.public.players[0].supply;
    assert_eq!(
        after_answer.food, before_answer.food,
        "the 2 food cost was paid before the resource choice"
    );
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            after_answer.get(good) - before_answer.get(good),
            u32::from(chosen.contains(&good))
        );
    }
    assert!(session.game.cards.hands[1].iter().any(|id| id == "E005"));
    assert!(session
        .game
        .public
        .players
        .iter()
        .all(|player| player.played_cards.iter().all(|id| id != "E005")));
}

/// B131's granted play reaches E005 through the real Web view and decision
/// path: 3+ building types open the owner's `e005_night_loot` choice, while
/// fewer than two types omit E005 from the offer and reject it atomically.
#[test]
fn e005_web_b131_grant_opens_owner_choice_and_drops_e005_below_two_types() {
    let mut game = three_player_b131_e005_game();
    reach_b131_forest_pending(&mut game);
    let config = game.config.clone();
    let mut session = Session::new(config.clone()).unwrap();
    session.game = game;
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "b131_minor_improvement");
    let e005_index = decision["options"]
        .as_array()
        .expect("B131 options")
        .iter()
        .position(|option| option["card_id"] == "E005")
        .expect("E005 must be offered through B131 with 3+ types");
    let id = decision["decision_id"].as_u64().unwrap();
    let before = session.game.public.players[0].supply.clone();
    let before_acc = session.game.public.accumulations.clone();
    let offered = crate::on_play_real_actions::e005_available_goods(&before_acc, 3);
    assert!(offered.len() >= 3);
    let chosen = vec![offered[offered.len() - 2], offered[offered.len() - 1]];

    session
        .resolve_decision(&json!({"decision_id": id, "option": e005_index}))
        .unwrap();
    let child = session.view()["decision"].clone();
    assert_eq!(child["type"], "e005_night_loot");
    assert_eq!(child["count"], 2);
    assert_eq!(child["available_goods"], json!(offered));
    assert_eq!(session.game.public.players[0].supply.food, before.food - 2);
    assert_eq!(session.game.public.accumulations, before_acc);
    assert!(session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E005"));

    let child_save = session.export_save().unwrap();
    let mut restored = Session::new(config).unwrap();
    restored.import_save(&child_save).unwrap();
    assert_eq!(restored.view()["decision"]["type"], "e005_night_loot");
    let child_id = child["decision_id"].as_u64().unwrap();
    restored
        .resolve_decision(&json!({"decision_id": child_id, "goods": chosen.clone()}))
        .unwrap();
    let after = &restored.game.public.players[0].supply;
    assert_eq!(after.food, before.food - 2);
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            after.get(good) - before.get(good),
            u32::from(chosen.contains(&good)),
            "{good:?} delta must follow the owner's B131 E005 choice"
        );
    }
    assert!(restored.game.cards.hands[1].iter().any(|id| id == "E005"));
    assert!(restored
        .game
        .public
        .players
        .iter()
        .all(|player| player.played_cards.iter().all(|id| id != "E005")));
    assert!(restored.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B131"));
    assert!(
        restored.game.log.events.iter().any(|event| {
            event.kind == "work"
                && event.player == Some(0)
                && event.payload["Work"]["action"]["space"] == serde_json::json!(Space::Forest)
        }),
        "the Forest worker step commits after the child E005 answer"
    );
    restored.game.validate().unwrap();

    let mut low = three_player_b131_e005_game();
    low.public.accumulations.clear();
    low.public.accumulations.insert(Space::Forest, 3);
    low.public.accumulations.insert(Space::ClayPit, 1);
    reach_b131_forest_pending(&mut low);
    let low_config = low.config.clone();
    let mut low_session = Session::new(low_config).unwrap();
    low_session.game = low;
    let low_decision = low_session.view()["decision"].clone();
    assert_eq!(low_decision["type"], "b131_minor_improvement");
    assert!(
        !low_decision["options"]
            .as_array()
            .expect("B131 options")
            .iter()
            .any(|option| option["card_id"] == "E005"),
        "E005 must not be offered through B131 with fewer than two types"
    );
    let low_before = low_session.game.save_json().unwrap();
    assert!(low_session
        .game
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::PlayMinor {
                card_id: "E005".into(),
            }),
        })
        .is_err());
    assert_eq!(low_session.game.save_json().unwrap(), low_before);
}

//! Issue #4370: replay the real E088 opening offer after two paid renovations.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space};
use agricola_re_ai::pending::Transition;
use agricola_re_ai::web::Session;
use serde_json::json;

fn setup() -> Game {
    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["E088".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E088");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        cards,
        hands,
        0,
    )
    .unwrap()
}

fn next_action(game: &Game) -> Action {
    let legal = game.legal_spaces();
    let owner = &game.public.players[0];
    let action = |space, detail| Action { space, detail };
    if game.public.active_player == 0 {
        if !owner.played_cards.iter().any(|card| card == "E088")
            && legal.contains(&Space::Lessons)
        {
            return action(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E088".to_owned(),
                },
            );
        }
        let renovate = match owner.house {
            House::Wood => owner.supply.clay >= 2 && owner.supply.reed >= 1,
            House::Clay => owner.supply.stone >= 2 && owner.supply.reed >= 1,
            House::Stone => false,
        };
        if renovate && legal.contains(&Space::HouseRedevelopment) {
            return action(
                Space::HouseRedevelopment,
                Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            );
        }
        for (needed, space) in [
            (owner.supply.reed < 2, Space::ReedBank),
            (owner.house == House::Wood && owner.supply.clay < 2, Space::ClayPit),
            (owner.house != House::Stone && owner.supply.stone < 2, Space::WesternQuarry),
            (owner.supply.wood < 3, Space::Forest),
        ] {
            if needed && legal.contains(&space) {
                return action(space, Detail::None);
            }
        }
    }
    // Both people stay in their own ordinary turn order. The other person
    // prefers food, leaving the owner's renovation accumulation spaces free.
    let space = [
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("ordinary filler action");
    action(space, Detail::None)
}

#[test]
fn e088_real_stone_renovations_open_fences_and_replay_owner_answer() {
    let mut game = setup();
    let mut reached = false;
    for _ in 0..52 {
        let action = next_action(&game);
        if matches!(game.apply_with_decisions(action).unwrap(), Transition::Paused(_)) {
            reached = true;
            break;
        }
    }
    assert!(reached, "an opening offer must be reached before R14");
    let owner = &game.public.players[0];
    assert_eq!(owner.house, House::Stone);
    assert_eq!(owner.rooms(), 2);
    assert!(owner.played_cards.iter().any(|card| card == "E088"));
    assert!(owner.fences.is_empty());
    assert!(owner.supply.wood >= 3);

    // Import the actual recorded game, not a synthetic board or resource
    // snapshot. This must pass the production replay/state-hash guard.
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut saved = session.export_save().unwrap();
    saved["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&saved).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "fence_master");
    assert_eq!(offer["source_card"], "E088");
    let id = offer["decision_id"].as_u64().unwrap();
    let tier = offer["tiers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tier| tier["wood"] == 3)
        .expect("the four-fence tier");
    assert_eq!(tier["fences"], 4);
    let proposals = tier["proposals"].as_array().unwrap();
    assert!(proposals.len() > 1);
    let chosen = &proposals[1]["pastures"];
    let regions: Vec<Vec<usize>> = serde_json::from_value(chosen.clone()).unwrap();
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].len(), 1);
    let paused = session.export_save().unwrap();
    let invalid = json!({"decision_id":id,"wood":2,"detail":{"Fence":{"pastures":chosen}}});
    assert!(session.resolve_decision(&invalid).is_err());
    assert_eq!(session.export_save().unwrap()["game"], paused["game"]);

    for accept in [false, true] {
        let response = if accept {
            json!({"decision_id":id,"wood":3,"detail":{"Fence":{"pastures":chosen}}})
        } else {
            json!({"decision_id":id,"wood":null})
        };
        let mut restored = Session::new(game.config.clone()).unwrap();
        restored.import_save(&paused).unwrap();
        assert_eq!(restored.view()["decision"], offer);
        restored.resolve_decision(&response).unwrap();
        let completed = restored.export_save().unwrap();
        let replayed = Game::load_json(&completed["game"].to_string()).unwrap();
        let player = &replayed.public.players[0];
        assert_eq!(player.supply.wood, owner.supply.wood - 3 * u32::from(accept));
        if accept {
            assert_eq!(player.fences.len(), 4);
            assert_eq!(player.pastures.len(), 1);
            assert_eq!(player.pastures[0].cells, regions[0]);
        } else {
            assert_eq!(player.fences, owner.fences);
        }
        assert_eq!(replayed.public.players[1].fences, game.public.players[1].fences);
        assert_eq!(replayed.public.players[1].supply, game.public.players[1].supply);
        let public = restored.view()["public"].clone();
        restored.import_save(&completed).unwrap();
        assert_eq!(restored.view()["public"], public);
        assert_eq!(
            Game::load_json(&restored.export_save().unwrap()["game"].to_string()).unwrap().state_hash(),
            replayed.state_hash()
        );
    }
}

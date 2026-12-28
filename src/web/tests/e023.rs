use super::*;

#[test]
fn e023_real_last_plow_opens_apiary_before_manual_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Crop, Tile};
    let mut set = card_set_for_game(2, true);
    set.definitions.retain(|card| card.id != "D130");
    let named = ["A104", "A105", "A112", "A101", "E023"];
    set.definitions
        .sort_by_key(|card| !named.contains(&card.id.as_str()));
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
            seed: 3600,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (occupation, second) in [
        ("A104", Space::Fishing),
        ("A105", Space::Fishing),
        ("A112", Space::Fishing),
        ("A101", Space::MeetingPlace),
    ] {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: occupation.into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        let detail = if second == Space::MeetingPlace {
            Detail::PlayMinor {
                card_id: "E023".into(),
            }
        } else {
            Detail::None
        };
        game.apply(Action {
            space: second,
            detail,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 5);
    assert!(game.public.players[0]
        .played_cards
        .contains(&"E023".to_owned()));
    for space in [
        Space::GrainSeeds,
        Space::Fishing,
        Space::DayLaborer,
        Space::MeetingPlace,
        Space::Forest,
        Space::Fishing,
        Space::ClayPit,
        Space::GrainSeeds,
        Space::Forest,
        Space::DayLaborer,
        Space::ClayPit,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.players[0].farm_fields(), 0);
    assert!(game.public.players[0].supply.grain > 0);
    assert!(crate::returning_home::apiary_sow_effects(&game).is_empty());
    assert!(!game
        .public
        .players
        .iter()
        .any(|player| player.played_cards.iter().any(|id| id == "C098")));
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::Farmland,"detail":Detail::Plow {cell}}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "apiary_sow");
    let plant = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|plant| plant["crop"] == json!(Crop::Grain))
        .unwrap()
        .clone();
    let id = offer["decision_id"].as_u64().unwrap();
    let saved = session.game.save_json().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":id.wrapping_add(1),"apiary_sow":plant}))
        .is_err());
    assert_eq!(session.game.save_json().unwrap(), saved);
    assert_eq!(Game::load_json(&saved).unwrap().public, session.game.public);
    for accepted in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,
                "apiary_sow":if accepted {plant.clone()} else {Value::Null}
            }))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("Apiary must resolve before manual feeding");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(projected.players[0].farm_fields(), 1);
        // In an accepted branch one grain is sown before field harvest:
        // one returns to stock in harvest and two remain on the new field.
        assert!(
            matches!(projected.players[0].farm[cell].tile,Tile::Field {crop,remaining}
            if if accepted {crop==Some(Crop::Grain)&&remaining==2} else {crop.is_none()&&remaining==0})
        );
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("Apiary preserves manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 8);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

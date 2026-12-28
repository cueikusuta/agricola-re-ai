use super::*;

#[test]
fn d130_b145_actual_web_wood_substitution_only_room_offer() {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(3, true);
    let featured = ["D130", "B145"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 3727,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |g: &mut Game, seat, space, detail| {
        assert_eq!(g.public.active_player, seat);
        g.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=2 {
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: (if round == 1 { "D130" } else { "B145" }).into(),
            },
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 2, Space::ClayPit, Detail::None);
        work(
            &mut game,
            0,
            if round == 1 {
                Space::DayLaborer
            } else {
                Space::Forest
            },
            Detail::None,
        );
        work(&mut game, 1, Space::Grove, Detail::None);
        work(&mut game, 2, Space::Hollow, Detail::None);
    }
    assert_eq!(game.public.round, 3);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 2, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::Grove, Detail::None);
    let owner = &game.public.players[0];
    assert!(featured.iter().all(|id| owner
        .played_cards
        .iter()
        .any(|played| played.as_str() == *id)));
    assert_eq!(owner.supply.reed, 0);
    assert_eq!(owner.supply.wood, 9);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Hollow,
        detail: Detail::None,
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["source_card"], "D130");
    assert_eq!(offer["player"], 0);
    assert_eq!(offer["payment"]["ordinary"], false);
    assert_eq!(offer["payment"]["wood"], 1);
    assert_eq!(offer["default_sites"], json!([]));
    let site = offer["valid_sites"][0].as_u64().expect("real site");
    let before = session.game.save_json().unwrap();
    assert!(session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"sites":[site]}))
        .is_err());
    assert_eq!(session.game.save_json().unwrap(), before);
    for build in [false, true] {
        let mut branch = session.clone();
        let sites = if build { json!([site]) } else { json!([]) };
        branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],
                "sites":sites,
                "wood_sites":sites
            }))
            .unwrap();
        assert_eq!(branch.game.public.round, 4);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.rooms(), 2 + usize::from(build));
        assert_eq!(owner.supply.wood, 9 - 6 * u32::from(build));
        assert_eq!(owner.supply.reed, 0);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn d130_web_last_worker_and_manual_harvest() {
    for (round, owner, build) in [(1, 0, false), (1, 1, true), (4, 0, true), (4, 1, true)] {
        let config = Config {
            players: 3,
            seed: 3727,
            ..Config::default()
        };
        let mut session = Session::new(config.clone()).unwrap();
        let game = &mut session.game;
        *game = Game::with_cards(config, crate::cards::card_set_for_game(3, true)).unwrap();
        let action = |space| Action {
            space,
            detail: Detail::None,
        };
        for r in 1..=round {
            for space in [
                Space::Forest,
                Space::ReedBank,
                Space::Fishing,
                Space::ClayPit,
                Space::GrainSeeds,
            ] {
                game.apply(action(space)).unwrap();
            }
            if r < round {
                game.apply(action(Space::DayLaborer)).unwrap();
            }
        }
        assert!(crate::returning_home::may_open_pre_harvest_offer(game));
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D130");
        }
        game.cards.undealt.retain(|id| id != "D130");
        let player = &mut game.public.players[owner];
        player.played_cards.push("D130".into());
        player.supply.wood = 5;
        player.supply.reed = 2;
        let last = action(Space::DayLaborer);
        if round == 4 {
            session.queue_harvest(HarvestWork::Ordinary(last)).unwrap();
        } else {
            game.apply_web_round_boundary(last, &SimpleHarvestDetails)
                .unwrap();
        }
        if owner == 0 {
            let offer = &session.view()["decision"];
            assert_eq!(offer["source_card"], "D130");
            let sites = if build {
                offer["default_sites"].clone()
            } else {
                json!([])
            };
            session
                .resolve_decision(&json!({"decision_id":offer["decision_id"], "sites":sites}))
                .unwrap();
        } else {
            session.advance_cpu().unwrap();
        }
        assert_eq!(
            session.game.public.players[owner].rooms(),
            if build { 3 } else { 2 }
        );
        if round == 4 {
            assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
        } else {
            assert_eq!(session.game.public.round, 2);
        }
    }
}

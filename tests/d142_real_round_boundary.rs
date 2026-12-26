//! Genuine D142 play, last-rival harvest preview and canonical replay.
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::Space;

#[test]
fn d142_actual_occupation_final_worker_preview_and_replay() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    use agricola_re_ai::engine::Action;
    use agricola_re_ai::model::{Config, Game};

    let set = card_set_for_game(3, true);
    let mut hands = vec![vec!["D142".to_owned()], Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D142");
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
            seed: 142,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let action = |space| Action {
        space,
        detail: Detail::None,
    };
    // R1: genuine owner learns the occupation. The rival occupies Clay Pit
    // and the owner occupies Reed Bank, so no end-of-work vegetable.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D142".into(),
        },
    })
    .unwrap();
    for space in [
        Space::ClayPit,
        Space::Forest,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
    ] {
        game.apply(action(space)).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D142"));
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    // R2/R3: one owner-occupied space and the other unoccupied.
    for round in 2..=3 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::Forest,
            Space::Fishing,
            Space::DayLaborer,
            Space::Hollow,
            Space::GrainSeeds,
        ] {
            game.apply(action(space)).unwrap();
        }
        assert_eq!(game.public.players[0].supply.vegetable, u32::from(round - 1));
    }

    // R4: the final RIVAL worker decides whether the other space remains
    // empty. Both ordinary preview and actual work must use that placement.
    for space in [
        Space::ClayPit,
        Space::Forest,
        Space::Fishing,
        Space::DayLaborer,
        Space::Hollow,
    ] {
        game.apply(action(space)).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 2);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[0].supply.food >= 4);
    let before = game.save_json().unwrap();
    for (last, gain) in [(Space::GrainSeeds, 1), (Space::ReedBank, 0)] {
        let projected = game.preview_harvest(&action(last), None).unwrap();
        assert_eq!(projected.players[0].supply.vegetable, 2 + gain);
        assert_eq!(game.save_json().unwrap(), before);
        let mut branch = game.clone();
        branch.apply(action(last)).unwrap();
        assert_eq!(branch.public.round, 5);
        assert_eq!(branch.public.players[0].supply.vegetable, 2 + gain);
        let loaded = Game::load_json(&branch.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, branch.public);
    }
}

#[test]
fn d142_archway_move_after_work_phase_does_not_recompute_reward() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    use agricola_re_ai::engine::Action;
    use agricola_re_ai::model::{Config, Game};
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use serde_json::json;

    let set = card_set_for_game(3, true);
    let featured = ["D142", "D051"];
    let mut hands = vec![vec!["D142".to_owned()], vec!["D051".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !featured.contains(&card.id.as_str())
        });
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config { players: 3, seed: 142, additional_action_space_enabled: false },
        set, hands, 0,
    ).unwrap();
    let work = |g: &mut Game, space, detail| g.apply(Action { space, detail }).unwrap();
    for (seat, space, detail) in [
        (0, Space::Lessons, Detail::PlayOccupation {card_id:"D142".into()}),
        (1, Space::ClayPit, Detail::None), (2, Space::Fishing, Detail::None),
        (0, Space::GrainSeeds, Detail::None), (1, Space::Grove, Detail::None),
        (2, Space::DayLaborer, Detail::None),
        (0, Space::DayLaborer, Detail::None), (1, Space::ClayPit, Detail::None),
        (2, Space::Fishing, Detail::None), (0, Space::Forest, Detail::None),
        (1, Space::MeetingPlace, Detail::PlayMinor {card_id:"D051".into()}),
        (2, Space::Grove, Detail::None),
    ] {
        assert_eq!(game.public.active_player, seat);
        work(&mut game,space,detail);
    }
    assert_eq!(game.public.round,3);
    assert_eq!(game.public.start_player,1);
    assert_eq!(game.public.players[0].supply.vegetable,0);
    assert!(game.public.players[1].played_cards.iter().any(|id| id=="D051"));
    for (moves_on_owner, placements, last, target, expected) in [
        (false, [Space::Archway,Space::Fishing,Space::ClayPit,Space::Grove,Space::Forest],
            Space::DayLaborer, Space::ReedBank, 1),
        (true, [Space::Grove,Space::Fishing,Space::Archway,Space::DayLaborer,Space::Forest],
            Space::GrainSeeds, Space::ClayPit, 0),
    ] {
        let mut branch=game.clone();
        for space in placements {
            work(&mut branch,space,Detail::None);
        }
        let Transition::Paused(offer)=branch.apply_with_decisions(Action {space:last,detail:Detail::None}).unwrap()
        else {panic!("actual D051 returning-home move")};
        let mover=usize::from(!moves_on_owner);
        assert_eq!(offer.player,mover);
        assert!(matches!(&offer.kind,PendingKind::Custom {source_card,..} if source_card=="D051"));
        // The printed work phase already ended. Returning-home relocation
        // can neither revoke the earlier reward nor create a new reward.
        assert_eq!(branch.public.players[0].supply.vegetable,expected);
        let before = if target==Space::ClayPit {
            branch.public.players[mover].supply.clay
        } else {
            branch.public.players[mover].supply.reed
        };
        let pile=branch.public.accumulations[&target];
        assert!(pile>0);
        branch.resolve_pending_and_resume(PendingResolution::Custom {
            payload:json!({"action":"accept","space":target}),
        }).unwrap();
        assert_eq!(branch.public.round,4);
        assert_eq!(branch.public.players[0].supply.vegetable,expected);
        let after=if target==Space::ClayPit {
            branch.public.players[mover].supply.clay
        } else {
            branch.public.players[mover].supply.reed
        };
        assert_eq!(after,before+pile);
        assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
    }
}

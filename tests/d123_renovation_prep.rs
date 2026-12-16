//! D123: reach construction through ordinary four-seat play. No changes to
//! farm tiles, resources, revealed cards or turn order outside Game::apply.
use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, Space};

use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn deal(with_artist: bool) -> Game {
    let set = card_set_for_game(4, true);
    let fixed = if with_artist {
        &["D123", "A149"][..]
    } else {
        &["D123"][..]
    };
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(move |card| card.kind == kind && !fixed.contains(&card.id.as_str()))
            .map(|card| card.id.clone())
    };
    let mut occupations = fixed
        .iter()
        .map(|id| (*id).to_owned())
        .chain(ids(CardKind::Occupation));
    let mut minors = ids(CardKind::MinorImprovement);
    let hands = (0..4)
        .map(|_| {
            occupations
                .by_ref()
                .take(7)
                .chain(minors.by_ref().take(7))
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 123,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn take(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn build(rooms: Vec<usize>, stables: Vec<usize>) -> Action {
    Action {
        space: Space::FarmExpansion,
        detail: Detail::Build { rooms, stables },
    }
}

fn restored(game: &Game) -> Game {
    let copy = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(copy.log.events, game.log.events);
    assert_eq!(copy.public, game.public);
    assert_eq!(copy.state_hash(), game.state_hash());
    assert_eq!(copy.integrity_hash(), game.integrity_hash());
    copy
}

fn other_workers(game: &mut Game) {
    for space in [Space::Grove, Space::GrainSeeds, Space::Fishing] {
        take(game, space);
    }
}

fn finish_round(game: &mut Game) {
    for space in [Space::ReedBank, Space::DayLaborer, Space::TravelingPlayers] {
        take(game, space);
    }
}

// All players have two workers. Seat 1 saves up for a wooden room by
// round 4. Seat 0 leaves Forest and Hollow to accumulate building goods.
fn ready_to_build(with_artist: bool) -> Game {
    let mut game = deal(with_artist);
    for round in 1..=6 {
        assert_eq!(game.public.round, round);
        assert_eq!(game.public.active_player, 0);
        if round == 1 {
            let before = game.public.players[0].supply.clone();
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "D123".into(),
                },
            })
            .unwrap();
            assert_eq!(game.public.players[0].supply, before);
            assert!(game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D123"));
        } else if round == 2 && with_artist {
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A149".into(),
                },
            })
            .unwrap();
        } else {
            take(&mut game, Space::ResourceMarket);
        }
        if round == 4 {
            let owner = game.public.players[0].supply.clone();
            let builder = &game.public.players[1];
            let mut expected = builder.supply.clone();
            expected.pay(Good::Wood, 5).unwrap();
            expected.pay(Good::Reed, 2).unwrap();
            game.apply(build(vec![1], vec![])).unwrap();
            assert_eq!(game.public.players[1].rooms(), 3);
            assert_eq!(game.public.players[1].supply, expected);
            assert_eq!(game.public.players[0].supply, owner);
            take(&mut game, Space::GrainSeeds);
            take(&mut game, Space::Fishing);
        } else {
            other_workers(&mut game);
        }
        let second = match round {
            1 => Space::ResourceMarket,
            4 => Space::Forest,
            6 => Space::Hollow,
            _ => Space::ClayPit,
        };
        take(&mut game, second);
        finish_round(&mut game);
    }
    assert_eq!(game.public.round, 7);
    restored(&game)
}

fn renovate(game: &mut Game, next: House, cost: Good) {
    let mut expected = game.public.players[0].supply.clone();
    expected.pay(cost, 2).unwrap();
    expected.pay(Good::Reed, 1).unwrap();
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].house, next);
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].supply, expected);
    other_workers(game);
}

fn check_reward(game: &Game, material: Good, reward: Good) {
    for rooms in [vec![1], vec![1, 6]] {
        let mut branch = game.clone();
        let n = rooms.len() as u32;
        let mut expected = game.public.players[0].supply.clone();
        expected.pay(material, 5 * n).unwrap();
        expected.pay(Good::Reed, 2 * n).unwrap();
        expected.gain(reward, 2 * n);
        branch.apply(build(rooms, vec![])).unwrap();
        assert_eq!(branch.public.players[0].rooms(), 2 + n as usize);
        assert_eq!(branch.public.players[0].supply, expected);
        assert!(branch.pending.is_none());
        restored(&branch);
    }
}

#[test]
fn d123_is_an_experimental_occupation_for_two_to_four_players() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let card = set.definition("D123").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.points, 0);
        assert!(card.cost.is_empty());
    }
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("D123")
        .is_none());
}

#[test]
fn d123_one_and_two_wood_or_clay_rooms_pay_per_room_but_renovation_and_stone_do_not() {
    let mut game = ready_to_build(false);
    check_reward(&game, Good::Wood, Good::Clay);
    renovate(&mut game, House::Clay, Good::Clay);
    check_reward(&game, Good::Clay, Good::Stone);
    // Choose not to build on the parent branch, then pay for a stone house.
    take(&mut game, Space::ResourceMarket);
    finish_round(&mut game);
    assert_eq!(game.public.round, 8);
    renovate(&mut game, House::Stone, Good::Stone);
    let mut expected = game.public.players[0].supply.clone();
    expected.pay(Good::Stone, 5).unwrap();
    expected.pay(Good::Reed, 2).unwrap();
    game.apply(build(vec![1], vec![])).unwrap();
    assert_eq!(game.public.players[0].rooms(), 3);
    assert_eq!(game.public.players[0].supply, expected);
    restored(&game);
}

#[test]
fn d123_no_gain_for_other_players_stables_or_an_unaffordable_final_room() {
    let mut game = ready_to_build(false);
    // Twelve wood pay for two rooms but not three. No earlier room,
    // payment or D123 award may survive failure of the last one.
    assert_eq!(game.public.players[0].supply.wood, 12);
    let before = game.save_json().unwrap();
    assert!(game.apply(build(vec![1, 6, 2], vec![])).is_err());
    assert_eq!(game.save_json().unwrap(), before);
    let mut expected = game.public.players[0].supply.clone();
    expected.pay(Good::Wood, 2).unwrap();
    game.apply(build(vec![], vec![1])).unwrap();
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].supply, expected);
    restored(&game);
}

#[test]
fn d123_rewards_only_committed_a149_rooms_once_across_a_saved_choice() {
    let mut game = ready_to_build(true);
    for (material, reward) in [(Good::Wood, Good::Clay), (Good::Clay, Good::Stone)] {
        if material == Good::Clay {
            renovate(&mut game, House::Clay, Good::Clay);
        }
        let mut offer = game.clone();
        let before = offer.public.players[0].supply.get(reward);
        let action = Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        };
        assert!(matches!(
            offer.apply_with_decisions(action).unwrap(),
            Transition::Paused(_)
        ));
        assert!(matches!(
            &offer.pending().unwrap().kind,
            PendingKind::BuildRooms {source_card, reed_discount_per_room: 1, ..} if source_card == "A149"
        ));
        assert_eq!(offer.public.players[0].supply.get(reward), before);
        let mut offer = restored(&offer);

        // The first site is legal; the second is reachable in principle but
        // not adjacent yet. Neither the first payment nor its reward survives.
        let saved = offer.save_json().unwrap();
        let err = offer
            .resolve_pending_and_resume(PendingResolution::BuildRooms { sites: vec![1, 14] })
            .unwrap_err();
        assert!(err.contains("A149 room build failed"), "{err}");
        assert_eq!(offer.save_json().unwrap(), saved);

        for sites in [vec![], vec![1], vec![1, 6]] {
            let mut branch = offer.clone();
            let n = sites.len() as u32;
            let mut expected = branch.public.players[0].supply.clone();
            expected.pay(material, 5 * n).unwrap();
            expected.pay(Good::Reed, n).unwrap();
            expected.gain(reward, 2 * n);
            let choice = PendingResolution::BuildRooms { sites };
            assert_eq!(
                branch.resolve_pending_and_resume(choice.clone()).unwrap(),
                Transition::Completed
            );
            assert_eq!(branch.public.players[0].rooms(), 2 + n as usize);
            assert_eq!(branch.public.players[0].supply, expected);
            let mut replay = restored(&branch);
            assert!(replay.resolve_pending_and_resume(choice).is_err());
            assert_eq!(replay.save_json().unwrap(), branch.save_json().unwrap());
        }
    }
}

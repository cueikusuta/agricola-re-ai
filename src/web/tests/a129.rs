use super::replay::assert_session_replay;
use super::*;

fn a129_web_game(with_b145: bool) -> Game {
    use crate::cards::{card_set_for_game, CardKind};

    let config = Config {
        players: 3,
        seed: 129,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(3, true);
    let named = if with_b145 {
        &["A129", "B145"][..]
    } else {
        &["A129"][..]
    };
    let mut hands = vec![
        named.iter().map(|id| (*id).to_owned()).collect(),
        Vec::new(),
        Vec::new(),
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !named.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take = if seat == 0 && kind == CardKind::Occupation {
                7 - named.len()
            } else {
                7
            };
            hand.extend(cards.by_ref().take(take).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

fn a129_first_round(game: &mut Game) {
    a129_use_space(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A129".into(),
        },
    );
    a129_use_space(game, 1, Space::Fishing, Detail::None);
    a129_use_space(game, 2, Space::Forest, Detail::None);
    a129_use_space(game, 0, Space::Grove, Detail::None);
    a129_use_space(game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(game, 2, Space::MeetingPlace, Detail::None);
    assert_eq!(game.public.round, 2);
}

#[test]
fn a129_web_can_accept_or_decline_after_either_work_space() {
    use crate::model::Good;

    for (from, to) in [
        (Space::FarmExpansion, Space::GrainSeeds),
        (Space::GrainSeeds, Space::FarmExpansion),
    ] {
        let mut game = a129_web_game(false);
        let config = game.config.clone();
        let mut unused = Session::new(config.clone()).unwrap();
        unused.game = game.clone();
        assert!(unused.view()["detail_hints"]["grain_seeds"]["swagman"].is_null());

        a129_first_round(&mut game);
        let construction = Detail::Build {
            rooms: vec![],
            stables: vec![2],
        };
        a129_use_space(
            &mut game,
            2,
            to,
            if to == Space::FarmExpansion {
                construction.clone()
            } else {
                Detail::None
            },
        );
        let before = game.public.players[0].clone();
        let mut session = Session::new(config).unwrap();
        session.game = game;
        let space = serde_json::to_value(from).unwrap();
        let key = space.as_str().unwrap();
        let hints = session.view()["detail_hints"][key].clone();
        assert_eq!(hints["swagman"], true);
        assert!(hints["stable_cells"]
            .as_array()
            .unwrap()
            .iter()
            .any(|site| site == 2));
        for accept in [false, true] {
            let mut branch = session.clone();
            let detail = if accept {
                Detail::WithConstructionPayment {
                    detail: Box::new(construction.clone()),
                    payment: crate::engine::ConstructionPayment::SwagmanBuild,
                }
            } else if from == Space::FarmExpansion {
                construction.clone()
            } else {
                Detail::None
            };
            branch
                .play(&json!({"space":space,"detail":detail}))
                .unwrap();
            let after = &branch.game.public.players[0];
            assert_eq!(
                after.supply.get(Good::Grain),
                before.supply.get(Good::Grain) + u32::from(accept || from == Space::GrainSeeds)
            );
            let built = accept || from == Space::FarmExpansion;
            assert_eq!(after.farm[2].stable, built);
            assert_eq!(
                after.supply.wood,
                before.supply.wood - if built { 2 } else { 0 }
            );
            assert_eq!(branch.game.public.workers_placed[0], 1);
            for (space, expected) in [(from, !accept), (to, accept)] {
                let occupants = branch
                    .game
                    .public
                    .space_occupancy_ledger
                    .occupants_of(space);
                assert_eq!(occupants.iter().any(|token| token.player == 0), expected);
            }
            assert_session_replay(&mut branch);
        }
    }
}

#[test]
fn a129_web_room_payment_can_substitute_wood_for_reed_after_grain_seeds() {
    use crate::engine::ConstructionPayment;

    let mut game = a129_web_game(true);
    a129_first_round(&mut game);
    a129_use_space(&mut game, 2, Space::ReedBank, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "B145".into(),
        },
    );
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 2, Space::Hollow, Detail::None);
    a129_use_space(&mut game, 0, Space::Forest, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 3);
    a129_use_space(
        &mut game,
        2,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![2],
        },
    );
    a129_use_space(&mut game, 0, Space::Grove, Detail::None);
    a129_use_space(&mut game, 1, Space::Fishing, Detail::None);
    a129_use_space(&mut game, 2, Space::DayLaborer, Detail::None);

    let before = game.public.players[0].clone();
    assert_eq!(before.supply.reed, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let hint = session.view()["detail_hints"]["grain_seeds"].clone();
    assert_eq!(hint["swagman"], true);
    let site = usize::try_from(hint["room_cells"][0].as_u64().unwrap()).unwrap();
    let payment = &hint["payment"];
    assert_eq!(payment["ordinary"], false);
    let wood = (payment["amount"].as_u64().unwrap() + payment["wood"].as_u64().unwrap()) as u32;
    assert!(wood > 5);
    let detail = Detail::WithConstructionPayment {
        detail: Box::new(Detail::WithConstructionPayment {
            detail: Box::new(Detail::Build {
                rooms: vec![site],
                stables: vec![],
            }),
            payment: ConstructionPayment::Rooms {
                wood_sites: vec![site],
            },
        }),
        payment: ConstructionPayment::SwagmanBuild,
    };
    session
        .play(&json!({"space":Space::GrainSeeds,"detail":detail}))
        .unwrap();
    let after = &session.game.public.players[0];
    assert_eq!(after.rooms(), before.rooms() + 1);
    assert_eq!(after.supply.wood, before.supply.wood - wood);
    assert_eq!(after.supply.reed, 0);
    assert_eq!(after.supply.grain, before.supply.grain + 1);
    assert_session_replay(&mut session);
}

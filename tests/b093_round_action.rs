//! Historical delivery fixtures exercise the resolution form only. The
//! printed consecutive schedule is driven end to end in b093_consecutive_private.

use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, Transition};

fn b093_r3(players: usize, seed: u64, fence: bool) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("B093").is_none());
    set.definitions.push(CardDefinition {
        id: "B093".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![2, 3, 4]),
            payloads: vec![RoundSpacePayload::Good {
                good: agricola_re_ai::model::Good::Food,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![
                    agricola_re_ai::model::RoundSpaceGrantedAction::Sow,
                    agricola_re_ai::model::RoundSpaceGrantedAction::Fence,
                ],
            }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B093".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B093");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B093".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [3, 4, 5]
    );
    while game.public.round < 2
        || game.public.workers_placed.iter().sum::<u8>() < 2 * players as u8 - 1
    {
        let legal = game.legal_spaces();
        let actor = game.public.active_player;
        let round = game.public.round;
        let own = if actor != 0 {
            None
        } else if round == 1 {
            Some((Space::Forest, Detail::None))
        } else if legal.contains(&Space::Farmland) {
            Some((Space::Farmland, Detail::Plow { cell: 2 }))
        } else {
            Some((
                if fence {
                    Space::Forest
                } else {
                    Space::GrainSeeds
                },
                Detail::None,
            ))
        };
        let (space, detail) = own.unwrap_or_else(|| {
            (
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Copse,
                    Space::Grove,
                    Space::TravelingPlayers,
                    Space::Hollow,
                ]
                .into_iter()
                .find(|x| legal.contains(x))
                .unwrap(),
                Detail::None,
            )
        });
        game.apply(Action { space, detail }).unwrap();
    }
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("last R4 fixer");
    let t = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(p) = t else {
        panic!("R5 reservation should pause")
    };
    assert_eq!(p.player, 0);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("round-space offer");
    };
    assert_eq!(*round, 3);
    assert_eq!(entries[0].card_id, "B093");
    assert_eq!(entries.len(), 1);
    assert!(game.public.players[0].supply.food >= 1);
    game
}

#[test]
fn owner_chooses_sow_multi_cell_fence_or_only_food_and_replays() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        for kind in ["sow", "fence", "food"] {
            let game = b093_r3(players, 23, kind == "fence");
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut wrapper = session.export_save().unwrap();
            wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&wrapper).unwrap();
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "b093_round_action");
            let id = offer["decision_id"].clone();
            let before = session.export_save().unwrap();
            assert!(session
                .resolve_decision(
                    &json!({"decision_id":id,"b093_detail":{"Fence":{"pastures":[[3,3]]}}})
                )
                .is_err());
            assert_eq!(session.export_save().unwrap(), before);
            let request = match kind {
                "sow" => {
                    json!({"decision_id":id,"b093_detail":{"Sow":{"plantings":[{"cell":2,"crop":"grain"}],"bake":0}}})
                }
                "fence" => json!({"decision_id":id,"b093_detail":{"Fence":{"pastures":[[3,4]]}}}),
                _ => json!({"decision_id":id,"b093_option":null}),
            };
            session.resolve_decision(&request).unwrap();
            let save = session.export_save().unwrap();
            let replay = Game::load_json(&save["game"].to_string()).unwrap();
            let p = &replay.public.players[0];
            assert_eq!(p.supply.food, game.public.players[0].supply.food + 1);
            assert_eq!(p.pastures.len(), usize::from(kind == "fence"));
            if kind == "sow" {
                assert!(matches!(
                    p.farm[2].tile,
                    agricola_re_ai::model::Tile::Field {
                        crop: Some(agricola_re_ai::model::Crop::Grain),
                        ..
                    }
                ));
            }
            assert_eq!(replay.public.workers_placed[0], 0);
            assert!(p.round_space_deliveries.contains_key(&4));
            assert!(p.round_space_deliveries.contains_key(&5));
        }
    }
}

fn b093_r3_with_two_fields(players: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("B093").is_none());
    set.definitions.push(CardDefinition {
        id: "B093".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![2, 3, 4]),
            payloads: vec![RoundSpacePayload::Good {
                good: agricola_re_ai::model::Good::Food,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![
                    agricola_re_ai::model::RoundSpaceGrantedAction::Sow,
                    agricola_re_ai::model::RoundSpaceGrantedAction::Fence,
                ],
            }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B093".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B093");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B093".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [3, 4, 5]
    );
    while game.public.round < 2
        || game.public.workers_placed.iter().sum::<u8>() < 2 * players as u8 - 1
    {
        let legal = game.legal_spaces();
        let actor = game.public.active_player;
        let round = game.public.round;
        let own = if actor != 0 {
            None
        } else if round == 1 {
            Some((Space::Farmland, Detail::Plow { cell: 2 }))
        } else if legal.contains(&Space::Farmland) {
            Some((Space::Farmland, Detail::Plow { cell: 3 }))
        } else {
            Some((Space::GrainSeeds, Detail::None))
        };
        let (space, detail) = own.unwrap_or_else(|| {
            (
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Copse,
                    Space::Grove,
                    Space::TravelingPlayers,
                    Space::Hollow,
                ]
                .into_iter()
                .find(|x| legal.contains(x))
                .unwrap(),
                Detail::None,
            )
        });
        game.apply(Action { space, detail }).unwrap();
    }
    let legal = game.legal_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::TravelingPlayers,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("last R4 fixer");
    let t = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    let Transition::Paused(p) = t else {
        panic!("R5 reservation should pause")
    };
    assert_eq!(p.player, 0);
    let PendingKind::RoundSpace { round, entries } = &p.kind else {
        panic!("round-space offer");
    };
    assert_eq!(*round, 3);
    assert_eq!(entries[0].card_id, "B093");
    assert_eq!(entries.len(), 1);
    assert!(game.public.players[0].supply.food >= 1);
    game
}

#[test]
fn owner_sows_two_real_fields_in_the_same_b093_web_action() {
    use agricola_re_ai::model::{Crop, Tile};
    use agricola_re_ai::pending::PendingResolution;
    use agricola_re_ai::web::Session;
    use serde_json::json;
    for players in [2, 3, 4] {
        let mut game = b093_r3_with_two_fields(players, 23);
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
        while game.public.round == 3 {
            let available = game.legal_spaces();
            let candidates = if game.public.active_player == 0 {
                &[Space::GrainSeeds, Space::Forest][..]
            } else {
                &[
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Copse,
                    Space::Grove,
                    Space::Hollow,
                ][..]
            };
            let space = *candidates.iter().find(|s| available.contains(s)).unwrap();
            let action = Action {
                space,
                detail: Detail::None,
            };
            if game.public.workers_placed.iter().sum::<u8>() == 2 * players as u8 - 1 {
                assert!(matches!(
                    game.apply_with_decisions(action).unwrap(),
                    Transition::Paused(_)
                ));
            } else {
                game.apply(action).unwrap();
            }
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.grain, 2);
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut paused = session.export_save().unwrap();
        paused["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&paused).unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b093_round_action");
        session.resolve_decision(&json!({"decision_id":offer["decision_id"],
            "b093_detail":{"Sow":{"plantings":[{"cell":2,"crop":"grain"},{"cell":3,"crop":"grain"}],"bake":0}}
        })).unwrap();
        let save = session.export_save().unwrap();
        let replay = Game::load_json(&save["game"].to_string()).unwrap();
        let owner = &replay.public.players[0];
        assert_eq!(owner.supply.grain, 0);
        assert_eq!(owner.supply.food, game.public.players[0].supply.food + 1);
        for cell in [2, 3] {
            assert!(matches!(
                owner.farm[cell].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ));
        }
        assert_eq!(replay.public.workers_placed[0], 0);
        assert!(owner.round_space_deliveries.contains_key(&5));
    }
}

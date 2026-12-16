//! Furrows is a traveling minor improvement and a real one-field sow.
use agricola_re_ai::cards::{
    verified_band_b_cards, verified_band_d_cards, verified_basic_card_set, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Crop, Space, Tile};
use agricola_re_ai::on_play_real_actions::{OnPlayRealActionChoice, OnPlayRealActionGrant};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

const CARD: &str = "D003";

fn game_with_cards(players: usize, owner: usize, starter: usize, other: &[&str]) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    assert!(set.definition(CARD).is_none());
    for card in verified_band_d_cards() {
        if (players > 2 || card.id == CARD) && set.definition(&card.id).is_none() {
            set.definitions.push(card);
        }
    }
    for id in other {
        if set.definition(id).is_none() {
            set.definitions.push(
                verified_band_b_cards()
                    .into_iter()
                    .find(|card| card.id == *id)
                    .expect("companion has a verified B-band definition"),
            );
        }
    }
    let card = set.definition(CARD).unwrap();
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::LeftNeighborHand);

    (0..256)
        .find_map(|seed| {
            let config = Config {
                players,
                seed,
                ..Config::default()
            };
            let dealt = Game::with_cards(config.clone(), set.clone()).unwrap();
            let hands = dealt.cards.hands;
            std::iter::once(CARD)
                .chain(other.iter().copied())
                .all(|id| hands[owner].iter().any(|owned| owned == id))
                .then(|| {
                    Game::with_cards_and_hands_with_start_player(
                        config,
                        set.clone(),
                        hands,
                        starter,
                    )
                    .unwrap()
                })
        })
        .expect("Furrows and any companion must be in an ordinary dealt hand")
}

fn minor(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    }
}

fn take(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn advance_until(game: &mut Game, mut predicate: impl FnMut(&Game) -> bool) {
    for _ in 0..144 {
        if predicate(game) {
            return;
        }
        let available = game.available_spaces();
        let filler = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::TravelingPlayers,
            Space::Grove,
            Space::Copse,
            Space::Hollow,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .expect("an ordinary work space is available");
        take(game, filler);
    }
    panic!("failed to reach the requested farm state");
}

fn go_to(game: &mut Game, owner: usize, space: Space) {
    advance_until(game, |g| {
        g.public.active_player == owner && g.available_spaces().contains(&space)
    });
}

fn plow(game: &mut Game, owner: usize, cell: usize) {
    go_to(game, owner, Space::Farmland);
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell },
    })
    .unwrap();
}

fn plant(cell: usize, crop: Crop) -> Plant {
    Plant {
        cell,
        crop,
        extra: false,
    }
}

fn assert_passed(game: &Game, owner: usize) {
    let recipient = (owner + 1) % game.config.players;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        assert_eq!(hand.iter().any(|id| id == CARD), seat == recipient);
    }
    assert!(game
        .public
        .players
        .iter()
        .all(|p| p.played_cards.iter().all(|id| id != CARD)));
    game.validate().unwrap();
}

fn assert_replays(game: &Game) {
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.log.events, game.log.events);
}

#[test]
fn furrows_can_be_played_without_an_empty_field_or_seed() {
    for players in 2..=4 {
        let owner = players - 1;
        let mut game = game_with_cards(players, owner, owner, &[]);
        go_to(&mut game, owner, Space::GrainSeeds);
        take(&mut game, Space::GrainSeeds);
        go_to(&mut game, owner, Space::MeetingPlace);
        assert!(matches!(
            game.apply_with_decisions(minor(CARD)).unwrap(),
            Transition::Completed
        ));
        assert!(game.public.players[owner].last_sow_payload.is_none());
        assert_passed(&game, owner);
        assert_replays(&game);
    }

    let mut game = game_with_cards(2, 0, 0, &[]);
    plow(&mut game, 0, 6);
    go_to(&mut game, 0, Space::MeetingPlace);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    assert!(matches!(
        game.apply_with_decisions(minor(CARD)).unwrap(),
        Transition::Completed
    ));
    assert_eq!(
        game.public.players[0].farm[6].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_passed(&game, 0);
    assert_replays(&game);
}

#[test]
fn furrows_replays_selected_field_and_crop_or_decline_from_the_same_offer() {
    let mut game = game_with_cards(2, 0, 0, &[]);
    plow(&mut game, 0, 6);
    plow(&mut game, 0, 7);
    // Vegetables are on the board by now. Take both seeds in the same
    // non-harvest round so the feeding policy does not consume either.
    advance_until(&mut game, |g| {
        g.public.round == 10 && g.public.active_player == 0
    });
    go_to(&mut game, 0, Space::VegetableSeeds);
    take(&mut game, Space::VegetableSeeds);
    go_to(&mut game, 0, Space::GrainSeeds);
    take(&mut game, Space::GrainSeeds);
    go_to(&mut game, 0, Space::MeetingPlace);

    let grant = OnPlayRealActionGrant::for_card(CARD).unwrap();
    assert!(grant.is_optional());
    let before = game.save_json().unwrap();
    assert!(!game.can_execute_on_play_real_action(0, &grant));
    for choice in [
        OnPlayRealActionChoice::Sow {
            plantings: vec![plant(6, Crop::Grain)],
        },
        OnPlayRealActionChoice::Decline,
    ] {
        assert!(game.execute_on_play_real_action(0, &grant, choice).is_err());
    }
    game.validate_action(&minor(CARD)).unwrap();
    assert_eq!(game.save_json().unwrap(), before);
    let Transition::Paused(decision) = game.apply_with_decisions(minor(CARD)).unwrap() else {
        panic!("a legal choice must be offered to the person playing Furrows");
    };
    assert_eq!(decision.player, 0);
    assert_eq!(
        decision.kind,
        PendingKind::FurrowsSow {
            options: vec![
                plant(6, Crop::Grain),
                plant(6, Crop::Vegetable),
                plant(7, Crop::Grain),
                plant(7, Crop::Vegetable),
            ]
        }
    );
    assert!(game.cards.hands.iter().flatten().all(|id| id != CARD));
    let current = game.save_json().unwrap();
    let supply = &game.public.players[0].supply;

    for selection in [
        None,
        Some(plant(7, Crop::Grain)),
        Some(plant(6, Crop::Vegetable)),
    ] {
        let mut restored = Game::load_json(&current).unwrap();
        assert_eq!(restored.pending(), game.pending());
        assert!(restored.can_execute_on_play_real_action(0, &grant));
        assert!(!restored.can_execute_on_play_real_action(1, &grant));
        let invalids = [
            (1, OnPlayRealActionChoice::Decline),
            (
                0,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![plant(6, Crop::Grain), plant(7, Crop::Vegetable)],
                },
            ),
            (0, OnPlayRealActionChoice::Sow { plantings: vec![] }),
            (
                0,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![plant(5, Crop::Grain)],
                },
            ),
            (
                0,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![Plant {
                        extra: true,
                        ..plant(7, Crop::Grain)
                    }],
                },
            ),
        ];
        for (owner, choice) in invalids {
            assert!(restored
                .execute_on_play_real_action(owner, &grant, choice)
                .is_err());
        }
        assert!(restored
            .resolve_pending_and_resume(PendingResolution::FurrowsSow {
                planting: Some(plant(5, Crop::Vegetable)),
            })
            .is_err());
        assert_eq!(restored.save_json().unwrap(), current);

        let choice = selection
            .as_ref()
            .map_or(OnPlayRealActionChoice::Decline, |p| {
                OnPlayRealActionChoice::Sow {
                    plantings: vec![p.clone()],
                }
            });
        let result = restored
            .execute_on_play_real_action(0, &grant, choice)
            .unwrap();
        assert_eq!(result.executed, selection.is_some());
        assert_eq!(result.triggers.len(), usize::from(selection.is_some()));
        let p = &restored.public.players[0];
        let grain = selection
            .as_ref()
            .is_some_and(|planting| planting.crop == Crop::Grain);
        let vegetable = selection
            .as_ref()
            .is_some_and(|planting| planting.crop == Crop::Vegetable);
        assert_eq!(p.supply.grain, supply.grain - u32::from(grain));
        assert_eq!(p.supply.vegetable, supply.vegetable - u32::from(vegetable));
        for cell in [6, 7] {
            let crop = selection
                .as_ref()
                .filter(|p| p.cell == cell)
                .map(|p| p.crop);
            let remaining = match crop {
                Some(Crop::Grain) => 3,
                Some(Crop::Vegetable) => 2,
                None => 0,
            };
            assert_eq!(p.farm[cell].tile, Tile::Field { crop, remaining });
        }
        match (&selection, &p.last_sow_payload) {
            (None, None) => {}
            (Some(planting), Some(payload)) => {
                assert!(!payload.is_unconditional);
                assert_eq!(payload.action_space, None);
                assert_eq!(payload.sown_field_count, 1);
                assert_eq!(payload.sown_fields[0].cell, planting.cell);
                assert_eq!(payload.sown_fields[0].crop, planting.crop);
            }
            other => panic!("selection must be reflected by the normal sow payload: {other:?}"),
        }
        assert_passed(&restored, 0);
        assert_replays(&restored);
    }

    let mut headless = Game::load_json(&before).unwrap();
    headless.apply(minor(CARD)).unwrap();
    assert_passed(&headless, 0);
    assert!(headless.public.players[0].last_sow_payload.is_none());
    assert_eq!(headless.public.players[0].supply.grain, supply.grain);
    assert_eq!(
        headless.public.players[0].supply.vegetable,
        supply.vegetable
    );
    assert_replays(&headless);
}

#[test]
fn last_worker_harvest_waits_for_furrows_but_preview_does_not_sow() {
    let mut game = game_with_cards(2, 1, 0, &[]);
    plow(&mut game, 1, 6);
    go_to(&mut game, 1, Space::GrainSeeds);
    take(&mut game, Space::GrainSeeds);
    advance_until(&mut game, |g| {
        g.public.round == 4 && g.will_harvest_after_work()
    });
    assert_eq!(game.public.active_player, 1);
    let before = game.save_json().unwrap();
    let preview = game.preview_harvest(&minor(CARD), None).unwrap();
    assert_eq!(
        preview.players[1].farm[6].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert_eq!(game.save_json().unwrap(), before);
    assert!(matches!(
        game.apply_with_decisions(minor(CARD)).unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(game.public.round, 4);
    game.resolve_pending_and_resume(PendingResolution::FurrowsSow {
        planting: Some(plant(6, Crop::Grain)),
    })
    .unwrap();
    assert_eq!(game.public.round, 5);
    assert_eq!(
        game.public.players[1].farm[6].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
    assert_passed(&game, 1);
    assert_replays(&game);
}

#[test]
fn furrows_does_not_trigger_a_card_that_requires_unconditional_sowing() {
    let mut game = game_with_cards(2, 0, 0, &["B054"]);
    go_to(&mut game, 0, Space::Forest);
    take(&mut game, Space::Forest);
    go_to(&mut game, 0, Space::FarmExpansion);
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![7],
        },
    })
    .unwrap();
    go_to(&mut game, 0, Space::MeetingPlace);
    game.apply(minor("B054")).unwrap();
    plow(&mut game, 0, 6);
    go_to(&mut game, 0, Space::GrainSeeds);
    take(&mut game, Space::GrainSeeds);
    go_to(&mut game, 0, Space::MeetingPlace);
    assert!(game.public.round < 4);
    let food = game.public.players[0].supply.food;
    assert!(game.public.players[0].farm[7].stable);
    assert!(matches!(
        game.apply_with_decisions(minor(CARD)).unwrap(),
        Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(PendingResolution::FurrowsSow {
        planting: Some(plant(6, Crop::Grain)),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food);
    assert_eq!(
        game.public.players[0].farm[6].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert_passed(&game, 0);
    assert_replays(&game);

    plow(&mut game, 0, 11);
    go_to(&mut game, 0, Space::GrainSeeds);
    take(&mut game, Space::GrainSeeds);
    go_to(&mut game, 0, Space::GrainUtilization);
    let food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![plant(11, Crop::Grain)],
            bake: 0,
        },
    })
    .unwrap();
    let p = &game.public.players[0];
    assert_eq!(
        p.supply.food,
        food + 1,
        "ordinary sow still triggers B054 once"
    );
    assert!(p.last_sow_payload.as_ref().unwrap().is_unconditional);
    assert_replays(&game);
}

// A space-free sow is still a sow. The ordinary and granted paths must
// agree for Wild Greens without borrowing unconditional triggers such as B054.
fn furrows_with_wild_greens(players: usize, legacy: bool) -> Game {
    use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardKind};

    let mut set = card_set_for_game(players, true);
    if legacy {
        let greens = set.definitions.iter_mut().find(|c| c.id == "E050").unwrap();
        greens.effects = vec![CardEffect::AfterSowGainPerDistinctCrop { amount: 1 }];
    }
    let mut hands = vec![vec![]; players];
    hands[0] = vec![CARD.into(), "E050".into()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != CARD && c.id != "E050");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                5
            } else {
                7
            };
            hand.extend(cards.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    // Grain Utilization is available before the first harvest.
    let config = Config {
        players,
        seed: if players == 4 { 4 } else { 13 },
        ..Config::default()
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    game.apply(minor("E050")).unwrap();
    plow(&mut game, 0, 6);
    go_to(&mut game, 0, Space::GrainSeeds);
    take(&mut game, Space::GrainSeeds);
    go_to(&mut game, 0, Space::MeetingPlace);
    game
}

#[test]
fn furrows_pays_wild_greens_only_for_an_actual_planting_and_preserves_old_sets() {
    for (players, legacy) in [(2, false), (3, false), (4, false), (2, true)] {
        let mut game = furrows_with_wild_greens(players, legacy);
        assert_eq!(game.public.round, 2);
        let food = game.public.players[0].supply.food;
        let meeting = game
            .public
            .accumulations
            .get(&Space::MeetingPlace)
            .copied()
            .unwrap_or(0);
        let mut ordinary = game.clone();
        ordinary
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![plant(6, Crop::Grain)],
                    bake: 0,
                },
            })
            .unwrap();
        assert_eq!(ordinary.public.players[0].supply.food, food + 1);
        assert!(matches!(
            game.apply_with_decisions(minor(CARD)).unwrap(),
            Transition::Paused(_)
        ));
        let pending = game.save_json().unwrap();
        for accept in [true, false] {
            let mut branch = Game::load_json(&pending).unwrap();
            branch
                .resolve_pending_and_resume(PendingResolution::FurrowsSow {
                    planting: accept.then(|| plant(6, Crop::Grain)),
                })
                .unwrap();
            let player = &branch.public.players[0];
            assert_eq!(
                player.supply.food,
                food + meeting + u32::from(accept && !legacy)
            );
            if accept {
                assert_eq!(player.farm[6].tile, ordinary.public.players[0].farm[6].tile);
            }
            assert_passed(&branch, 0);
            assert_replays(&branch);
        }
    }
}

#[test]
fn last_worker_wild_greens_reward_is_available_for_the_same_harvest() {
    let mut game = furrows_with_wild_greens(2, false);
    // Give seat 1 the start so the owner plays Furrows with the final worker.
    advance_until(&mut game, |g| {
        g.public.round == 3 && g.public.active_player == 1
    });
    take(&mut game, Space::MeetingPlace);
    advance_until(&mut game, |g| {
        g.public.round == 4 && g.will_harvest_after_work()
    });
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert!(matches!(
        game.apply_with_decisions(minor(CARD)).unwrap(),
        Transition::Paused(_)
    ));
    let pending = game.save_json().unwrap();
    for accept in [false, true] {
        let mut branch = Game::load_json(&pending).unwrap();
        branch
            .resolve_pending_and_resume(PendingResolution::FurrowsSow {
                planting: accept.then(|| plant(6, Crop::Grain)),
            })
            .unwrap();
        // Either branch can eat one grain. Only a sow earns the fourth food.
        assert_eq!(branch.public.round, 5);
        assert_eq!(branch.public.players[0].begging, u32::from(!accept));
        assert_passed(&branch, 0);
        assert_replays(&branch);
    }
}

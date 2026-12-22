use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space};

#[test]
fn b111_pays_per_new_owned_clay_room_only() {
    for count in 2..=4 {
        for actor in 0..count {
            for owner in 0..count {
                for house in [House::Wood, House::Clay, House::Stone] {
                    let config = Config {
                        players: count,
                        seed: 111,
                        additional_action_space_enabled: false,
                    };
                    let mut game =
                        Game::with_cards(config, card_set_for_game(count, true)).unwrap();
                    game.public.active_player = actor;
                    game.public.start_player = actor;
                    for hand in &mut game.cards.hands {
                        hand.retain(|id| id != "B111");
                    }
                    game.public.players[owner]
                        .played_cards
                        .push("B111".to_owned());
                    let builder = &mut game.public.players[actor];
                    builder.house = house;
                    builder.supply.wood = 20;
                    builder.supply.clay = 20;
                    builder.supply.stone = 20;
                    builder.supply.reed = 10;
                    let before = game.clone();
                    let action = Action {
                        space: Space::FarmExpansion,
                        detail: Detail::Build {
                            rooms: vec![1, 6],
                            stables: vec![],
                        },
                    };
                    let mut invalid = action.clone();
                    invalid.detail = Detail::Build {
                        rooms: vec![1, 1],
                        stables: vec![],
                    };
                    assert!(game.apply(invalid).is_err());
                    assert_eq!(game.state_hash(), before.state_hash());
                    game.apply(action).unwrap();
                    assert_eq!(game.public.players[actor].rooms(), 4);
                    for (p, after) in game.public.players.iter().enumerate() {
                        let before = &before.public.players[p];
                        let expected =
                            u32::from(p == owner && owner == actor && house == House::Clay) * 2;
                        assert_eq!(after.supply.food, before.supply.food + 2 * expected);
                        assert_eq!(after.bonus_points, before.bonus_points + expected as i32);
                    }
                }
            }
        }
    }
}

#[test]
fn b111_real_renovation_does_not_pay_but_two_later_clay_rooms_do_and_replay() {
    play_two_clay_rooms(false);
}

#[test]
fn b111_a149_grant_rewards_two_clay_rooms_once_and_declining_grants_nothing() {
    play_two_clay_rooms(true);
}

fn play_two_clay_rooms(grant: bool) {
    use agricola_re_ai::{
        cards::CardKind,
        model::Space::*,
        pending::{PendingKind, PendingResolution, Transition},
    };
    let set = card_set_for_game(4, true);
    let mut hands = vec![Vec::new(); 4];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|def| def.kind == kind)
            .map(|def| def.id.clone())
            .collect();
        if kind == CardKind::Occupation {
            let rustic = ids.iter().position(|id| id == "B111").unwrap();
            ids.swap(0, rustic);
            if grant {
                let artist = ids.iter().position(|id| id == "A149").unwrap();
                ids.swap(1, artist);
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend_from_slice(&ids[seat * 7..(seat + 1) * 7]);
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    g.apply(Action {
        space: Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B111".into(),
        },
    })
    .unwrap();
    let mut renovated = false;
    let mut has_artist = false;
    for _ in 0..88 {
        let legal = g.legal_spaces();
        if g.public.active_player == 0 {
            let p = &g.public.players[0];
            let before = (p.supply.food, p.bonus_points);
            if grant && !has_artist && p.supply.food >= 1 && legal.contains(&Lessons) {
                g.apply(Action {
                    space: Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "A149".into(),
                    },
                })
                .unwrap();
                has_artist = true;
                continue;
            }

            if !renovated && g.public.round < 9 && legal.contains(&HouseRedevelopment) {
                g.apply(Action {
                    space: HouseRedevelopment,
                    detail: Detail::Renovate {
                        bonus_improvement: None,
                        instant_bake: 0,
                        pastures: vec![],
                    },
                })
                .unwrap();
                assert_eq!(g.public.players[0].house, House::Clay);
                assert_eq!(
                    (
                        g.public.players[0].supply.food,
                        g.public.players[0].bonus_points
                    ),
                    before
                );
                renovated = true;
                continue;
            }
            if renovated
                && p.supply.clay >= 10
                && p.supply.reed >= 4
                && if grant {
                    has_artist && legal.contains(&TravelingPlayers)
                } else {
                    legal.contains(&FarmExpansion)
                }
                && !g.will_harvest_after_work()
            {
                if grant {
                    let Transition::Paused(decision) = g
                        .apply_with_decisions(Action {
                            space: TravelingPlayers,
                            detail: Detail::None,
                        })
                        .unwrap()
                    else {
                        panic!("A149 must offer the build")
                    };
                    assert!(
                        matches!(&decision.kind, PendingKind::BuildRooms { source_card, .. } if source_card == "A149")
                    );
                    let saved = g.save_json().unwrap();
                    let mut declined = Game::load_json(&saved).unwrap();
                    declined
                        .resolve_pending_and_resume(PendingResolution::BuildRooms { sites: vec![] })
                        .unwrap();
                    let control = &declined.public.players[0];
                    assert_eq!(control.rooms(), 2);
                    assert_eq!(control.bonus_points, before.1);
                    g.resolve_pending_and_resume(PendingResolution::BuildRooms {
                        sites: vec![1, 6],
                    })
                    .unwrap();
                    let p = &g.public.players[0];
                    assert_eq!(p.rooms(), 4);
                    assert_eq!(
                        (p.supply.food, p.bonus_points),
                        (control.supply.food + 4, before.1 + 2)
                    );
                    let saved = g.save_json().unwrap();
                    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
                    return;
                }
                g.apply(Action {
                    space: FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![1, 6],
                        stables: vec![],
                    },
                })
                .unwrap();
                let p = &g.public.players[0];
                assert_eq!(p.rooms(), 4);
                assert_eq!(
                    (p.supply.food, p.bonus_points),
                    (before.0 + 4, before.1 + 2)
                );
                let save = g.save_json().unwrap();
                assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
                return;
            }
        }
        let candidates: &[Space] = if g.public.active_player == 0 {
            &[
                Hollow,
                ReedBank,
                ClayPit,
                Fishing,
                GrainSeeds,
                Grove,
                Copse,
                DayLaborer,
                ResourceMarket,
                Forest,
            ]
        } else {
            &[
                Fishing,
                GrainSeeds,
                Grove,
                Copse,
                DayLaborer,
                ResourceMarket,
                Forest,
                ClayPit,
            ]
        };
        let space = *candidates
            .iter()
            .find(|s| legal.contains(s))
            .expect("filler");
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    panic!("no real clay-room construction");
}

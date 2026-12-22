use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy, SimpleDetails};

fn fixture_with_food(through: u8, take_food: bool) -> Game {
    let mut set = card_set_for_game(2, true);
    let i = set
        .definitions
        .iter()
        .position(|c| c.id == "A020")
        .expect("A020 is in the actual experimental pool");
    let actual = set.definitions.remove(i);
    // Isolate the CPU decision from unrelated high-value minors, not A020.
    for card in set
        .definitions
        .iter_mut()
        .filter(|card| card.kind == CardKind::MinorImprovement)
    {
        card.cost = vec![(Good::Stone, 30)];
    }
    set.definitions.insert(0, actual);
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(|c| c.kind == kind)
            .take(14)
            .map(|c| c.id.clone())
            .collect::<Vec<_>>()
    };
    let occupation = ids(CardKind::Occupation);
    let minor = ids(CardKind::MinorImprovement);
    let hands = (0..2)
        .map(|seat| {
            occupation[seat * 7..seat * 7 + 7]
                .iter()
                .chain(&minor[seat * 7..seat * 7 + 7])
                .cloned()
                .collect()
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    while game.public.round < through {
        let legal = game.available_spaces();
        let space = if game.public.active_player == 0 && legal.contains(&Space::GrainSeeds) {
            Space::GrainSeeds
        } else if take_food && game.public.active_player == 0 && legal.contains(&Space::Fishing) {
            Space::Fishing
        } else {
            [
                Space::Forest,
                Space::ReedBank,
                Space::ClayPit,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|s| legal.contains(s))
            .unwrap()
        };
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    game
}

fn fixture(through: u8) -> Game {
    fixture_with_food(through, true)
}

fn play(cells: &[usize]) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorWithPlow {
            card_id: "A020".into(),
            cells: cells.to_vec(),
        },
    }
}

#[test]
fn a020_payment_and_explicit_zero_one_two_fields_replay() {
    for round in 1..=6 {
        let mut source = fixture(round);
        if round == 1 {
            let before = source.save_json().unwrap();
            assert!(source.apply(play(&[14])).is_err());
            assert_eq!(source.save_json().unwrap(), before);
        }
        source
            .apply(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        source
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        if (4..=5).contains(&round) {
            assert!(source.public.players[0].supply.food >= 1);
        }
        let frozen = source.save_json().unwrap();
        if round <= 5 {
            let unchosen = Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A020".into(),
                },
            };
            assert!(source.apply(unchosen).is_err());
            assert_eq!(source.save_json().unwrap(), frozen);
        }
        for sites in [vec![0], vec![14, 14], vec![14, 11], vec![14, 13, 12]] {
            assert!(source.apply(play(&sites)).is_err());
            assert_eq!(source.save_json().unwrap(), frozen);
        }
        if round == 6 {
            assert!(source.apply(play(&[])).is_err());
            assert_eq!(source.save_json().unwrap(), frozen);
            continue;
        }
        let obs = source.observation(0).unwrap();
        let action = if round <= 3 {
            CardChoiceDetails.produce(&obs, Space::MeetingPlace)
        } else {
            SimpleDetails.produce(&obs, Space::MajorImprovement)
        }
        .expect("legal CPU action");
        assert!(
            matches!(action.detail, Detail::PlayMinorWithPlow {ref card_id,ref cells}
            if card_id=="A020" && cells.len()==2),
            "round {round} generated {action:?}"
        );
        assert!(source.validate_action(&action).is_ok());
        for (sites, n) in [(&[][..], 0), (&[14][..], 1), (&[14, 13][..], 2)] {
            let mut game = source.clone();
            let before = &source.public.players[0];
            game.apply(play(sites)).unwrap();
            let after = &game.public.players[0];
            assert_eq!(after.farm_fields(), n);
            assert_eq!(before.supply.grain - after.supply.grain, 1);
            let meeting_food = source
                .public
                .accumulations
                .get(&Space::MeetingPlace)
                .copied()
                .unwrap_or(0);
            assert_eq!(
                after.supply.food,
                before.supply.food + meeting_food - u32::from(round >= 4)
            );
            assert!(after.played_cards.contains(&"A020".to_owned()));
            assert_eq!(after.card_points, 0);
            let saved = game.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
        }
    }
}

#[test]
fn a020_exact_affordability_requires_round_and_surcharge() {
    let g = fixture(1);
    let c = g.card_set.definition("A020").unwrap();
    let mut p = g.public.players[0].clone();
    p.supply.grain = 1;
    p.supply.food = 0;
    for round in 0..=14 {
        assert_eq!(
            agricola_re_ai::cards::can_play(&g.card_set, c, &p, round, 0),
            (1..=3).contains(&round)
        );
    }
    p.supply.food = 1;
    for round in 0..=14 {
        assert_eq!(
            agricola_re_ai::cards::can_play(&g.card_set, c, &p, round, 0),
            (1..=5).contains(&round)
        );
    }
}

#[test]
fn a020_does_not_spend_uncollected_meeting_food() {
    let mut source = fixture_with_food(5, false);
    assert_eq!(source.public.players[0].supply.food, 0);
    for space in [Space::GrainSeeds, Space::Forest] {
        source
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    assert!(source.public.players[0].supply.grain > 0);
    let before = source.save_json().unwrap();
    assert!(source.apply(play(&[14])).is_err());
    assert_eq!(source.save_json().unwrap(), before);
    assert!(!source
        .detail_hints(Space::MeetingPlace)
        .minors
        .contains(&"A020".into()));
    let obs = source.observation(0).unwrap();
    assert!(!matches!(SimpleDetails.produce(&obs,Space::MeetingPlace),
        Some(Action {detail:Detail::PlayMinorWithPlow {card_id,..},..}) if card_id=="A020"));
}

#[test]
fn a020_registered_only_in_the_experimental_pools() {
    for n in 2..=4 {
        let normal = card_set_for_game(n, false);
        let experimental = card_set_for_game(n, true);
        assert!(normal.definition("A020").is_none());
        let card = experimental
            .definition("A020")
            .expect("available at this player count");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Grain, 1)]);
        assert_eq!(card.points, 0);
    }
    let basic = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    assert_eq!(basic.definitions.len(), 58);
    assert!(basic.definition("A020").is_none());
}

#[test]
fn a020_uses_the_chosen_two_tiles_for_another_seats_b159() {
    let set = card_set_for_game(4, true);
    let occupations = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != "B159")
        .take(28)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>();
    let minors = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "A020")
        .take(28)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>();
    let mut hands = (0..4)
        .map(|seat| {
            occupations[seat * 7..seat * 7 + 7]
                .iter()
                .chain(&minors[seat * 7..seat * 7 + 7])
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    hands[0][7] = "A020".into();
    hands[1][0] = "B159".into();
    let mut root = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::GrainSeeds, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B159".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Grove, Detail::None),
    ] {
        root.apply(Action { space, detail }).unwrap();
    }
    let old = root.public.players[1].supply.food;
    assert!(root.public.players[1].played_cards.contains(&"B159".into()));
    for cells in [&[][..], &[14, 13][..], &[13, 14][..]] {
        let mut game = root.clone();
        game.apply(play(cells)).unwrap();
        assert_eq!(game.public.players[0].farm_fields(), cells.len());
        assert_eq!(
            game.public.players[1].supply.food - old,
            u32::from(cells.len() == 2)
        );
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
    let mut b159_only = root;
    b159_only
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 14 },
        })
        .unwrap();
    assert_eq!(b159_only.public.players[0].farm_fields(), 1);
    assert_eq!(b159_only.public.players[1].supply.food, old);
}

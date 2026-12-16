// E017 uses the normal worker and sow engine, including recorded cell order.
use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Crop, Game, Good, Space, Tile};
use agricola_re_ai::Config;

const ID: &str = "E017";
fn make() -> Game {
    make_with_drill(false)
}
fn make_with_drill(with_drill: bool) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    if with_drill {
        set.definitions.push(
            agricola_re_ai::cards::card_set_for_game(2, true)
                .definition("D017")
                .unwrap()
                .clone(),
        );
    }
    set.definitions.push(CardDefinition {
        id: ID.into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::Passive {
                rule: PassiveRule::SkimmerPlow,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(|c| c.kind == kind && ![ID, "D017"].contains(&c.id.as_str()))
            .map(|c| c.id.clone())
            .collect::<Vec<_>>()
    };
    let o = ids(CardKind::Occupation);
    let m = ids(CardKind::MinorImprovement);
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        vec![
            o[..7]
                .iter()
                .chain(&m[..if with_drill { 5 } else { 6 }])
                .cloned()
                .chain([ID.into()])
                .chain(with_drill.then(|| "D017".to_string()))
                .collect(),
            o[7..14].iter().chain(&m[6..13]).cloned().collect(),
        ],
        1,
    )
    .unwrap()
}
fn occupation(g: &mut Game, index: usize) {
    let mut ids: Vec<_> = g.cards.hands[0]
        .iter()
        .filter(|id| {
            g.card_set
                .definition(id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .cloned()
        .collect();
    let card_id = ids.remove(index);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id },
    })
    .unwrap();
}
fn take(g: &mut Game, space: Space) {
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}
fn before_card() -> Game {
    prepare_card(make())
}
fn prepare_card(mut g: Game) -> Game {
    take(&mut g, Space::ReedBank);
    occupation(&mut g, 0);
    take(&mut g, Space::ClayPit);
    take(&mut g, Space::Forest);
    take(&mut g, Space::Fishing);
    occupation(&mut g, 0);
    take(&mut g, Space::ClayPit);
    g
}
fn after_card() -> Game {
    play_skimmer(before_card())
}
fn play_skimmer(mut g: Game) -> Game {
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor { card_id: ID.into() },
    })
    .unwrap();
    assert_eq!(g.public.players[0].sow_yield_delta, -1);
    assert_eq!(g.public.players[1].sow_yield_delta, 0);
    g
}
fn fields(g: &Game) -> Vec<usize> {
    g.public.players[0]
        .farm
        .iter()
        .enumerate()
        .filter_map(|(i, c)| matches!(c.tile, Tile::Field { .. }).then_some(i))
        .collect()
}
fn roundtrip(g: &Game) {
    let save = g.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}
fn far(cells: [usize; 2]) -> Action {
    Action {
        space: Space::Farmland,
        detail: Detail::PlowTwo { cells },
    }
}
fn drive(g: &mut Game, until: u8, move_starter: bool) {
    while g.public.round < until {
        let actor = g.public.active_player;
        let legal = g.available_spaces();
        if move_starter
            && g.public.round + 1 == until
            && actor == 1
            && legal.contains(&Space::MeetingPlace)
        {
            take(g, Space::MeetingPlace);
            continue;
        }
        let options = if actor == 0 {
            [
                Space::GrainSeeds,
                Space::DayLaborer,
                Space::Forest,
                Space::Fishing,
                Space::ReedBank,
                Space::ClayPit,
            ]
        } else {
            [
                Space::ClayPit,
                Space::Forest,
                Space::ReedBank,
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
            ]
        };
        take(g, options.into_iter().find(|s| legal.contains(s)).unwrap());
    }
}
fn harvest() -> Game {
    let mut g = after_card();
    drive(&mut g, 4, true);
    for s in [Space::Fishing, Space::GrainSeeds, Space::ClayPit] {
        take(&mut g, s);
    }
    assert!(g.will_harvest_after_work());
    g
}
fn cultivation() -> Game {
    let mut g = after_card();
    drive(&mut g, 13, false);
    assert!(g.available_spaces().contains(&Space::Cultivation));
    g
}

#[test]
fn explicit_two_requires_the_owner_and_accepts_only_legal_ordered_sites() {
    let mut g = before_card();
    let untouched = g.save_json().unwrap();
    assert!(g.apply(far([14, 13])).is_err());
    assert_eq!(g.save_json().unwrap(), untouched);
    let mut g = after_card();
    let untouched = g.save_json().unwrap();
    assert!(g
        .detail_hints(Space::Farmland)
        .skimmer_plow_pairs
        .contains(&[14, 13]));
    for cells in [[14, 14], [14, 7], [14, 0], [14, 15]] {
        assert!(g.apply(far(cells)).is_err());
        assert_eq!(g.save_json().unwrap(), untouched);
    }
    let mut single = g.clone();
    single
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 14 },
        })
        .unwrap();
    assert_eq!(fields(&single), vec![14]);
    roundtrip(&single);
    g.apply(far([14, 13])).unwrap();
    assert_eq!(fields(&g), vec![13, 14]);
    roundtrip(&g);
}
#[test]
fn actual_cultivation_sows_on_both_new_fields_with_one_fewer_token() {
    let mut g = cultivation();
    g.apply(Action {
        space: Space::Cultivation,
        detail: Detail::CultivateTwo {
            cells: [14, 13],
            plantings: vec![
                Plant {
                    cell: 14,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: 13,
                    crop: Crop::Grain,
                    extra: false,
                },
            ],
        },
    })
    .unwrap();
    assert_eq!(fields(&g), vec![13, 14]);
    for i in [13, 14] {
        assert_eq!(
            g.public.players[0].farm[i].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }
    roundtrip(&g);
}
#[test]
fn normal_play_saves_are_consistent_through_harvest_and_declining_extra_field() {
    let g = harvest();
    for two in [false, true] {
        let mut p = g.clone();
        if two {
            p.apply(far([14, 13])).unwrap();
        } else {
            p.apply(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 14 },
            })
            .unwrap();
        }
        assert_eq!(p.public.round, 5);
        assert_eq!(fields(&p).len(), if two { 2 } else { 1 });
        roundtrip(&p);
    }
}
#[test]
fn sow_penalty_is_per_field_and_b115_still_pays_for_its_optional_extra() {
    let mut g = after_card();
    let owner = &mut g.public.players[0];
    owner.supply.grain = 2;
    owner.supply.vegetable = 2;
    owner.extra_sow_crop_per_field = 1;
    for cell in [14, 13] {
        owner.farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    agricola_re_ai::engine::sow(
        owner,
        &[
            Plant {
                cell: 14,
                crop: Crop::Grain,
                extra: false,
            },
            Plant {
                cell: 13,
                crop: Crop::Vegetable,
                extra: true,
            },
        ],
    )
    .unwrap();
    assert_eq!(owner.supply.grain, 1);
    assert_eq!(owner.supply.vegetable, 0);
    assert_eq!(
        owner.farm[14].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
    assert_eq!(
        owner.farm[13].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );
}

#[test]
fn offered_policy_pair_is_legal_and_the_first_field_controls_adjacency() {
    use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
    let mut game = after_card();
    let choice = SimpleDetails
        .produce(&game.observation(0).unwrap(), Space::Farmland)
        .unwrap();
    assert!(matches!(choice.detail, Detail::PlowTwo { .. }));
    game.clone().apply(choice).unwrap();
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 14 },
    })
    .unwrap();
    drive(&mut game, 4, false);
    let save = game.save_json().unwrap();
    // Cell 12 is legal only after 13 connects it to the existing field 14.
    assert!(game.apply(far([12, 13])).is_err());
    assert_eq!(game.save_json().unwrap(), save);
    game.apply(far([13, 12])).unwrap();
    assert_eq!(fields(&game), vec![12, 13, 14]);
    roundtrip(&game);
}

#[test]
fn saved_yield_is_verified_in_an_e017_game_before_the_next_sow() {
    let game = after_card();
    let mut altered =
        serde_json::from_str::<serde_json::Value>(&game.save_json().unwrap()).unwrap();
    altered["public"]["players"][0]["sow_yield_delta"] = serde_json::json!(0);
    assert!(Game::load_json(&altered.to_string())
        .unwrap_err()
        .contains("saved sow yield"));
    roundtrip(&game);
}

#[test]
fn registered_for_each_experimental_table_only() {
    use agricola_re_ai::cards::card_set_for_game;
    assert!(verified_basic_card_set(2).unwrap().definition(ID).is_none());
    let expected = make().card_set.definition(ID).unwrap().clone();
    for n in 2..=4 {
        let cards = card_set_for_game(n, true);
        assert_eq!(cards.definition(ID), Some(&expected));
        assert!(card_set_for_game(n, false).definition(ID).is_none());
    }
}

#[test]
fn drill_harrow_must_leave_the_selected_cultivation_pair_legal() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    let mut game = play_skimmer(prepare_card(make_with_drill(true)));
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D017".into(),
        },
    })
    .unwrap();
    drive(&mut game, 13, false);
    assert!(game.public.players[0].supply.food >= 3);
    let work = Action {
        space: Space::Cultivation,
        detail: Detail::CultivateTwo {
            cells: [14, 13],
            plantings: vec![Plant {
                cell: 14,
                crop: Crop::Grain,
                extra: false,
            }],
        },
    };
    let Transition::Paused(pending) = game.apply_with_decisions(work).unwrap() else {
        panic!("D017 must offer its optional before-sow field");
    };
    let PendingKind::PlowFields {
        source_card,
        valid_sites,
        ..
    } = &pending.kind
    else {
        panic!("{pending:?}")
    };
    assert_eq!(source_card, "D017");
    assert!(!valid_sites.contains(&12)); // Adjacent to the second chosen cell, but not the first.
    assert!(!valid_sites.contains(&14));
    assert!(!valid_sites.contains(&13));
    let site = valid_sites.iter().position(|&i| i == 9).unwrap();
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![site],
    })
    .unwrap();
    assert_eq!(fields(&game), vec![9, 13, 14]);
    roundtrip(&game);
}

#[test]
fn drill_harrow_never_pauses_an_unowned_or_impossible_pair_and_can_enable_sowing() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    for owns_skimmer in [false, true] {
        let mut base = prepare_card(make_with_drill(true));
        if owns_skimmer {
            base = play_skimmer(base);
        }
        base.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D017".into(),
            },
        })
        .unwrap();
        drive(&mut base, 13, false);
        let original = base.save_json().unwrap();
        let grain = Plant {
            cell: 14,
            crop: Crop::Grain,
            extra: false,
        };
        let cultivate = |cells, plantings| Action {
            space: Space::Cultivation,
            detail: Detail::CultivateTwo { cells, plantings },
        };
        let mut invalid = vec![
            cultivate([14, 14], vec![grain.clone()]),
            cultivate([14, 13], vec![grain.clone(), grain.clone()]),
            cultivate(
                [14, 13],
                vec![Plant {
                    cell: 2,
                    ..grain.clone()
                }],
            ),
            cultivate(
                [14, 13],
                vec![Plant {
                    crop: Crop::Vegetable,
                    ..grain.clone()
                }],
            ),
        ];
        if !owns_skimmer {
            invalid.push(cultivate([14, 13], vec![grain.clone()]));
        }
        for action in invalid {
            let mut staged = base.clone();
            assert!(staged.apply_with_decisions(action.clone()).is_err());
            assert!(staged.pending().is_none());
            assert_eq!(staged.save_json().unwrap(), original);
            assert!(staged.apply(action).is_err());
            assert!(staged.pending().is_none());
            assert_eq!(staged.save_json().unwrap(), original);
        }
        if owns_skimmer {
            let work = cultivate([14, 13], vec![Plant { cell: 9, ..grain }]);
            let mut automatic = base.clone();
            automatic.apply(work.clone()).unwrap();
            let Transition::Paused(pending) = base.apply_with_decisions(work).unwrap() else {
                panic!("the extra field should enable this planting");
            };
            let PendingKind::PlowFields { valid_sites, .. } = &pending.kind else {
                panic!("{pending:?}");
            };
            assert_eq!(*valid_sites, vec![9]);
            let staged = base.save_json().unwrap();
            assert!(base
                .resolve_pending_and_resume(PendingResolution::PlowFields {
                    site_indices: vec![]
                })
                .is_err());
            assert_eq!(base.save_json().unwrap(), staged);
            base.resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: vec![0],
            })
            .unwrap();
            assert_eq!(fields(&base), vec![9, 13, 14]);
            assert_eq!(base.save_json().unwrap(), automatic.save_json().unwrap());
            roundtrip(&base);
        }
    }
}

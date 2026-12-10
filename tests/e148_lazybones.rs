//! End-to-end and boundary tests for E148 怠け者 (Lazybones).
//!
//! Covers:
//! 1. Registry & 4+ player pool eligibility (`MinimumPlayers(4)`, absent in 2p/3p).
//! 2. On-play reservation across 0..=4 available stables (including 0-stable no-pause
//!    completion, subset choice, empty subset choice, and validation rejections for
//!    duplicates, non-candidate spaces, and exceeding `max_stables`).
//! 3. Unbuilt stable supply isolation across all build paths (`FarmExpansion`,
//!    `OnPlayBuildStable`, `AfterWorkerSpaceBuildStable`, `AfterRenovationBuildStable`)
//!    while `occupied_stables()` continues counting only farm-built stables.
//! 4. Self-use non-trigger and non-reserved space non-trigger.
//! 5. Opponent trigger on all 4 printed spaces (`GrainSeeds`, `Farmland`,
//!    `DayLaborer`, `FarmExpansion`) onto both `Tile::Empty` and unstabled
//!    `Tile::Pasture`, mandatory 0-wood placement, and single-use consumption.
//! 6. Full-board 0-legal-site fallback (BGA ruling #136140): no pause or error,
//!    reservation consumed, stable returned to owner's unbuilt supply.
//! 7. Multi-player simultaneous pause chaining (two E148/A128/C152 owners),
//!    headless `Game::apply` default resolution, `apply_for_ai`, free-action
//!    invariants, save/load roundtrip, and `Game::replay` + `state_hash` determinism.

use agricola_re_ai::cards::{
    e148_lazybones, verified_after_worker_space_cards, verified_band_b_cards,
    verified_band_e_high_count_cards, verified_build_stable_cards,
    verified_complex_other_player_and_timing_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, FreeAction};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{pasture_border, Config, Game, Good, Pasture, Space, Tile, FARM_CELLS};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::policy::apply_for_ai;
use agricola_re_ai::registry::{build_default_registry, CardPool};

fn build_game(players: usize, extra_cards: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_band_e_high_count_cards(players);
    definitions.extend(extra_cards);
    let mut occ_idx = 0usize;
    let mut min_idx = 0usize;
    while definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count()
        < players * 7
    {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("PAD_OCC_{occ_idx}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        occ_idx += 1;
    }
    while definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count()
        < players * 7
    {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("PAD_MIN_{min_idx}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        min_idx += 1;
    }
    let cfg = Config {
        seed: 148,
        additional_action_space_enabled: false,
        players,
    };
    Game::with_cards(cfg, CardSet { definitions }).expect("game builds")
}

fn place_in_hand(game: &mut Game, owner: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
        }
    }
    if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
        game.cards.undealt.remove(pos);
    }
    if !game.cards.hands[owner].iter().any(|id| id == card_id) {
        game.cards.hands[owner].push(card_id.to_owned());
    }
}

fn place_in_played(game: &mut Game, owner: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
        }
    }
    if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
        game.cards.undealt.remove(pos);
    }
    if !game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == card_id)
    {
        game.public.players[owner]
            .played_cards
            .push(card_id.to_owned());
    }
}

#[test]
fn e148_definition_and_4p_pool_eligibility() {
    let def = e148_lazybones();
    assert_eq!(def.id, "E148");
    assert_eq!(def.kind, CardKind::Occupation);
    assert!(def.cost.is_empty());
    assert_eq!(def.points, 0);
    assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        def.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::LazybonesReserveStables {
                spaces: vec![
                    Space::GrainSeeds,
                    Space::Farmland,
                    Space::DayLaborer,
                    Space::FarmExpansion,
                ],
            },
        ]
    );

    assert!(verified_band_e_high_count_cards(2).is_empty());
    assert!(verified_band_e_high_count_cards(3).is_empty());
    assert_eq!(verified_band_e_high_count_cards(4).len(), 1);

    let reg = build_default_registry().expect("default registry builds");
    let reg_card = reg.get_by_external("E148").expect("E148 registered");
    assert!(!CardPool::new(&reg, 2, true).contains(reg_card.id));
    assert!(!CardPool::new(&reg, 3, true).contains(reg_card.id));
    assert!(CardPool::new(&reg, 4, true).contains(reg_card.id));
}

#[test]
fn e148_on_play_zero_available_stables_completes_without_pause() {
    let mut game = build_game(4, vec![]);
    let actor = game.public.active_player;
    place_in_hand(&mut game, actor, "E148");
    for cell in [2, 3, 4, 6] {
        game.public.players[actor].farm[cell].stable = true;
    }
    assert_eq!(game.public.players[actor].occupied_stables(), 4);
    assert_eq!(game.public.players[actor].available_stables(), 0);

    let transition = game
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E148".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("playing E148 with 4 built stables succeeds");
    assert!(matches!(transition, Transition::Completed));
    assert!(game.pending.is_none());
    assert!(game.public.players[actor].e148_reserved_spaces.is_empty());
    assert_eq!(game.public.players[actor].occupied_stables(), 4);
}

#[test]
fn e148_on_play_reserves_subset_and_rejects_invalid_resolutions() {
    for built_stables in 0..=3 {
        let mut game = build_game(4, vec![]);
        let actor = game.public.active_player;
        place_in_hand(&mut game, actor, "E148");
        let cells = [2usize, 3, 4];
        for &c in &cells[..built_stables] {
            game.public.players[actor].farm[c].stable = true;
        }
        let expected_max = 4 - built_stables;

        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "E148".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("E148 play pauses");

        let pending = match transition {
            Transition::Paused(p) => p,
            Transition::Completed => panic!("expected pause when {expected_max} stables available"),
        };
        assert_eq!(pending.player, actor);
        match &pending.kind {
            PendingKind::ReserveStablesOnActionSpaces {
                source_card,
                candidate_spaces,
                max_stables,
            } => {
                assert_eq!(source_card, "E148");
                assert_eq!(
                    candidate_spaces,
                    &vec![
                        Space::GrainSeeds,
                        Space::Farmland,
                        Space::DayLaborer,
                        Space::FarmExpansion,
                    ]
                );
                assert_eq!(*max_stables, expected_max);
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }

        // Reject duplicate space
        let hash_before = game.state_hash();
        assert!(game
            .resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
                spaces: vec![Space::GrainSeeds, Space::GrainSeeds],
            })
            .is_err());
        assert_eq!(game.state_hash(), hash_before);

        // Reject non-candidate space
        assert!(game
            .resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
                spaces: vec![Space::Forest],
            })
            .is_err());
        assert_eq!(game.state_hash(), hash_before);

        // Reject count > max_stables (when max_stables < 4)
        if expected_max < 4 {
            assert!(game
                .resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
                    spaces: vec![
                        Space::GrainSeeds,
                        Space::Farmland,
                        Space::DayLaborer,
                        Space::FarmExpansion,
                    ],
                })
                .is_err());
            assert_eq!(game.state_hash(), hash_before);
        }

        // Valid subset resolution (including empty subset when built_stables == 3)
        let chosen: Vec<Space> = if built_stables == 3 {
            vec![]
        } else {
            [
                Space::GrainSeeds,
                Space::Farmland,
                Space::DayLaborer,
                Space::FarmExpansion,
            ]
            .into_iter()
            .take(expected_max)
            .collect()
        };
        let done = game
            .resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
                spaces: chosen.clone(),
            })
            .expect("valid subset resolves");
        assert!(matches!(done, Transition::Completed));
        assert_eq!(
            game.public.players[actor].e148_reserved_spaces.len(),
            chosen.len()
        );
        assert_eq!(game.public.players[actor].occupied_stables(), built_stables);
        assert_eq!(
            game.public.players[actor].available_stables(),
            4 - built_stables - chosen.len()
        );
    }
}

#[test]
fn e148_supply_isolation_blocks_all_stable_building_paths() {
    let mut extra = verified_build_stable_cards();
    extra.extend(verified_after_worker_space_cards());
    extra.extend(verified_band_b_cards());
    let mut game = build_game(4, extra);
    let owner = 0usize;
    game.public.active_player = owner;

    // Owner has 1 built stable + 3 stables reserved on E148 => 0 available stables.
    place_in_played(&mut game, owner, "E148");
    game.public.players[owner].farm[2].stable = true;
    game.public.players[owner].e148_reserved_spaces.extend([
        Space::GrainSeeds,
        Space::Farmland,
        Space::DayLaborer,
    ]);
    assert_eq!(game.public.players[owner].occupied_stables(), 1);
    assert_eq!(game.public.players[owner].available_stables(), 0);

    // 1. FarmExpansion stable build is rejected when available_stables == 0.
    game.public.players[owner].supply.wood = 10;
    game.public.players[owner].supply.reed = 5;
    let snap = game.state_hash();
    assert!(game
        .apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![14],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .is_err());
    assert_eq!(game.state_hash(), snap);

    // 2. C002 (OnPlayBuildStable) plays cleanly but places 0 stables because
    //    `available_stables == 0` leaves `free_stable_site_candidates` empty.
    let mut game_c002 = game.clone();
    place_in_hand(&mut game_c002, owner, "C002");
    let t_c002 = game_c002
        .apply_with_plans(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C002".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("C002 plays legally with 0 available stables");
    assert!(matches!(t_c002, Transition::Completed));
    assert_eq!(game_c002.public.players[owner].occupied_stables(), 1);
    assert_eq!(game_c002.public.players[owner].available_stables(), 0);

    // 3. A015 (AfterWorkerSpaceBuildStable on Forest with 7+ wood) does NOT offer
    //    a stable build when available_stables == 0.
    place_in_played(&mut game, owner, "A015");
    game.public.accumulations.insert(Space::Forest, 3);
    let t = game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Forest succeeds without A015 pause when 0 available stables");
    assert!(matches!(t, Transition::Completed));
    assert_eq!(game.public.players[owner].occupied_stables(), 1);

    // 4. B016 (AfterRenovationBuildStable) does NOT offer a free stable when
    //    available_stables == 0.
    let mut game_ren = build_game(4, verified_band_b_cards());
    game_ren.public.active_player = owner;
    place_in_played(&mut game_ren, owner, "E148");
    place_in_played(&mut game_ren, owner, "B016");
    game_ren.public.players[owner].farm[2].stable = true;
    game_ren.public.players[owner].e148_reserved_spaces.extend([
        Space::GrainSeeds,
        Space::Farmland,
        Space::DayLaborer,
    ]);
    game_ren.public.players[owner].supply.clay = 5;
    game_ren.public.players[owner].supply.reed = 5;
    game_ren
        .public
        .revealed
        .push(agricola_re_ai::model::RoundCard::HouseRedevelopment);
    let t_ren = game_ren
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Renovation succeeds without B016 pause when 0 available stables");
    assert!(matches!(t_ren, Transition::Completed));
    assert_eq!(game_ren.public.players[owner].occupied_stables(), 1);
}

#[test]
fn e148_self_use_and_unreserved_spaces_do_not_trigger() {
    let mut game = build_game(4, vec![]);
    let owner = 0usize;
    place_in_played(&mut game, owner, "E148");
    game.public.players[owner]
        .e148_reserved_spaces
        .insert(Space::DayLaborer);

    // Owner uses their own reserved DayLaborer: reservation stays intact, no stable built.
    game.public.active_player = owner;
    let t_self = game
        .apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("owner uses DayLaborer");
    assert!(matches!(t_self, Transition::Completed));
    assert!(game.public.players[owner]
        .e148_reserved_spaces
        .contains(&Space::DayLaborer));
    assert_eq!(game.public.players[owner].occupied_stables(), 0);

    // Another player uses GrainSeeds (not in reserved set): nothing triggers.
    let t_other_unmarked = game
        .apply_with_plans(
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("other player uses unreserved GrainSeeds");
    assert!(matches!(t_other_unmarked, Transition::Completed));
    assert!(game.public.players[owner]
        .e148_reserved_spaces
        .contains(&Space::DayLaborer));
    assert_eq!(game.public.players[owner].occupied_stables(), 0);
}

#[test]
fn e148_opponent_triggers_all_four_spaces_empty_and_pasture_and_consumes_once() {
    let spaces_and_actions = [
        (
            Space::GrainSeeds,
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
        ),
        (
            Space::Farmland,
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
        ),
        (
            Space::DayLaborer,
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
        ),
        (
            Space::FarmExpansion,
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![14],
                },
            },
        ),
    ];

    for (idx, (space, opponent_action)) in spaces_and_actions.into_iter().enumerate() {
        let mut game = build_game(4, vec![]);
        let owner = 1usize;
        let actor = 0usize;
        game.public.active_player = actor;
        game.public.players[actor].supply.wood = 4;

        place_in_played(&mut game, owner, "E148");
        game.public.players[owner].supply.wood = 0; // Free stable requires 0 wood!
        game.public.players[owner]
            .e148_reserved_spaces
            .insert(space);
        game.public.players[owner]
            .e148_reserved_spaces
            .insert(if space == Space::DayLaborer {
                Space::GrainSeeds
            } else {
                Space::DayLaborer
            });

        // For odd indices, place the free stable into an unstabled fenced Pasture cell!
        let target_cell = if idx % 2 == 1 {
            let p_cell = 14usize;
            game.public.players[owner].farm[p_cell].tile = Tile::Pasture { id: 0 };
            game.public.players[owner].fences = pasture_border(&[p_cell]);
            game.public.players[owner].pastures.push(Pasture {
                id: 0,
                cells: vec![p_cell],
                animal: None,
                quantity: 0,
            });
            p_cell
        } else {
            13usize
        };

        let transition = game
            .apply_with_plans(opponent_action.clone(), None, None, &SimpleHarvestDetails)
            .expect("opponent action triggers E148");
        let pending = match transition {
            Transition::Paused(p) => p,
            Transition::Completed => panic!("expected E148 pause on {space:?}"),
        };
        assert_eq!(pending.player, owner);

        let pos = match &pending.kind {
            PendingKind::PlaceTriggeredReservedStable {
                source_card,
                trigger_space,
                valid_sites,
            } => {
                assert_eq!(source_card, "E148");
                assert_eq!(*trigger_space, space);
                valid_sites
                    .iter()
                    .position(|&c| c == target_cell)
                    .expect("target cell offered in valid_sites")
            }
            other => panic!("unexpected pending kind: {other:?}"),
        };

        // Out-of-range site_index is rejected atomically.
        let paused_hash = game.state_hash();
        assert!(game
            .resolve_pending_and_resume(PendingResolution::PlaceTriggeredReservedStable {
                site_index: 99,
            })
            .is_err());
        assert_eq!(game.state_hash(), paused_hash);

        let resumed = game
            .resolve_pending_and_resume(PendingResolution::PlaceTriggeredReservedStable {
                site_index: pos,
            })
            .expect("placing triggered stable succeeds");
        assert!(matches!(resumed, Transition::Completed));
        assert!(game.public.players[owner].farm[target_cell].stable);
        assert_eq!(game.public.players[owner].occupied_stables(), 1);
        assert_eq!(game.public.players[owner].supply.wood, 0);
        // Only the triggered space was consumed; the other reserved space remains.
        assert!(!game.public.players[owner]
            .e148_reserved_spaces
            .contains(&space));
        assert_eq!(game.public.players[owner].e148_reserved_spaces.len(), 1);

        // Single-use check: clear `used` for next round simulation and have another
        // opponent use `space` again -> does NOT trigger a second time.
        game.public.used.remove(&space);
        game.public.active_player = 2;
        game.public.players[2].supply.wood = 4;
        let second = game
            .apply_with_plans(opponent_action, None, None, &SimpleHarvestDetails)
            .expect("second use of already-consumed space completes");
        assert!(matches!(second, Transition::Completed));
        assert_eq!(game.public.players[owner].occupied_stables(), 1);
        assert_eq!(game.public.players[owner].e148_reserved_spaces.len(), 1);
    }
}

#[test]
fn e148_full_board_fallback_returns_stable_to_supply_without_pause_or_error() {
    let mut game = build_game(4, vec![]);
    let actor = 0usize;
    let owner = 1usize;
    game.public.active_player = actor;
    place_in_played(&mut game, owner, "E148");
    game.public.players[owner]
        .e148_reserved_spaces
        .insert(Space::GrainSeeds);
    game.public.players[owner]
        .e148_reserved_spaces
        .insert(Space::DayLaborer);

    // Fill every farm cell of `owner` so 0 legal stable sites remain:
    // cells 0, 5 are Rooms; make cell 1 have a built stable; make all remaining
    // cells Fields (cannot hold stables).
    game.public.players[owner].farm[1].stable = true;
    for i in 0..FARM_CELLS {
        if i != 0 && i != 1 && i != 5 {
            game.public.players[owner].farm[i].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    assert_eq!(game.public.players[owner].occupied_stables(), 1);
    assert_eq!(game.public.players[owner].available_stables(), 1); // 4 - 1 built - 2 reserved

    let transition = game
        .apply_with_plans(
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("full-board trigger completes cleanly without pause");
    assert!(matches!(transition, Transition::Completed));
    assert!(game.pending.is_none());
    assert!(!game.public.players[owner]
        .e148_reserved_spaces
        .contains(&Space::GrainSeeds));
    assert!(game.public.players[owner]
        .e148_reserved_spaces
        .contains(&Space::DayLaborer));
    assert_eq!(game.public.players[owner].occupied_stables(), 1);
    // Consumed stable returned to owner's unbuilt supply: 4 - 1 built - 1 reserved = 2!
    assert_eq!(game.public.players[owner].available_stables(), 2);
}

#[test]
fn e148_chains_multiple_other_player_pauses_and_replays_deterministically() {
    // Seat 1 has E148, Seat 2 has a second E148-like occupation (or C152/A128);
    // test two different seats both pausing on `AfterWorkerOtherPlayers`, plus
    // full save/load and event-log `Game::replay` hash parity!
    let mut extra = verified_complex_other_player_and_timing_cards(4);
    extra.push(CardDefinition {
        use_limit: None,
        id: "E148_CLONE".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::LazybonesReserveStables {
            spaces: vec![Space::GrainSeeds, Space::DayLaborer],
        }],
        post_play: PostPlayDestination::PlayedArea,
    });
    let template = build_game(4, extra);
    let card_set = (*template.card_set).clone();
    let starter = template.public.start_player;
    let p1 = (starter + 1) % 4;
    let p2 = (starter + 2) % 4;

    // Build explicit disjoint 7-occ + 7-minor hands per seat so `load_json` and
    // `replay_with_setup_and_start_player` reconstruct the exact starting state.
    let mut occs: Vec<String> = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != "E148" && c.id != "E148_CLONE")
        .map(|c| c.id.clone())
        .collect();
    let mut mins: Vec<String> = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    let mut hands = vec![Vec::new(); 4];
    for (seat, hand) in hands.iter_mut().enumerate() {
        if seat == starter {
            hand.push("E148".into());
            hand.extend(occs.drain(..6));
        } else if seat == p1 {
            hand.push("E148_CLONE".into());
            hand.extend(occs.drain(..6));
        } else {
            hand.extend(occs.drain(..7));
        }
        hand.extend(mins.drain(..7));
    }

    let mut game = Game::with_cards_and_hands_with_start_player(
        template.config,
        card_set.clone(),
        hands,
        starter,
    )
    .expect("seeded setup builds");

    // Turn 1 (starter): play E148 on Lessons -> pause -> reserve [GrainSeeds, DayLaborer]
    let t1 = game
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E148".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("starter plays E148");
    assert!(matches!(t1, Transition::Paused(_)));
    let t1_done = game
        .resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
            spaces: vec![Space::GrainSeeds, Space::DayLaborer],
        })
        .expect("starter reserves 2 spaces");
    assert!(matches!(t1_done, Transition::Completed));

    // Turn 2 (p1): play E148_CLONE on ExtraLessons -> pause -> reserve [GrainSeeds]
    let t2 = game
        .apply_with_plans(
            Action {
                space: Space::ExtraLessons,
                detail: Detail::PlayOccupation {
                    card_id: "E148_CLONE".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("p1 plays E148_CLONE");
    assert!(matches!(t2, Transition::Paused(_)));
    let t2_done = game
        .resolve_pending_and_resume(PendingResolution::ReserveStablesOnActionSpaces {
            spaces: vec![Space::GrainSeeds],
        })
        .expect("p1 reserves GrainSeeds");
    assert!(matches!(t2_done, Transition::Completed));

    // Turn 3 (p2): uses GrainSeeds -> pauses FIRST for lower seat index, THEN chains
    // to the second owner!
    assert_eq!(game.public.active_player, p2);
    let t3 = game
        .apply_with_plans(
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("p2 uses GrainSeeds");
    let first_pause = match t3 {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected first E148 pause"),
    };
    let first_owner = starter.min(p1);
    let second_owner = starter.max(p1);
    assert_eq!(first_pause.player, first_owner);

    let t3_second = game
        .resolve_pending_and_resume(PendingResolution::PlaceTriggeredReservedStable {
            site_index: 0,
        })
        .expect("first owner places stable and chains to second owner");
    let second_pause = match t3_second {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected chained second E148 pause"),
    };
    assert_eq!(second_pause.player, second_owner);

    // Verify JSON save/load mid-pause preserves reserved spaces and pending decision!
    let saved_json = game.save_json().expect("save_json succeeds");
    let mut loaded = Game::load_json(&saved_json).expect("load_json succeeds");
    assert_eq!(loaded.state_hash(), game.state_hash());

    let t3_done = game
        .resolve_pending_and_resume(PendingResolution::PlaceTriggeredReservedStable {
            site_index: 1,
        })
        .expect("second owner places stable");
    assert!(matches!(t3_done, Transition::Completed));

    let loaded_done = loaded
        .resolve_pending_and_resume(PendingResolution::PlaceTriggeredReservedStable {
            site_index: 1,
        })
        .expect("loaded game resolves identically");
    assert!(matches!(loaded_done, Transition::Completed));
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(game.public.players[starter].occupied_stables(), 1);
    assert_eq!(game.public.players[p1].occupied_stables(), 1);

    // Free action while E148 still has DayLaborer reserved works cleanly on a probe clone.
    let mut probe = game.clone();
    let active = probe.public.active_player;
    probe.public.players[active].supply.grain = 1;
    probe
        .validate_free(
            active,
            &FreeAction::ConvertCrop {
                good: Good::Grain,
                quantity: 1,
            },
        )
        .expect("free action legal while E148 reservation active");

    // Verify headless one-shot `Game::apply` and `apply_for_ai` on DayLaborer trigger:
    let next_actor = game.public.active_player;
    assert_ne!(next_actor, starter);
    let mut headless = game.clone();
    headless
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("headless Game::apply resolves E148 default placement");
    assert_eq!(headless.public.players[starter].occupied_stables(), 2);

    let mut ai_game = game.clone();
    apply_for_ai(
        &mut ai_game,
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("apply_for_ai resolves E148 placement");
    assert_eq!(ai_game.public.players[starter].occupied_stables(), 2);

    // Replay the full pause/resume log from scratch and verify exact state_hash!
    let replayed = Game::replay_with_setup_and_start_player(
        headless.config.clone(),
        card_set,
        headless.log.initial_hands.clone(),
        headless.log.initial_start_player_override,
        &headless.log.events,
    )
    .expect("full event log replays");
    assert_eq!(replayed.state_hash(), headless.state_hash());
    assert_eq!(
        replayed.public.players[starter].e148_reserved_spaces,
        headless.public.players[starter].e148_reserved_spaces
    );
}

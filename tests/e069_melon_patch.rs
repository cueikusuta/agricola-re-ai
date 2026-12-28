//! E069 スイカ畑 (Melon Patch) - real game-path regression (Issue #2386).
//!
//! Every state change in these tests comes from a genuine game action: the
//! occupations are played at Lessons, the minor improvement at Meeting Place,
//! the vegetable is taken from the Vegetable Seeds space, the card field is
//! sown through the ordinary Grain Utilization Sow, and the harvest runs when
//! the round's last worker action ends it, using the feeding plan the owner
//! submits. No test injects a played card, a planted card field, or a
//! pre-built pending decision.
//!
//! Covered:
//! * the played card itself is one vegetable-only field (`vegetable_only`)
//!   that the real Sow accepts for vegetables;
//! * harvesting a non-last vegetable plows nothing;
//! * harvesting the LAST vegetable lets the owner plow exactly the chosen
//!   legal cell;
//! * declining the offer plows nothing;
//! * the printed 職業2 prerequisite is enforced transactionally at play.

use agricola_re_ai::card_field::{CardFieldCrop, CardFieldPlanting};
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{card_field_sow_cell, Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Crop, Observation, Space, Tile};
use agricola_re_ai::{Config, Game};

/// The owner's answer to the printed optional plow: accept every harvest once
/// the card is in play (the harvest hook must ignore the non-last vegetables)
/// or never accept.
///
/// The plan is built from the pre-harvest field phase (`Game::apply` plans from
/// a preview that already ran `harvest_fields`), so the decision cannot depend
/// on what is still standing on the card; it only names the cell. The hook
/// itself decides whether this harvest removed the LAST vegetable.
struct MelonPlow {
    accept: bool,
    cell: usize,
}

impl HarvestDetailPolicy for MelonPlow {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        // Keep the seeded vegetable for the card field: the feeding phase must
        // not eat it before the work phase sows it. Every source appears, so
        // the plan stays valid.
        let priorities = vec![
            FeedSource::StoredFood,
            FeedSource::Joinery,
            FeedSource::Pottery,
            FeedSource::Basketry,
            FeedSource::Cattle,
            FeedSource::Boar,
            FeedSource::Sheep,
            FeedSource::Grain,
            FeedSource::Vegetables,
        ];
        let owner = &obs.public.players[0];
        let card_in_play = obs.player_id == 0 && owner.played_cards.iter().any(|id| id == "E069");
        FeedingPlan {
            priorities,
            e069_plow_field: (self.accept && card_in_play).then_some(self.cell),
            ..FeedingPlan::default()
        }
    }
}

fn scenario_card_set() -> CardSet {
    let actual = card_set_for_game(2, true)
        .definition("E069")
        .expect("E069 joins the distribution pool")
        .clone();
    let mut definitions = vec![actual];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for seat in 0..2 {
            for index in 0..7 {
                definitions.push(CardDefinition {
                    id: format!("E069_SCENARIO_{kind:?}_{seat}_{index}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    CardSet::new(definitions)
}

fn scenario_hands() -> Vec<Vec<String>> {
    (0..2)
        .map(|seat| {
            (0..7)
                .flat_map(|index| {
                    [
                        format!("E069_SCENARIO_Occupation_{seat}_{index}"),
                        // Seat 0 holds the real card in place of one of its
                        // seven printed minor improvements.
                        if seat == 0 && index == 0 {
                            "E069".to_owned()
                        } else {
                            format!("E069_SCENARIO_MinorImprovement_{seat}_{index}")
                        },
                    ]
                })
                .collect()
        })
        .collect()
}

fn scenario_game() -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 69,
            additional_action_space_enabled: false,
        },
        scenario_card_set(),
        scenario_hands(),
        0,
    )
    .expect("the E069 scenario starts")
}

fn occupation_count(game: &Game, seat: usize) -> usize {
    game.public.players[seat]
        .played_cards
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .count()
}

fn card_field_planting(game: &Game) -> Option<CardFieldPlanting> {
    game.public.players[0]
        .card_fields
        .iter()
        .find(|field| field.spec.card_id == "E069")
        .and_then(|field| field.slots.first().copied().flatten())
}

/// Filler placements that never touch the spaces this scenario needs.
fn filler(legal: &[Space]) -> Action {
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("a filler space stays open");
    Action {
        space,
        detail: Detail::None,
    }
}

/// P0's next genuine action: two occupations at Lessons, E069 at Meeting Place,
/// one vegetable from Vegetable Seeds, then the ordinary Sow on the card field.
fn melon_action(
    game: &Game,
    legal: &[Space],
    occupation_to_play: &mut usize,
    sown: &mut bool,
) -> Action {
    let owner = &game.public.players[0];
    let planted = owner.played_cards.iter().any(|id| id == "E069");
    if !planted && occupation_count(game, 0) < 2 && legal.contains(&Space::Lessons) {
        let card_id = format!("E069_SCENARIO_Occupation_0_{occupation_to_play}");
        *occupation_to_play += 1;
        return Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id },
        };
    }
    // The printed 職業2 prerequisite is checked at play, so the card is only
    // offered once both occupations are down.
    if !planted && occupation_count(game, 0) >= 2 && legal.contains(&Space::MeetingPlace) {
        return Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E069".to_owned(),
            },
        };
    }
    if !*sown && card_field_planting(game).is_none() {
        if owner.supply.vegetable == 0 && legal.contains(&Space::VegetableSeeds) {
            return Action {
                space: Space::VegetableSeeds,
                detail: Detail::None,
            };
        }
        if owner.supply.vegetable > 0 && legal.contains(&Space::GrainUtilization) {
            *sown = true;
            return Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: card_field_sow_cell(0, 0),
                        crop: Crop::Vegetable,
                        extra: false,
                    }],
                    bake: 0,
                },
            };
        }
    }
    filler(legal)
}

/// Play the real action loop (P1 only takes filler spaces) until `last_round`
/// has finished or, with `stop_after_sow_harvest`, until the first harvest
/// after the card field was sown has resolved (its stack shrank by one).
/// Returns the game and the round in which the card field was sown.
fn run(policy: &MelonPlow, last_round: u8, stop_after_sow_harvest: bool) -> (Game, Option<u8>) {
    // A card field receives the vegetable stack of 2 when it is sown.
    const SOWN_STACK: u8 = 2;
    let mut game = scenario_game();
    let mut occupations_played = 0usize;
    let mut sown = false;
    let mut sown_round = None;
    while !game.public.finished && game.public.round <= last_round {
        let round = game.public.round;
        if let Some(planting) = card_field_planting(&game) {
            sown_round.get_or_insert(round);
            if stop_after_sow_harvest && planting.remaining < SOWN_STACK {
                break;
            }
        }
        let legal = game.legal_spaces();
        let action = if game.public.active_player == 0 {
            melon_action(&game, &legal, &mut occupations_played, &mut sown)
        } else {
            filler(&legal)
        };
        game.apply_with_harvest_policy(action, policy)
            .expect("the real action resolves");
    }
    (game, sown_round)
}

/// The printed prerequisite is 職業2 and the cost is none.
#[test]
fn e069_requires_two_played_occupations_at_play() {
    let mut game = scenario_game();
    let before = game.state_hash();
    let error = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E069".to_owned(),
            },
        })
        .expect_err("E069 needs two occupations");
    assert!(
        error.to_lowercase().contains("prerequisite"),
        "unexpected play error: {error}"
    );
    assert_eq!(
        game.state_hash(),
        before,
        "a rejected E069 play must not partially resolve"
    );

    // The same card is playable once the two occupations are played for real,
    // and playing it costs nothing else.
    let policy = MelonPlow {
        accept: false,
        cell: 10,
    };
    let (game, _) = run(&policy, 3, false);
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "E069"));
    assert_eq!(occupation_count(&game, 0), 2);
    assert_eq!(
        owner.card_fields.len(),
        1,
        "the card registers exactly one card field"
    );
    assert_eq!(owner.card_fields[0].spec.card_id, "E069");
    assert_eq!(
        owner.card_fields[0].spec.allowed_crops,
        vec![CardFieldCrop::Vegetable],
        "スイカ畑 is a vegetable-only field"
    );
    assert_eq!(
        owner.card_fields[0].slots,
        vec![None],
        "one slot that plants vegetables"
    );
    assert_eq!(owner.card_fields[0].spec.plants_as_fields, 1);
    assert_eq!(
        owner.card_fields[0].spec.sow_harvest_like,
        agricola_re_ai::card_field::SowHarvestLike::LikeVegetable,
        "スイカ畑 sows and harvests like a vegetable"
    );
}

/// A non-last vegetable never plows, even though the owner accepted.
#[test]
fn e069_nonlast_vegetable_never_plows_in_the_real_harvest() {
    let policy = MelonPlow {
        accept: true,
        cell: 10,
    };
    let (game, sown_round) = run(&policy, 12, true);
    assert!(
        sown_round.is_some(),
        "the card field was sown by the real Sow"
    );
    let owner = &game.public.players[0];
    let planting = card_field_planting(&game).expect("one vegetable stays on the card");
    assert_eq!(planting.crop, CardFieldCrop::Vegetable);
    assert_eq!(planting.remaining, 1, "the first harvest took one of two");
    assert_eq!(
        owner.farm_fields(),
        0,
        "harvesting a non-last vegetable must not plow"
    );
}

/// The last vegetable: the owner accepted, so exactly the chosen cell is
/// plowed, once.
#[test]
fn e069_last_vegetable_plows_the_chosen_cell_in_the_real_harvest() {
    let policy = MelonPlow {
        accept: true,
        cell: 10,
    };
    let (game, _) = run(&policy, 12, false);
    let owner = &game.public.players[0];
    assert!(
        card_field_planting(&game).is_none(),
        "the last vegetable was harvested"
    );
    assert_eq!(
        owner.farm_fields(),
        1,
        "the printed optional plow landed exactly once"
    );
    assert!(
        matches!(
            owner.farm[10].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ),
        "the plow landed on the cell the owner named, and only there"
    );
    assert!(
        owner.supply.vegetable >= 1,
        "the harvested vegetables stayed in the owner's supply"
    );
}

/// Declining the printed option plows nothing while still harvesting.
#[test]
fn e069_declined_plow_leaves_the_farm_unchanged_in_the_real_harvest() {
    let policy = MelonPlow {
        accept: false,
        cell: 10,
    };
    let (game, _) = run(&policy, 12, false);
    let owner = &game.public.players[0];
    assert!(
        card_field_planting(&game).is_none(),
        "the card field was emptied by the harvest"
    );
    assert_eq!(owner.farm_fields(), 0, "declining plows nothing");
}

/// Build a real game whose seat 0 hand holds E069 plus `E025` (and optionally
/// `E070` + `C072`) so every card and crop comes from genuine game actions.
fn immediate_e069_game(extra_cards: &[&str], seed: u64) -> Game {
    let pool = card_set_for_game(2, true);
    let mut definitions = vec![pool.definition("E069").expect("E069 in pool").clone()];
    for &cid in extra_cards {
        definitions.push(pool.definition(cid).expect("extra card in pool").clone());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for seat in 0..2 {
            for index in 0..7 {
                definitions.push(CardDefinition {
                    id: format!("E069_IMM_{seed}_{kind:?}_{seat}_{index}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    let hands = (0..2)
        .map(|seat| {
            (0..7)
                .flat_map(|index| {
                    let minor = if seat == 0 && index == 0 {
                        "E069".to_owned()
                    } else if seat == 0 && index >= 1 && index <= extra_cards.len() {
                        extra_cards[index - 1].to_owned()
                    } else {
                        format!("E069_IMM_{seed}_MinorImprovement_{seat}_{index}")
                    };
                    [format!("E069_IMM_{seed}_Occupation_{seat}_{index}"), minor]
                })
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        CardSet::new(definitions),
        hands,
        0,
    )
    .expect("immediate E069 scenario starts")
}

/// Real game-path regression: playing E025 豊作 in a non-harvest work turn
/// harvests the last vegetable from E069 and pauses with `e069_immediate_plow`.
/// Illegal cells fail closed (never auto-plowing cell 0); declining keeps the
/// farm unchanged; accepting plows exactly the chosen cell and survives
/// save/reload/replay.
#[test]
fn e069_immediate_field_phase_e025_offers_optional_plow_and_replays() {
    use agricola_re_ai::model::HARVEST_ROUNDS;
    use agricola_re_ai::pending::{PendingKind, PendingResolution};
    use agricola_re_ai::Transition;

    let mut game = immediate_e069_game(&["E025"], 23861);
    let policy = MelonPlow {
        accept: false,
        cell: 10,
    };
    let mut occ = 0usize;
    let mut plowed = 0usize;
    let farm_cells = [10usize, 11usize];
    let mut sown_all = false;
    let mut reached = false;

    while !game.public.finished && game.public.round <= 13 {
        let legal = game.legal_spaces();
        if game.public.active_player == 0 {
            let owner = &game.public.players[0];
            let e069_played = owner.played_cards.iter().any(|id| id == "E069");
            let e069_rem = card_field_planting(&game).map(|p| p.remaining);
            let grain_fields = owner
                .farm
                .iter()
                .filter(|c| {
                    matches!(
                        c.tile,
                        Tile::Field {
                            crop: Some(Crop::Grain),
                            remaining
                        } if remaining > 0
                    )
                })
                .count();
            let non_harvest = !HARVEST_ROUNDS.contains(&game.public.round);
            if non_harvest
                && e069_played
                && e069_rem == Some(1)
                && grain_fields >= 2
                && legal.contains(&Space::MeetingPlace)
            {
                reached = true;
                break;
            }
            let action = if occupation_count(&game, 0) < 2 && legal.contains(&Space::Lessons) {
                let id = format!("E069_IMM_23861_Occupation_0_{occ}");
                occ += 1;
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation { card_id: id },
                }
            } else if !e069_played
                && occupation_count(&game, 0) >= 2
                && legal.contains(&Space::MeetingPlace)
            {
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "E069".to_owned(),
                    },
                }
            } else if plowed < 2 && legal.contains(&Space::Farmland) {
                let cell = farm_cells[plowed];
                plowed += 1;
                Action {
                    space: Space::Farmland,
                    detail: Detail::Plow { cell },
                }
            } else if !sown_all && owner.supply.grain < 2 && legal.contains(&Space::GrainSeeds) {
                Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                }
            } else if !sown_all
                && e069_played
                && owner.supply.vegetable == 0
                && legal.contains(&Space::VegetableSeeds)
            {
                Action {
                    space: Space::VegetableSeeds,
                    detail: Detail::None,
                }
            } else if !sown_all
                && e069_played
                && plowed >= 2
                && owner.supply.vegetable >= 1
                && owner.supply.grain >= 2
                && legal.contains(&Space::GrainUtilization)
            {
                sown_all = true;
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![
                            Plant {
                                cell: card_field_sow_cell(0, 0),
                                crop: Crop::Vegetable,
                                extra: false,
                            },
                            Plant {
                                cell: farm_cells[0],
                                crop: Crop::Grain,
                                extra: false,
                            },
                            Plant {
                                cell: farm_cells[1],
                                crop: Crop::Grain,
                                extra: false,
                            },
                        ],
                        bake: 0,
                    },
                }
            } else {
                filler(&legal)
            };
            game.apply_with_harvest_policy(action, &policy)
                .expect("E069 immediate setup action succeeds");
        } else {
            game.apply_with_harvest_policy(filler(&legal), &policy)
                .expect("p1 filler succeeds");
        }
    }
    assert!(
        reached,
        "reached non-harvest turn with E069 remaining=1 and >=2 grain fields"
    );
    assert_eq!(game.public.players[0].farm_fields(), 2);

    let step = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E025".to_owned(),
            },
        })
        .expect("playing E025 runs immediate field phase");
    let Transition::Paused(pending) = step else {
        panic!("expected E069 immediate plow pause, got {step:?}");
    };
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        panic!("expected Custom pending for E069, got {:?}", pending.kind);
    };
    assert_eq!(source_card, "E069");
    assert_eq!(payload["type"], "e069_immediate_plow");
    let valid_cells: Vec<usize> = serde_json::from_value(payload["valid_cells"].clone()).unwrap();
    assert!(
        valid_cells.contains(&12),
        "cell 12 is adjacent to field 11: {valid_cells:?}"
    );
    assert!(!valid_cells.contains(&0), "cell 0 is a room, not plowable");

    // Illegal cell fails closed.
    let mut bad = game.clone();
    assert!(bad
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "cell": 0 }),
        })
        .is_err());

    // Decline leaves the farm at 2 fields.
    let mut declined = game.clone();
    let res = declined
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "cell": null }),
        })
        .expect("declining E069 immediate plow succeeds");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(declined.public.players[0].farm_fields(), 2);

    // Accept plows exactly cell 12 and replays identically.
    let mut accepted = game.clone();
    let res = accepted
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "cell": 12 }),
        })
        .expect("accepting E069 immediate plow succeeds");
    assert!(matches!(res, Transition::Completed));
    assert_eq!(accepted.public.players[0].farm_fields(), 3);
    assert!(matches!(
        accepted.public.players[0].farm[12].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));

    let saved = accepted.save_json().expect("save E069 immediate plow game");
    let restored = Game::load_json(&saved).expect("reload and replay E069 immediate plow");
    assert_eq!(restored.public, accepted.public);
    assert_eq!(restored.state_hash(), accepted.state_hash());
}

/// Real 3-step chain: playing C072 収穫祭計画 when BOTH E069 (last vegetable)
/// and E070 (last grain, with 1 vegetable yielded from E069 into supply) empty
/// in the same immediate field phase pauses in order: E069 plow -> E070 re-sow
/// -> C072 MajorOrMinorImprovementAction, and survives save/reload/replay.
#[test]
fn e069_and_e070_simultaneous_c072_immediate_field_phase_chains_all_three_and_replays() {
    use agricola_re_ai::model::HARVEST_ROUNDS;
    use agricola_re_ai::pending::{PendingKind, PendingResolution};
    use agricola_re_ai::Transition;

    let mut game = immediate_e069_game(&["E070", "C072"], 23862);
    let policy = MelonPlow {
        accept: false,
        cell: 10,
    };
    let mut occ = 0usize;
    let mut sown_e070 = false;
    let mut sown_e069 = false;
    let mut reached = false;

    while !game.public.finished && game.public.round <= 13 {
        let legal = game.legal_spaces();
        if game.public.active_player == 0 {
            let owner = &game.public.players[0];
            let e069_played = owner.played_cards.iter().any(|id| id == "E069");
            let e070_played = owner.played_cards.iter().any(|id| id == "E070");
            let e069_rem = card_field_planting(&game).map(|p| p.remaining);
            let e070_rem = owner
                .card_fields
                .iter()
                .find(|f| f.spec.card_id == "E070")
                .and_then(|f| f.slots.first().copied().flatten())
                .map(|p| p.remaining);
            let non_harvest = !HARVEST_ROUNDS.contains(&game.public.round);
            if non_harvest
                && e069_played
                && e070_played
                && e069_rem == Some(1)
                && e070_rem == Some(1)
                && owner.supply.food >= 1
                && legal.contains(&Space::MeetingPlace)
            {
                reached = true;
                break;
            }
            // Sow E070 (grain stack 3) in stage 2 (rounds 5-7) so harvests at
            // rounds 7 and 9 leave it at remaining=1 in round 10; sow E069
            // (vegetable stack 2) in stage 3 (rounds 8-9) so harvest at round 9
            // ALSO leaves E069 at remaining=1 in round 10.
            let action = if occupation_count(&game, 0) < 2 && legal.contains(&Space::Lessons) {
                let id = format!("E069_IMM_23862_Occupation_0_{occ}");
                occ += 1;
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation { card_id: id },
                }
            } else if !e070_played
                && occupation_count(&game, 0) >= 1
                && legal.contains(&Space::MeetingPlace)
            {
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "E070".to_owned(),
                    },
                }
            } else if !e069_played
                && occupation_count(&game, 0) >= 2
                && legal.contains(&Space::MeetingPlace)
            {
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "E069".to_owned(),
                    },
                }
            } else if !sown_e070
                && e070_played
                && owner.supply.grain == 0
                && legal.contains(&Space::GrainSeeds)
            {
                Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                }
            } else if !sown_e070
                && game.public.round >= 5
                && e070_played
                && owner.supply.grain >= 1
                && legal.contains(&Space::GrainUtilization)
            {
                sown_e070 = true;
                let idx = owner
                    .card_fields
                    .iter()
                    .position(|f| f.spec.card_id == "E070")
                    .unwrap();
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![Plant {
                            cell: card_field_sow_cell(idx, 0),
                            crop: Crop::Grain,
                            extra: false,
                        }],
                        bake: 0,
                    },
                }
            } else if !sown_e069
                && e069_played
                && owner.supply.vegetable == 0
                && legal.contains(&Space::VegetableSeeds)
            {
                Action {
                    space: Space::VegetableSeeds,
                    detail: Detail::None,
                }
            } else if !sown_e069
                && e069_played
                && owner.supply.vegetable >= 1
                && legal.contains(&Space::GrainUtilization)
            {
                sown_e069 = true;
                let idx = owner
                    .card_fields
                    .iter()
                    .position(|f| f.spec.card_id == "E069")
                    .unwrap();
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![Plant {
                            cell: card_field_sow_cell(idx, 0),
                            crop: Crop::Vegetable,
                            extra: false,
                        }],
                        bake: 0,
                    },
                }
            } else {
                filler(&legal)
            };
            game.apply_with_harvest_policy(action, &policy)
                .expect("3-step setup succeeds");
        } else {
            game.apply_with_harvest_policy(filler(&legal), &policy)
                .expect("p1 filler succeeds");
        }
    }
    assert!(
        reached,
        "reached non-harvest turn with both E069 and E070 at remaining=1"
    );

    let step1 = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".to_owned(),
            },
        })
        .expect("playing C072 triggers E069 first");
    let Transition::Paused(p1) = step1 else {
        panic!("expected E069 pause first: {step1:?}");
    };
    assert!(matches!(
        &p1.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "E069" && payload["type"] == "e069_immediate_plow"
    ));

    let step2 = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "cell": 11 }),
        })
        .expect("E069 plow chains into E070 resow");
    let Transition::Paused(p2) = step2 else {
        panic!("expected E070 pause second: {step2:?}");
    };
    assert!(matches!(
        &p2.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "E070" && payload["type"] == "e070_immediate_resow"
    ));

    let step3 = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "resow": true }),
        })
        .expect("E070 resow chains into C072 improvement");
    let Transition::Paused(p3) = step3 else {
        panic!("expected C072 improvement pause third: {step3:?}");
    };
    assert!(matches!(
        &p3.kind,
        PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "C072"
    ));

    let done = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(0),
        })
        .expect("C072 improvement completes the 3-step chain");
    assert!(matches!(done, Transition::Completed));
    assert!(matches!(
        game.public.players[0].farm[11].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));
    let e070_slot = game.public.players[0]
        .card_fields
        .iter()
        .find(|f| f.spec.card_id == "E070")
        .and_then(|f| f.slots.first().copied().flatten())
        .expect("E070 holds re-sown vegetable stack");
    assert_eq!(e070_slot.crop, CardFieldCrop::Vegetable);
    assert_eq!(e070_slot.remaining, 2);

    let saved = game.save_json().expect("save 3-step chain");
    let restored = Game::load_json(&saved).expect("reload and replay 3-step chain");
    assert_eq!(restored.public, game.public);
    assert_eq!(restored.state_hash(), game.state_hash());
}

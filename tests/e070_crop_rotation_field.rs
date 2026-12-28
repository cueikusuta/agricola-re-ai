//! E070 輪作畑 (Crop Rotation Field) - real game-path regression (Issue #728).
//!
//! Every state change comes from a genuine action: the occupation is played at
//! Lessons, the minor improvement at Meeting Place, the grain is taken from
//! Grain Seeds, the card field is sown through the ordinary Grain Utilization
//! Sow, and harvesse run when the round's last worker action ends them with the
//! feeding plan the owner submits. No test injects a played card, a planted
//! card field, or a pre-built pending decision.
//!
//! Covered:
//! * the card is a standard grain/vegetable card field;
//! * a partial harvest (goods still on the card) never re-sows, even when the
//!   owner accepted the option;
//! * removing the LAST grain lets the owner sow a vegetable stack of 2 from
//!   personal supply (paying 1 vegetable);
//! * removing the LAST vegetable lets the owner sow a grain stack of 3 from
//!   personal supply (paying 1 grain);
//! * declining the option leaves the card field empty;
//! * immediate field phases (E025 Bumper Crop / C072 Harvest Festival Planning)
//!   outside regular harvest pause with an owner-decided optional re-sow,
//!   chain cleanly into C072's improvement action, and survive save/replay.

use agricola_re_ai::card_field::{CardFieldCrop, CardFieldPlanting, SowHarvestLike};
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{card_field_sow_cell, Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Crop, Observation, Space};
use agricola_re_ai::{Config, Game};

/// The owner's answer to the printed optional re-sow. `accept` answers yes on
/// every harvest that still holds a crop on the card, so a partial harvest is
/// also covered (the hook must ignore it).
struct RotationResow {
    accept: bool,
}

impl HarvestDetailPolicy for RotationResow {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        // Crops on the card field are safe here; keeping grain and vegetables
        // last stops the family from eating the seed for the next sow.
        let priorities = vec![
            FeedSource::StoredFood,
            FeedSource::Joinery,
            FeedSource::Pottery,
            FeedSource::Basketry,
            FeedSource::Sheep,
            FeedSource::Boar,
            FeedSource::Cattle,
            FeedSource::Vegetables,
            FeedSource::Grain,
        ];
        FeedingPlan {
            priorities,
            e070_resow: self.accept && obs.player_id == 0,
            ..FeedingPlan::default()
        }
    }
}

fn scenario_card_set() -> CardSet {
    let actual = card_set_for_game(2, true)
        .definition("E070")
        .expect("E070 joins the distribution pool")
        .clone();
    let mut definitions = vec![actual];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for seat in 0..2 {
            for index in 0..7 {
                definitions.push(CardDefinition {
                    id: format!("E070_SCENARIO_{kind:?}_{seat}_{index}"),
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
                        format!("E070_SCENARIO_Occupation_{seat}_{index}"),
                        if seat == 0 && index == 0 {
                            "E070".to_owned()
                        } else {
                            format!("E070_SCENARIO_MinorImprovement_{seat}_{index}")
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
            seed: 70,
            additional_action_space_enabled: false,
        },
        scenario_card_set(),
        scenario_hands(),
        0,
    )
    .expect("the E070 scenario starts")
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
        .find(|field| field.spec.card_id == "E070")
        .and_then(|field| field.slots.first().copied().flatten())
}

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

fn rotation_action(
    game: &Game,
    legal: &[Space],
    occupations_played: &mut usize,
    sown: &mut bool,
) -> Action {
    let owner = &game.public.players[0];
    let played = owner.played_cards.iter().any(|id| id == "E070");
    if !played && occupation_count(game, 0) < 1 && legal.contains(&Space::Lessons) {
        let card_id = format!("E070_SCENARIO_Occupation_0_{occupations_played}");
        *occupations_played += 1;
        return Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id },
        };
    }
    if !played && legal.contains(&Space::MeetingPlace) {
        return Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E070".to_owned(),
            },
        };
    }
    if !*sown && card_field_planting(game).is_none() {
        if owner.supply.grain == 0 && legal.contains(&Space::GrainSeeds) {
            return Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            };
        }
        if owner.supply.grain > 0 && legal.contains(&Space::GrainUtilization) {
            *sown = true;
            return Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: card_field_sow_cell(0, 0),
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            };
        }
    }
    // Acquire 1 vegetable through the real Vegetable Seeds space before the
    // last grain leaves E070 so the owner can pay the personal-supply seed cost
    // of the opposite-crop re-sow (docs/rule-decisions.md #728).
    if *sown
        && owner.supply.vegetable == 0
        && card_field_planting(game).is_some_and(|p| p.crop == CardFieldCrop::Grain)
        && legal.contains(&Space::VegetableSeeds)
    {
        return Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        };
    }
    filler(legal)
}

/// Play the real action loop (P1 only takes filler spaces) until `last_round`
/// has finished or, with `stop_after_sow_harvest`, until the first harvest
/// after the card field was sown has resolved (its stack shrank by one).
/// Returns the game and the round in which the card field was sown.
fn drive(
    mut game: Game,
    policy: &RotationResow,
    last_round: u8,
    stop_after_sow_harvest: bool,
    mut sown: bool,
) -> (Game, Option<u8>) {
    // A card field receives the grain stack of 3 when it is sown.
    const SOWN_STACK: u8 = 3;
    let mut occupations_played = 0usize;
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
            rotation_action(&game, &legal, &mut occupations_played, &mut sown)
        } else {
            filler(&legal)
        };
        game.apply_with_harvest_policy(action, policy)
            .expect("the real action resolves");
    }
    (game, sown_round)
}

fn run(policy: &RotationResow, last_round: u8, stop_after_sow_harvest: bool) -> (Game, Option<u8>) {
    drive(
        scenario_game(),
        policy,
        last_round,
        stop_after_sow_harvest,
        false,
    )
}

/// The printed card is a standard field: it takes grain and vegetables with
/// the standard stack sizes, and the printed 職業1 prerequisite is enforced.
#[test]
fn e070_is_a_standard_grain_and_vegetable_card_field() {
    let mut game = scenario_game();
    let error = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E070".to_owned(),
            },
        })
        .expect_err("E070 needs one played occupation");
    assert!(
        error.to_lowercase().contains("prerequisite"),
        "unexpected play error: {error}"
    );

    let policy = RotationResow { accept: false };
    let (game, sown_round) = run(&policy, 4, false);
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "E070"));
    let field = &owner.card_fields[0];
    assert_eq!(field.spec.card_id, "E070");
    assert_eq!(
        field.spec.allowed_crops,
        vec![CardFieldCrop::Grain, CardFieldCrop::Vegetable]
    );
    assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::StandardCrop);
    assert_eq!(field.spec.counts_as_fields, 1);
    assert_eq!(field.spec.plants_as_fields, 1);
    assert!(
        sown_round.is_some(),
        "the card field was sown by the real Sow"
    );
    let planting = card_field_planting(&game).expect("the card field is planted");
    assert_eq!(planting.crop, CardFieldCrop::Grain);
    assert_eq!(
        planting.remaining, 2,
        "grain sown by the ordinary Sow places 3, and the round 4 harvest took one"
    );
}

/// A partial harvest never re-sows, even though the owner accepted.
#[test]
fn e070_partial_harvest_never_resows() {
    let policy = RotationResow { accept: true };
    let (game, sown_round) = run(&policy, 12, true);
    assert!(
        sown_round.is_some(),
        "the card field was sown by the real Sow"
    );
    let planting = card_field_planting(&game).expect("grain stays on the card");
    assert_eq!(planting.crop, CardFieldCrop::Grain);
    assert_eq!(
        planting.remaining, 2,
        "a partial harvest leaves the remaining grain and re-sows nothing"
    );
    assert_eq!(
        game.public.players[0].farm_fields(),
        0,
        "輪作畑 never plows"
    );
}

/// Removing the last grain re-sows a vegetable stack, and removing the last
/// vegetable later re-sows a grain stack: both directions in one real game.
#[test]
fn e070_last_crop_removal_resows_the_opposite_crop() {
    let policy = RotationResow { accept: true };
    let (game, sown_round) = run(&policy, 9, false);
    assert!(
        sown_round.is_some(),
        "the card field was sown by the real Sow"
    );
    // Grain sowed before round 4 is eaten down by the harvests of rounds 4, 7
    // and 9; the last removal at round 9 sows 1 vegetable from the owner's
    // personal supply (acquired at Vegetable Seeds), placing a stack of 2.
    let planting = card_field_planting(&game).expect("the last grain re-sowed a vegetable");
    assert_eq!(
        planting.crop,
        CardFieldCrop::Vegetable,
        "the opposite crop of grain is the vegetable"
    );
    assert_eq!(
        planting.remaining, 2,
        "the normal vegetable re-sow places the vegetable stack of 2"
    );
    assert_eq!(
        game.public.players[0].supply.vegetable, 0,
        "the 1 vegetable taken from Vegetable Seeds was spent to sow on E070"
    );
    assert!(
        game.public.players[0].supply.grain >= 1,
        "harvested grain remains in personal supply for the reverse rotation"
    );

    // The harvested vegetables are then eaten down, and the LAST vegetable
    // removal re-sows grain again in the same game.
    let (game, _) = drive(game, &policy, 14, false, true);
    let planting = card_field_planting(&game).expect("the last vegetable re-sowed grain");
    assert_eq!(planting.crop, CardFieldCrop::Grain);
    assert_eq!(
        planting.remaining, 2,
        "the round 14 harvest already took one of the three re-sowed grain"
    );
}

/// Declining leaves the card field empty after the last crop is removed.
#[test]
fn e070_declined_resow_leaves_the_card_field_empty() {
    let policy = RotationResow { accept: false };
    let (game, sown_round) = run(&policy, 12, false);
    assert!(sown_round.is_some());
    assert!(
        card_field_planting(&game).is_none(),
        "the card field stays empty when the owner declines"
    );
}

/// Build a real game whose seat 0 hand holds E070 plus an immediate
/// field-phase trigger card (`E025` 豊作 or `C072` 収穫祭計画) and dummy
/// occupations/minors so every card is played through genuine work actions.
fn immediate_field_phase_game(trigger_card: &str, seed: u64) -> Game {
    let pool = card_set_for_game(2, true);
    let e070 = pool.definition("E070").expect("E070 in pool").clone();
    let trigger = pool
        .definition(trigger_card)
        .expect("trigger card in pool")
        .clone();
    let mut definitions = vec![e070, trigger];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for seat in 0..2 {
            for index in 0..7 {
                definitions.push(CardDefinition {
                    id: format!("E070_IMM_{trigger_card}_{kind:?}_{seat}_{index}"),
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
                    [
                        format!("E070_IMM_{trigger_card}_Occupation_{seat}_{index}"),
                        if seat == 0 && index == 0 {
                            "E070".to_owned()
                        } else if seat == 0 && index == 1 {
                            trigger_card.to_owned()
                        } else {
                            format!("E070_IMM_{trigger_card}_MinorImprovement_{seat}_{index}")
                        },
                    ]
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
    .expect("immediate field-phase scenario starts")
}

/// Advance a real game until seat 0 has played E070, sown grain on E070 down to
/// remaining=1 (after rounds 4 and 7), holds >= 1 vegetable in personal supply,
/// and satisfies the trigger card's prerequisites (E025 needs 2 grain fields;
/// C072 needs 2 played occupations and 1 food) on seat 0's work turn in a
/// non-harvest round (round 8).
fn prepare_immediate_e070_turn(trigger_card: &str, seed: u64) -> Game {
    use agricola_re_ai::model::{Tile, HARVEST_ROUNDS};

    let mut game = immediate_field_phase_game(trigger_card, seed);
    let policy = RotationResow { accept: false };
    let mut occ = 0usize;
    let mut sown_e070 = false;
    let mut plowed = 0usize;
    let plow_cells = [10usize, 11usize];

    while !game.public.finished && game.public.round <= 13 {
        let legal = game.legal_spaces();
        if game.public.active_player == 0 {
            let owner = &game.public.players[0];
            let e070_played = owner.played_cards.iter().any(|id| id == "E070");
            let e070_rem = card_field_planting(&game).map(|p| p.remaining);
            let grain_fields_ok = if trigger_card == "E025" {
                let farm_grain = owner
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
                let card_grain = usize::from(
                    card_field_planting(&game)
                        .is_some_and(|p| p.crop == CardFieldCrop::Grain && p.remaining > 0),
                );
                farm_grain + card_grain >= 2
            } else {
                true
            };
            let occs_ok = occupation_count(&game, 0) >= 2;
            let food_ok = trigger_card != "C072" || owner.supply.food >= 1;
            let non_harvest_round = !HARVEST_ROUNDS.contains(&game.public.round);
            let ready = non_harvest_round
                && e070_played
                && e070_rem == Some(1)
                && owner.supply.vegetable >= 1
                && grain_fields_ok
                && occs_ok
                && food_ok
                && legal.contains(&Space::MeetingPlace);
            if ready {
                return game;
            }
            // Sow E070 in stage 2 (round >= 5) so harvests at rounds 7 and 9
            // leave E070 at remaining=1 in round 10, after VegetableSeeds
            // (stage 3, rounds 8-9) has opened.
            let grain_needed = if trigger_card == "E025" { 2 } else { 1 };
            let harvest_soon = HARVEST_ROUNDS.contains(&game.public.round) && owner.supply.food < 4;
            let action = if harvest_soon && legal.contains(&Space::Fishing) {
                Action {
                    space: Space::Fishing,
                    detail: Detail::None,
                }
            } else if harvest_soon && legal.contains(&Space::DayLaborer) {
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                }
            } else if occupation_count(&game, 0) < 2 && legal.contains(&Space::Lessons) {
                let id = format!("E070_IMM_{trigger_card}_Occupation_0_{occ}");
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
            } else if trigger_card == "E025" && plowed < 1 && legal.contains(&Space::Farmland) {
                let cell = plow_cells[plowed];
                plowed += 1;
                Action {
                    space: Space::Farmland,
                    detail: Detail::Plow { cell },
                }
            } else if !sown_e070
                && e070_played
                && owner.supply.grain < grain_needed
                && legal.contains(&Space::GrainSeeds)
            {
                Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                }
            } else if !sown_e070
                && game.public.round >= 5
                && e070_played
                && owner.supply.grain >= grain_needed
                && (trigger_card != "E025" || plowed >= 1)
                && legal.contains(&Space::GrainUtilization)
            {
                sown_e070 = true;
                let mut plantings = vec![Plant {
                    cell: card_field_sow_cell(0, 0),
                    crop: Crop::Grain,
                    extra: false,
                }];
                if trigger_card == "E025" {
                    plantings.push(Plant {
                        cell: plow_cells[0],
                        crop: Crop::Grain,
                        extra: false,
                    });
                }
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow { plantings, bake: 0 },
                }
            } else if sown_e070
                && owner.supply.vegetable == 0
                && legal.contains(&Space::VegetableSeeds)
            {
                Action {
                    space: Space::VegetableSeeds,
                    detail: Detail::None,
                }
            } else {
                filler(&legal)
            };
            game.apply_with_harvest_policy(action, &policy)
                .expect("setup action succeeds");
        } else {
            game.apply_with_harvest_policy(filler(&legal), &policy)
                .expect("p1 filler succeeds");
        }
    }
    panic!("failed to reach non-harvest immediate field-phase turn for {trigger_card}");
}

/// Real game-path regression for the non-harvest / immediate field-phase
/// trigger (PR #4316 P1): playing E025 豊作 in a non-harvest work turn removes
/// the last grain from E070 and pauses with an optional owner-decided re-sow
/// (`e070_immediate_resow`). Accepting spends 1 vegetable from personal supply
/// and places 2 vegetables on E070; declining keeps the card empty and supply
/// intact; save/reload/replay matches byte-for-byte state.
#[test]
fn e070_immediate_field_phase_e025_offers_accept_decline_and_replays() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    let mut game = prepare_immediate_e070_turn("E025", 7281);
    let veg_before = game.public.players[0].supply.vegetable;
    assert!(veg_before >= 1);

    let play_e025 = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E025".to_owned(),
        },
    };
    let step = game
        .apply_with_decisions(play_e025)
        .expect("playing E025 runs immediate field phase");
    let Transition::Paused(pending) = step else {
        panic!("playing E025 when E070 empties must pause for owner re-sow choice: {step:?}");
    };
    assert_eq!(pending.player, 0);
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        panic!("expected Custom pending for E070, got {:?}", pending.kind);
    };
    assert_eq!(source_card, "E070");
    assert_eq!(payload["type"], "e070_immediate_resow");
    assert_eq!(payload["opposite"], "vegetable");
    // The immediate field phase already removed the last grain and credited it.
    assert!(card_field_planting(&game).is_none());

    // Branch 1: decline leaves E070 empty and keeps personal-supply vegetables.
    let mut declined = game.clone();
    let res = declined
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "resow": false }),
        })
        .expect("declining E070 immediate re-sow resolves");
    assert!(matches!(res, Transition::Completed));
    assert!(card_field_planting(&declined).is_none());
    assert_eq!(declined.public.players[0].supply.vegetable, veg_before);

    // Branch 2: accept spends 1 vegetable from personal supply and sows 2 on E070.
    let mut accepted = game.clone();
    let res = accepted
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "resow": true }),
        })
        .expect("accepting E070 immediate re-sow resolves");
    assert!(matches!(res, Transition::Completed));
    let planting = card_field_planting(&accepted).expect("E070 re-sowed vegetables");
    assert_eq!(planting.crop, CardFieldCrop::Vegetable);
    assert_eq!(planting.remaining, 2);
    assert_eq!(accepted.public.players[0].supply.vegetable, veg_before - 1);

    // Save -> reload -> replay integrity check.
    let saved = accepted
        .save_json()
        .expect("save accepted E070 immediate re-sow");
    let restored = Game::load_json(&saved).expect("reload and replay accepted E070 state");
    assert_eq!(restored.public, accepted.public);
    assert_eq!(restored.state_hash(), accepted.state_hash());
}

/// Playing C072 収穫祭計画 when E070 loses its last crop pauses for E070 first
/// and then chains cleanly into C072's mandatory Major-or-Minor improvement
/// action, with full save/replay equivalence.
#[test]
fn e070_immediate_field_phase_c072_chains_into_improvement_action_and_replays() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    let mut game = prepare_immediate_e070_turn("C072", 7282);
    let veg_before = game.public.players[0].supply.vegetable;

    let step = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".to_owned(),
            },
        })
        .expect("playing C072 runs immediate field phase");
    let Transition::Paused(first) = step else {
        panic!("expected E070 pause before C072 improvement grant: {step:?}");
    };
    assert!(matches!(
        &first.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "E070" && payload["type"] == "e070_immediate_resow"
    ));

    let second = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "resow": true }),
        })
        .expect("resolving E070 chains into C072 improvement action");
    let Transition::Paused(c072_pending) = second else {
        panic!("expected C072 MajorOrMinorImprovementAction after E070: {second:?}");
    };
    assert!(matches!(
        &c072_pending.kind,
        PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "C072"
    ));

    let done = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(0),
        })
        .expect("resolving chained C072 improvement action completes");
    assert!(matches!(done, Transition::Completed));
    let planting = card_field_planting(&game).expect("E070 holds re-sown vegetables");
    assert_eq!(planting.crop, CardFieldCrop::Vegetable);
    assert_eq!(planting.remaining, 2);
    assert_eq!(game.public.players[0].supply.vegetable, veg_before - 1);

    let saved = game.save_json().expect("save chained E070->C072 game");
    let restored = Game::load_json(&saved).expect("reload and replay chained E070->C072");
    assert_eq!(restored.public, game.public);
    assert_eq!(restored.state_hash(), game.state_hash());
}

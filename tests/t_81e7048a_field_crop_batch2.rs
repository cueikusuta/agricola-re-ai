//! Integration tests for the field-crop batch-2 cards (Kanban task
//! `t_81e7048a`): A113 異端教師 (Heretic Teacher), B165 獲物調達人 (Game
//! Provider), C018 回転鋤 (Roll-Over Plow), C069 区画整理 (Land
//! Consolidation), and C072 収穫祭計画 (Harvest Festival Plan).
//!
//! The shared operation kernels live in `src/field_crop_batch2_ops.rs`
//! (unit-tested there); these tests exercise the engine wiring:
//! - A113 through the Lessons-space after-worker dispatch and the
//!   under-crop promotion inside the harvest field phase,
//! - B165 through the plan-driven before-harvest grain discard
//!   (`FeedingPlan::b165_grain_fields`),
//! - C018/C069 through the anytime free-action gate (`apply_free`),
//! - C072 through the play-time immediate field phase and the granted
//!   Major-or-Minor Improvement action
//!   (`PendingKind::MajorOrMinorImprovementAction`).
//!
//! Specs: data/bga-card-specs/{A113,B165,C018,C069,C072}.json.

use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_band_c_cards, verified_basic_card_set,
    CardKind,
};
use agricola_re_ai::engine::{Action, AnytimePayload, Detail, FreeAction};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Improvement, Observation, Space, Tile};
use agricola_re_ai::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};
use std::collections::BTreeSet;

/// Two-player game whose card set additionally carries `target_ids`, dealt
/// into seat 0's hand (occupations fill indices 0..=6, minors 7..=13; each
/// target replaces the first slot of its kind).
fn setup_game(target_ids: &[&str]) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    for def in verified_band_a_cards()
        .into_iter()
        .chain(verified_band_c_cards())
    {
        if target_ids.contains(&def.id.as_str()) {
            set.definitions.push(def);
        }
    }
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !target_ids.contains(&c.id.as_str()));
        for hand in &mut hands {
            for _ in 0..7 {
                if let Some(c) = cards.next() {
                    hand.push(c.id.clone());
                }
            }
        }
    }
    let mut occ_idx = 0usize;
    let mut minor_idx = 7usize;
    for &id in target_ids {
        let kind = set.definition(id).unwrap().kind;
        if kind == CardKind::Occupation {
            hands[0][occ_idx] = id.to_owned();
            occ_idx += 1;
        } else {
            hands[0][minor_idx] = id.to_owned();
            minor_idx += 1;
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

/// A113 異端教師 (Heretic Teacher): whenever the owner uses a Lesson space,
/// each grain field with a standing stack of 3+ gains 1 vegetable BENEATH
/// the grain (one per field); once the top grain is fully harvested, the
/// under-crop vegetables are promoted onto the field.
#[test]
fn a113_places_under_crop_vegetable_on_lesson_and_promotes_on_harvest() {
    let mut game = setup_game(&["A113"]);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };

    // Playing A113 itself uses Lessons, which triggers A113 after play on
    // the eligible >= 3 grain field (cell 1 gets an under-crop vegetable,
    // cell 2 with a stack of 2 does not).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A113".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].under_crop_overlay.get(1), 1);
    assert_eq!(game.public.players[0].under_crop_overlay.get(2), 0);

    // Harvest cell 1 down through the top grain: after the 3rd grain is
    // harvested, the under-crop vegetable promotes to the top of field 1.
    for _ in 0..2 {
        let p = &mut game.public.players[0];
        let res = p
            .under_crop_overlay
            .harvest_one_with_promotion(&mut p.farm, &mut p.supply, 1)
            .unwrap();
        assert_eq!(res, Some((Crop::Grain, false)));
    }
    let res3 = {
        let p = &mut game.public.players[0];
        p.under_crop_overlay
            .harvest_one_with_promotion(&mut p.farm, &mut p.supply, 1)
            .unwrap()
    };
    assert_eq!(res3, Some((Crop::Grain, true)));
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );
}

/// B165 獲物調達人 (Game Provider): immediately before each harvest, the
/// owner may discard 1 grain each from 1, 3, or 4 distinct standing grain
/// fields to gain 1, 2, or 3 wild boars. Driven plan-side via
/// `FeedingPlan::b165_grain_fields`. Requires 4 players
/// (spec `MinimumPlayers(4)`); the fixture follows
/// tests/b165_game_catcher.rs: seat 0 owns B165 and holds four unfenced
/// stables so the gained boars are placed cleanly.
#[test]
fn b165_exchanges_grain_fields_for_boars_before_harvest() {
    let config = Config {
        players: 4,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, card_set_for_game(4, true)).unwrap();
    while game.public.round < 4 {
        game.start_round().unwrap();
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    for p in &mut game.public.players {
        p.supply.food = 10;
    }
    for cell in &mut game.public.players[0].farm[11..=14] {
        cell.stable = true;
    }
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B165");
    }
    game.cards.undealt.retain(|id| id != "B165");
    game.public.players[0].played_cards.push("B165".into());
    for &(cell, remaining) in &[(1usize, 2u8), (2, 2), (3, 1)] {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining,
        };
    }

    struct B165Policy;
    impl HarvestDetailPolicy for B165Policy {
        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
            let mut plan = FeedingPlan::default();
            if obs.player_id == 0 {
                plan.b165_grain_fields = vec![1, 2, 3];
            }
            plan
        }
    }

    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &B165Policy,
    )
    .unwrap();

    let p0 = &game.public.players[0];
    // 1 grain discarded from each of the 3 fields before the field phase,
    // then the field phase yields the standing grain: 2 grain in supply,
    // all three fields empty.
    assert_eq!(p0.supply.grain, 2);
    for cell in [1, 2, 3] {
        assert_eq!(
            p0.farm[cell].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
    }
    // 3 discarded fields gain 2 boars before the harvest, which then form a
    // breeding pair and breed a 3rd boar in the same harvest.
    assert_eq!(p0.animal_count(Animal::Boar), 3);
}

/// C018 回転鋤 (Roll-Over Plow) and C069 区画整理 (Land Consolidation):
/// printed "anytime" free actions, offered and executed through the
/// owner's own-turn window via `apply_free`.
#[test]
fn c018_and_c069_anytime_field_actions() {
    let mut set = verified_basic_card_set(2).unwrap();
    for def in verified_band_c_cards() {
        if def.id == "C018" || def.id == "C069" {
            set.definitions.push(def);
        }
    }
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    // Both minors join the played area directly; their printed anytime
    // actions run in the owner's own-turn window.
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "C018" && id != "C069");
    }
    game.cards.undealt.retain(|id| id != "C018" && id != "C069");
    {
        let p = &mut game.public.players[0];
        p.played_cards.push("C018".into());
        p.played_cards.push("C069".into());
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
    }
    game.public.active_player = 0;

    // C069: replace exactly 3 grain stacked on field 1 with 1 vegetable
    // in the same field.
    let c069 = FreeAction::CardAnytime {
        card_id: "C069".into(),
        effect_index: 0,
        payload: AnytimePayload::FieldGrainToVegetable { field: 1 },
    };
    assert!(game.legal_anytime_actions(0).contains(&c069));
    game.apply_free(0, c069).unwrap();
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );

    // C018: with 3 planted fields (1, 2, 3), discard the whole crop stack
    // of field 2 and plow the empty cell 4 (adjacent to field 3).
    let c018 = FreeAction::CardAnytime {
        card_id: "C018".into(),
        effect_index: 0,
        payload: AnytimePayload::FieldClearAndPlow {
            clear_field: 2,
            plow_cell: 4,
        },
    };
    assert!(game.legal_anytime_actions(0).contains(&c018));
    game.apply_free(0, c018).unwrap();
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
    assert_eq!(
        game.public.players[0].farm[4].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
}

/// C072 収穫祭計画 (Harvest Festival Plan): playing it at the Meeting Place
/// pays its 1 food, immediately runs the owner's field phase, then grants
/// a mandatory Major-or-Minor Improvement action with candidates computed
/// after the yield.
#[test]
fn c072_runs_field_harvest_and_grants_major_or_minor_improvement_action() {
    let mut game = setup_game(&["C072"]);
    // C072 requires two played occupations (MinimumOccupations(2)): move
    // the first two occupations of seat 0's hand into the played area.
    let occupations: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|c| c.kind == CardKind::Occupation)
        })
        .take(2)
        .cloned()
        .collect();
    assert_eq!(occupations.len(), 2, "seat 0 must hold occupations");
    game.cards.hands[0].retain(|id| !occupations.contains(id));
    game.public.players[0].played_cards.extend(occupations);
    {
        let p = &mut game.public.players[0];
        p.supply.food = 1; // C072's printed 1-food cost
        p.supply.clay = 2; // exactly Fireplace2's price
        p.supply.grain = 0;
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
    }

    let transition = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".into(),
            },
        })
        .unwrap();

    // The field phase already ran on play: 1 grain yielded, the printed
    // cost paid, the improvement not yet paid for.
    {
        let p = &game.public.players[0];
        assert_eq!(p.supply.grain, 1, "the field phase yields 1 grain");
        assert_eq!(p.supply.food, 0, "the printed 1-food cost is paid");
        assert_eq!(p.supply.clay, 2, "no improvement cost is paid yet");
    }
    let Transition::Paused(pending) = transition else {
        panic!("expected the granted Major-or-Minor Improvement action");
    };
    let (options, declinable) = match &pending.kind {
        PendingKind::MajorOrMinorImprovementAction {
            options,
            declinable,
            ..
        } => (options.clone(), *declinable),
        other => panic!("unexpected pending kind: {other:?}"),
    };
    assert!(!declinable, "the printed grant is mandatory");
    let fp_idx = options
        .iter()
        .position(|option| {
            matches!(
                option,
                MajorOrMinorOption::Major { improvement_id, .. }
                    if improvement_id == &Improvement::Fireplace2.id().to_string()
            )
        })
        .expect("Fireplace2 (2 clay, exactly affordable) must be offered");

    // A mandatory grant with candidates cannot be declined.
    assert!(
        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: None
        })
        .is_err(),
        "a mandatory grant with candidates cannot be declined"
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(fp_idx),
        })
        .unwrap();
    assert_eq!(transition, Transition::Completed);
    let p = &game.public.players[0];
    assert!(p.improvements.contains(&Improvement::Fireplace2));
    assert_eq!(p.supply.clay, 0, "Fireplace2 pays exactly its 2 clay");
}

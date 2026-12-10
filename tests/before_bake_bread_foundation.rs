//! Integration tests for the `before_bake_bread` foundation and its initial
//! cards:
//! - B067 手押し台車 (Hand Truck): before each Bake Bread action, gain 1 grain
//!   for each of your family members currently occupying an accumulation space.
//! - D066 陶磁器 (Potter Ceramics): before each Bake Bread action, you may
//!   exchange 1 clay for 1 grain.

use agricola_re_ai::cards::{
    verified_band_b_cards, verified_band_d_cards, verified_basic_card_set, CardEffect, CardKind,
    CardSet,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Animal, Config, Crop, Game, Good, Improvement, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn card_set_with_band_b_and_d() -> CardSet {
    let mut definitions = verified_basic_card_set(2)
        .expect("base 2p card set")
        .definitions;
    for def in verified_band_b_cards()
        .into_iter()
        .chain(verified_band_d_cards())
        .filter(|d| matches!(d.id.as_str(), "B067" | "D066"))
    {
        if !definitions.iter().any(|d| d.id == def.id) {
            definitions.push(def);
        }
    }
    CardSet { definitions }
}

fn setup_game_with_cards(cards_p0: &[&str], family_p0: u8) -> Game {
    let set = card_set_with_band_b_and_d();
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
    let mut used = std::collections::BTreeSet::new();
    for cid in cards_p0 {
        hands[0].push((*cid).to_owned());
        used.insert((*cid).to_owned());
    }
    for hand in &mut hands {
        let mut occ = hand
            .iter()
            .filter(|id| {
                set.definition(id)
                    .is_some_and(|d| d.kind == CardKind::Occupation)
            })
            .count();
        let mut min = hand.len() - occ;
        for def in &set.definitions {
            if used.contains(&def.id) {
                continue;
            }
            match def.kind {
                CardKind::Occupation if occ < 7 => {
                    hand.push(def.id.clone());
                    used.insert(def.id.clone());
                    occ += 1;
                }
                CardKind::MinorImprovement if min < 7 => {
                    hand.push(def.id.clone());
                    used.insert(def.id.clone());
                    min += 1;
                }
                _ => {}
            }
        }
    }
    let mut g = Game::with_cards_and_hands(
        Config {
            players: 2,
            ..Config::default()
        },
        set,
        hands,
    )
    .expect("game with cards and hands");
    g.public.players[0].family = family_p0;
    g.public.work_quota[0] = family_p0;
    g.public
        .improvement_market
        .retain(|i| *i != Improvement::Fireplace2);
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    for cid in cards_p0 {
        g.cards.hands[0].retain(|c| c != cid);
        g.public.players[0].played_cards.push((*cid).to_owned());
    }
    // Advance to round 4 so all Stage-1 round cards (GrainUtilization,
    // SheepMarket, Fencing, MajorImprovement) are legally revealed.
    while g.public.round < 5 {
        g.start_round().expect("advance round");
    }
    g.public.players[0].family = family_p0;
    g.public.work_quota[0] = family_p0;
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);
    g
}

fn apply_work(g: &mut Game, space: Space, detail: Detail) -> Transition {
    g.apply_with_plans(Action { space, detail }, None, None, &SimpleHarvestDetails)
        .expect("work action should succeed")
}

#[test]
fn target_cards_are_registered_with_printed_definitions() {
    let set = card_set_with_band_b_and_d();

    let b067 = set.definition("B067").expect("B067 must be registered");
    assert_eq!(b067.kind, CardKind::MinorImprovement);
    assert_eq!(b067.cost, vec![(Good::Wood, 1)]);
    assert_eq!(b067.points, 0);
    assert_eq!(
        b067.effects,
        vec![CardEffect::BeforeBakeGainPerAccumulationWorker {
            good: Good::Grain,
            amount: 1,
        }]
    );

    let d066 = set.definition("D066").expect("D066 must be registered");
    assert_eq!(d066.kind, CardKind::MinorImprovement);
    assert!(d066.cost.is_empty());
    assert_eq!(d066.points, 0);
    assert_eq!(
        d066.effects,
        vec![CardEffect::BeforeBakeOptionalExchange {
            pay_good: Good::Clay,
            pay_amount: 1,
            gain_good: Good::Grain,
            gain_amount: 1,
        }]
    );
}

#[test]
fn b067_gains_grain_per_worker_on_accumulation_space_before_bake() {
    // Player 0 has 3 family members and B067; places 2 workers on accumulation
    // spaces (Forest + ClayPit), then bakes 1 grain starting from 0 grain.
    let mut g = setup_game_with_cards(&["B067"], 3);
    g.public.players[0].supply.grain = 0;

    // P0 worker 1 -> Forest (accumulation space)
    assert_eq!(
        apply_work(&mut g, Space::Forest, Detail::None),
        Transition::Completed
    );
    // P1 worker 1 -> DayLaborer
    assert_eq!(
        apply_work(&mut g, Space::DayLaborer, Detail::None),
        Transition::Completed
    );
    // P0 worker 2 -> ClayPit (accumulation space)
    assert_eq!(
        apply_work(&mut g, Space::ClayPit, Detail::None),
        Transition::Completed
    );
    // P1 worker 2 -> GrainSeeds
    assert_eq!(
        apply_work(&mut g, Space::GrainSeeds, Detail::None),
        Transition::Completed
    );

    assert_eq!(g.count_player_workers_on_accumulation_spaces(0), 2);
    // GrainUtilization must be legal even with 0 grain because B067 supplies grain before baking.
    assert!(
        g.legal_spaces().contains(&Space::GrainUtilization),
        "B067 should unlock GrainUtilization when player has a baking improvement and >=1 worker on accumulation spaces"
    );

    let food_before = g.public.players[0].supply.food;
    assert_eq!(
        apply_work(
            &mut g,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        ),
        Transition::Completed
    );
    // Gained +2 grain before baking, spent 1 grain to bake -> 1 grain left, +2 food (Fireplace2).
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
}

#[test]
fn b067_counts_animal_accumulation_and_ignores_non_accumulation_and_meeting_place() {
    let mut g = setup_game_with_cards(&["B067"], 4);
    g.public.players[0].supply.grain = 0;

    // P0 worker 1 -> SheepMarket (animal accumulation space: counts!)
    assert_eq!(
        apply_work(
            &mut g,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
            }),
        ),
        Transition::Completed
    );
    // P1 worker 1 -> Forest
    assert_eq!(
        apply_work(&mut g, Space::Forest, Detail::None),
        Transition::Completed
    );
    // P0 worker 2 -> DayLaborer (non-accumulation: does NOT count)
    assert_eq!(
        apply_work(&mut g, Space::DayLaborer, Detail::None),
        Transition::Completed
    );
    // P1 worker 2 -> ClayPit
    assert_eq!(
        apply_work(&mut g, Space::ClayPit, Detail::None),
        Transition::Completed
    );
    // P0 worker 3 -> MeetingPlace (in card mode, non-accumulation: does NOT count)
    assert_eq!(
        apply_work(&mut g, Space::MeetingPlace, Detail::None),
        Transition::Completed
    );

    assert_eq!(g.count_player_workers_on_accumulation_spaces(0), 1);
    let food_before = g.public.players[0].supply.food;
    assert_eq!(
        apply_work(
            &mut g,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        ),
        Transition::Completed
    );
    // Only 1 worker on accumulation space -> +1 grain, -1 baked = 0 grain left, +2 food.
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
}

#[test]
fn b067_gains_zero_when_no_workers_on_accumulation_spaces() {
    let mut g = setup_game_with_cards(&["B067"], 2);
    g.public.players[0].supply.grain = 1;

    // P0 worker 1 -> DayLaborer (non-accumulation)
    assert_eq!(
        apply_work(&mut g, Space::DayLaborer, Detail::None),
        Transition::Completed
    );
    // P1 worker 1 -> Forest (opponent's worker on accumulation does NOT count for P0)
    assert_eq!(
        apply_work(&mut g, Space::Forest, Detail::None),
        Transition::Completed
    );

    assert_eq!(g.count_player_workers_on_accumulation_spaces(0), 0);
    let food_before = g.public.players[0].supply.food;
    assert_eq!(
        apply_work(
            &mut g,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        ),
        Transition::Completed
    );
    // 1 initial grain + 0 B067 grain - 1 baked = 0 grain.
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
}

#[test]
fn b067_does_not_fire_on_sow_without_bake() {
    let mut g = setup_game_with_cards(&["B067"], 3);
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].supply.grain = 1;

    // P0 places 2 workers on accumulation spaces.
    assert_eq!(
        apply_work(&mut g, Space::Forest, Detail::None),
        Transition::Completed
    );
    assert_eq!(
        apply_work(&mut g, Space::DayLaborer, Detail::None),
        Transition::Completed
    );
    assert_eq!(
        apply_work(&mut g, Space::ClayPit, Detail::None),
        Transition::Completed
    );
    assert_eq!(
        apply_work(&mut g, Space::GrainSeeds, Detail::None),
        Transition::Completed
    );

    // P0 sows ONLY (bake: 0) on GrainUtilization -> B067 must NOT fire.
    assert_eq!(
        apply_work(
            &mut g,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain
                }],
                bake: 0,
            },
        ),
        Transition::Completed
    );
    assert_eq!(g.public.players[0].supply.grain, 0);
}

#[test]
fn d066_optional_exchange_accept_unlocks_and_completes_bake() {
    let mut g = setup_game_with_cards(&["D066"], 2);
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.grain = 0;

    // D066 with 1 clay + baking improvement unlocks GrainUtilization even with 0 grain.
    assert!(g.legal_spaces().contains(&Space::GrainUtilization));

    let food_before = g.public.players[0].supply.food;
    let tr = apply_work(
        &mut g,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    );
    let Transition::Paused(dec) = tr else {
        panic!("expected D066 pause before bake, got {tr:?}");
    };
    assert_eq!(dec.player, 0);
    assert_eq!(
        dec.kind,
        PendingKind::BeforeWorkerExchange {
            source_card: "D066".to_owned(),
            pay_good: Good::Clay,
            pay_amount: 1,
            gain_good: Good::Grain,
            gain_amount: 1,
            auto_take: true,
        }
    );

    let res = g
        .resolve_pending_and_resume_with_policy(
            PendingResolution::BeforeWorkerExchange { take: true },
            &SimpleHarvestDetails,
        )
        .expect("accepting D066 exchange should complete bake");
    assert_eq!(res, Transition::Completed);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
}

#[test]
fn d066_optional_exchange_decline_keeps_clay_and_still_bakes_existing_grain() {
    let mut g = setup_game_with_cards(&["D066"], 2);
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.grain = 1;

    let food_before = g.public.players[0].supply.food;
    let tr = apply_work(
        &mut g,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    );
    let Transition::Paused(dec) = tr else {
        panic!("expected D066 pause before bake, got {tr:?}");
    };
    assert_eq!(
        dec.kind,
        PendingKind::BeforeWorkerExchange {
            source_card: "D066".to_owned(),
            pay_good: Good::Clay,
            pay_amount: 1,
            gain_good: Good::Grain,
            gain_amount: 1,
            auto_take: false,
        }
    );

    let res = g
        .resolve_pending_and_resume_with_policy(
            PendingResolution::BeforeWorkerExchange { take: false },
            &SimpleHarvestDetails,
        )
        .expect("declining D066 exchange should still bake existing grain");
    assert_eq!(res, Transition::Completed);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, food_before + 2);
}

#[test]
fn d066_does_not_trigger_on_non_bake_actions() {
    let mut g = setup_game_with_cards(&["D066"], 2);
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.grain = 1;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };

    // Non-bake action (Forest) completes immediately without pausing.
    assert_eq!(
        apply_work(&mut g, Space::Forest, Detail::None),
        Transition::Completed
    );
    assert_eq!(g.public.players[0].supply.clay, 1);

    // P1 moves
    assert_eq!(
        apply_work(&mut g, Space::DayLaborer, Detail::None),
        Transition::Completed
    );

    // Sow-only action (bake: 0) completes immediately without pausing.
    assert_eq!(
        apply_work(
            &mut g,
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain
                }],
                bake: 0,
            },
        ),
        Transition::Completed
    );
    assert_eq!(g.public.players[0].supply.clay, 1);
}

#[test]
fn b067_and_d066_combine_on_same_bake_action() {
    let mut g = setup_game_with_cards(&["B067", "D066"], 3);
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.grain = 0;

    // P0 places 1 worker on Forest (accumulation space).
    assert_eq!(
        apply_work(&mut g, Space::Forest, Detail::None),
        Transition::Completed
    );
    assert_eq!(
        apply_work(&mut g, Space::DayLaborer, Detail::None),
        Transition::Completed
    );

    // P0 bakes 2 grain: 1 from D066 (clay -> grain) + 1 from B067 (1 worker on Forest).
    let food_before = g.public.players[0].supply.food;
    let tr = apply_work(
        &mut g,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: 2,
        },
    );
    let Transition::Paused(_) = tr else {
        panic!("expected D066 pause, got {tr:?}");
    };
    let res = g
        .resolve_pending_and_resume_with_policy(
            PendingResolution::BeforeWorkerExchange { take: true },
            &SimpleHarvestDetails,
        )
        .expect("combined B067 + D066 bake should succeed");
    assert_eq!(res, Transition::Completed);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, food_before + 4);
}

//! Scenario tests for C-deck cards C082, C092, C107, C113, and C138.
//!
//! - C082 よろず屋 (Hardware Store): minor improvement, cost wood 1 + clay 1, 1 VP, 2/3/4p.
//! - C092 秋の母 (Autumn Mother): occupation, 0 VP, 2/3/4p.
//! - C107 パン職人 (Baker): occupation, 0 VP, 2/3/4p.
//! - C113 冬場の管理人 (Winter Caretaker): occupation, 0 VP, 2/3/4p.
//! - C138 家畜餌やり (Animal Feeder): occupation, 0 VP, 3/4p only.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_c_day_laborer_and_harvest_cards, verified_basic_card_set,
    CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Crop, Game, Good, Improvement, Observation, Pasture, Space,
    Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, CardPool};
use agricola_re_ai::score::score;
use agricola_re_ai::validation::check_replay;
use serde_json::json;

struct Seat0FeedingPolicy {
    seat0: FeedingPlan,
}

impl HarvestDetailPolicy for Seat0FeedingPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == 0 {
            self.seat0.clone()
        } else {
            FeedingPlan::default()
        }
    }
}

fn seeded_hands(players: usize, occ_seed: &[&str], minor_seed: &[&str]) -> Vec<Vec<String>> {
    let set = card_set_for_game(players, true);
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && !occ_seed.contains(&c.id.as_str()))
        .map(|c| c.id.clone())
        .collect();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && !minor_seed.contains(&c.id.as_str()))
        .map(|c| c.id.clone())
        .collect();
    let mut occ_pool: Vec<String> = occ_seed.iter().map(|s| (*s).to_owned()).collect();
    occ_pool.append(&mut occs);
    let mut minor_pool: Vec<String> = minor_seed.iter().map(|s| (*s).to_owned()).collect();
    minor_pool.append(&mut minors);

    let mut hands = vec![Vec::new(); players];
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(occ_pool[seat * 7..(seat + 1) * 7].iter().cloned());
        hand.extend(minor_pool[seat * 7..(seat + 1) * 7].iter().cloned());
    }
    hands
}

fn seeded_game(players: usize, occ_seed: &[&str], minor_seed: &[&str]) -> Game {
    let set = card_set_for_game(players, true);
    let hands = seeded_hands(players, occ_seed, minor_seed);
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 101,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("seeded game builds")
}

fn grant_improvement(game: &mut Game, seat: usize, imp: Improvement) {
    game.public.improvement_market.retain(|&x| x != imp);
    game.public.players[seat].improvements.push(imp);
}

fn add_pasture(
    game: &mut Game,
    seat: usize,
    id: u8,
    cells: &[usize],
    animal: Option<Animal>,
    quantity: u32,
) {
    let p = &mut game.public.players[seat];
    for &c in cells {
        p.farm[c].tile = Tile::Pasture { id };
    }
    p.fences.extend(pasture_border(cells));
    p.pastures.push(Pasture {
        id,
        cells: cells.to_vec(),
        animal,
        quantity,
    });
}

fn finish_round_with_fillers(game: &mut Game) {
    let start_round = game.public.round;
    let fillers = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::GrainSeeds,
        Space::DayLaborer,
    ];
    while game.public.round == start_round && !game.public.finished {
        // Ensure both seats can feed during intermediate harvests.
        for p in &mut game.public.players {
            if p.supply.food < 10 {
                p.supply.food = 10;
            }
        }
        let avail = game.available_spaces();
        let space = fillers
            .iter()
            .copied()
            .find(|s| avail.contains(s))
            .expect("filler space available");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("apply filler");
    }
}

fn advance_to_final_action_of_round(game: &mut Game, target_round: u8) {
    while game.public.round < target_round {
        finish_round_with_fillers(game);
    }
    assert_eq!(game.public.round, target_round);
    let fillers = [
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::Forest,
        Space::GrainSeeds,
    ];
    while !game.will_harvest_after_work() {
        let avail = game.available_spaces();
        let space = fillers
            .iter()
            .copied()
            .find(|s| avail.contains(s))
            .expect("filler space available");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("advance within target round");
    }
}

#[test]
fn registry_eligibility_and_pinned_basic_pool() {
    let registry = build_default_registry().expect("default registry builds");
    let pool2 = CardPool::new(&registry, 2, true);
    let pool3 = CardPool::new(&registry, 3, true);
    let pool4 = CardPool::new(&registry, 4, true);

    for id in ["C082", "C092", "C107", "C113"] {
        let cid = registry.card_id(id).expect("card registered");
        let rec = registry.get(cid).expect("card metadata");
        assert_eq!(rec.review.eligible_at_2, Eligibility::Yes, "{id} at 2p");
        assert_eq!(rec.review.eligible_at_3, Eligibility::Yes, "{id} at 3p");
        assert_eq!(rec.review.eligible_at_4, Eligibility::Yes, "{id} at 4p");
        assert!(pool2.contains(cid), "{id} in 2p pool");
        assert!(pool3.contains(cid), "{id} in 3p pool");
        assert!(pool4.contains(cid), "{id} in 4p pool");
    }

    let c138 = registry.card_id("C138").expect("C138 registered");
    let c138_rec = registry.get(c138).expect("C138 metadata");
    assert_eq!(c138_rec.review.eligible_at_2, Eligibility::No);
    assert_eq!(c138_rec.review.eligible_at_3, Eligibility::Yes);
    assert_eq!(c138_rec.review.eligible_at_4, Eligibility::Yes);
    assert!(!pool2.contains(c138), "C138 excluded from 2p pool");
    assert!(pool3.contains(c138), "C138 in 3p pool");
    assert!(pool4.contains(c138), "C138 in 4p pool");

    // Raw C138 cannot project into a 2-player game.
    let raw = CardSet {
        definitions: verified_band_c_day_laborer_and_harvest_cards()
            .into_iter()
            .filter(|c| c.id == "C138")
            .collect(),
    };
    assert!(raw.projected_for_players(2).is_err());

    // C082 cost wood 1 + clay 1, 1 printed VP, minor improvement.
    let c082 = registry.get_by_external("C082").expect("C082");
    assert_eq!(c082.kind, CardKind::MinorImprovement);
    assert_eq!(c082.cost, vec![(Good::Wood, 1), (Good::Clay, 1)]);
    assert_eq!(c082.points, 1);

    // Occupations have no printed card cost and 0 VP.
    for id in ["C092", "C107", "C113", "C138"] {
        let rec = registry.get_by_external(id).expect(id);
        assert_eq!(rec.kind, CardKind::Occupation);
        assert!(rec.cost.is_empty());
        assert_eq!(rec.points, 0);
    }

    // Pinned 2-player basic preset remains unchanged at 55 cards.
    let basic = verified_basic_card_set(2).expect("basic 2p set");
    assert_eq!(basic.definitions.len(), 55);
}

#[test]
fn feeding_plan_legacy_json_defaults_new_fields() {
    let legacy = json!({
        "priorities": [
            "stored_food",
            "joinery",
            "pottery",
            "basketry",
            "vegetables",
            "grain",
            "sheep",
            "boar",
            "cattle"
        ],
        "preserve_pairs_first": true
    });
    let decoded: FeedingPlan = serde_json::from_value(legacy).expect("legacy FeedingPlan parses");
    assert!(!decoded.c092_grow_family);
    assert_eq!(decoded.c107_bake_grain, 0);
    assert!(!decoded.c113_buy_vegetable);
}

#[test]
fn c082_insufficient_food_does_not_pause_and_cost_enforced() {
    let mut game = seeded_game(2, &[], &["C082"]);
    // Missing clay rejects playing C082.
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.clay = 0;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C082".into(),
            },
        })
        .is_err());

    // Pay wood 1 + clay 1 to play C082.
    game.public.players[0].supply.clay = 1;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C082".into(),
        },
    })
    .expect("play C082");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].card_points, 1);

    // Direct dispatch with only 1 food must not pause (cannot pay 2 food).
    game.public.players[0].supply.food = 1;
    let tr_low = dispatch_after_worker(
        &game.card_set,
        0,
        Space::DayLaborer,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("dispatch with 1 food");
    assert_eq!(tr_low, Transition::Completed);
    assert!(game.pending.is_none());

    // With 2 food, dispatch emits PendingKind::Custom and confirming atomically swaps.
    game.public.players[0].supply.food = 2;
    let tr_ok = dispatch_after_worker(
        &game.card_set,
        0,
        Space::DayLaborer,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("dispatch with 2 food");
    let Transition::Paused(pending) = tr_ok else {
        panic!("expected pause for C082 with 2 food");
    };
    let PendingKind::Custom { source_card, .. } = &pending.kind else {
        panic!("expected Custom pending kind for C082");
    };
    assert_eq!(source_card, "C082");
    let hash = game.state_hash();
    game.pending.as_mut().unwrap().state_hash_before = hash;
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .expect("confirm bundle exchange");
    let s = &game.public.players[0].supply;
    assert_eq!((s.food, s.wood, s.clay, s.reed, s.stone), (0, 1, 1, 1, 1));
    game.validate().expect("valid state");
}

#[test]
fn c092_grows_before_first_harvest_and_feeds_newborn_same_harvest() {
    let mut game = seeded_game(2, &["C092"], &[]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C092".into(),
        },
    })
    .expect("play C092");
    // Add 3rd room adjacent to cell 5 so an empty room exists (rooms=3, family=2).
    game.public.players[0].farm[10].tile = Tile::Room;
    advance_to_final_action_of_round(&mut game, 4);

    // 3 food (C092) + 4 food (2 adults) + 1 food (newborn) = 8 food exact.
    game.public.players[0].supply.food = 8;
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.vegetable = 0;
    game.public.players[1].supply.food = 4;

    let plan = FeedingPlan {
        c092_grow_family: true,
        ..Default::default()
    };
    let last_action = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    // Harvest preview matches committed newborn feeding requirement.
    let preview_plans = [plan.clone(), FeedingPlan::default()];
    let preview = game
        .preview_harvest(&last_action, Some(&preview_plans))
        .expect("preview with C092");
    assert_eq!(preview.players[0].family, 3);
    assert_eq!(preview.players[0].newborns, 1);
    assert_eq!(preview.players[0].supply.food, 0);
    assert_eq!(preview.players[0].begging, 0);

    let policy = Seat0FeedingPolicy { seat0: plan };
    game.apply_with_harvest_policy(last_action, &policy)
        .expect("commit harvest with C092");
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].newborns, 0); // cleared at round 5 start
    assert_eq!(game.public.work_quota[0], 3);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].begging, 0);
    game.validate().expect("valid state after C092 harvest");
}

#[test]
fn c092_decline_no_room_low_food_and_not_owned_guards() {
    // Rejects when owner lacks empty room, lacks 3 food, or at family 5.
    let mut game = seeded_game(2, &["C092"], &[]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C092".into(),
        },
    })
    .expect("play C092");
    advance_to_final_action_of_round(&mut game, 4);
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 4;

    let opt_in = Seat0FeedingPolicy {
        seat0: FeedingPlan {
            c092_grow_family: true,
            ..Default::default()
        },
    };
    let last_action = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    // Only 2 rooms for 2 family -> rejected without mutating state.
    assert!(game
        .apply_with_harvest_policy(last_action.clone(), &opt_in)
        .is_err());
    assert_eq!(game.public.players[0].supply.food, 10);
    assert_eq!(game.public.players[0].family, 2);

    // Add 3rd room, drop food to 2 -> rejected even though a field holds grain.
    game.public.players[0].farm[10].tile = Tile::Room;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].supply.food = 2;
    assert!(game
        .apply_with_harvest_policy(last_action.clone(), &opt_in)
        .is_err());
    assert_eq!(game.public.players[0].family, 2);

    // Family 5 cap: even with 6 rooms (extra_housing), cannot grow beyond 5.
    game.public.players[0].family = 5;
    game.public.players[0].extra_housing = 4;
    game.public.players[0].supply.food = 20;
    assert!(game
        .apply_with_harvest_policy(last_action.clone(), &opt_in)
        .is_err());

    // Decline with default FeedingPlan succeeds cleanly.
    game.public.players[0].family = 2;
    game.public.players[0].extra_housing = 0;
    game.public.players[0].supply.food = 8;
    game.apply_with_harvest_policy(
        last_action,
        &Seat0FeedingPolicy {
            seat0: FeedingPlan::default(),
        },
    )
    .expect("decline C092");
    assert_eq!(game.public.players[0].family, 2);
    assert_eq!(game.public.players[0].supply.food, 4);

    // Not owning C092 rejects c092_grow_family: true.
    let mut g_no = seeded_game(2, &[], &[]);
    g_no.public.players[0].farm[10].tile = Tile::Room;
    advance_to_final_action_of_round(&mut g_no, 4);
    g_no.public.players[0].supply.food = 10;
    assert!(g_no
        .apply_with_harvest_policy(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            &opt_in,
        )
        .is_err());
}

#[test]
fn c092_short_food_causes_begging_and_breeding_preview_stays_consistent() {
    let mut game = seeded_game(2, &["C092"], &[]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C092".into(),
        },
    })
    .expect("play C092");
    game.public.players[0].farm[10].tile = Tile::Room;
    grant_improvement(&mut game, 0, Improvement::Hearth4);
    add_pasture(&mut game, 0, 1, &[2, 3], Some(Animal::Sheep), 2);
    advance_to_final_action_of_round(&mut game, 4);

    // 7 food + 2 sheep + Hearth4:
    // Without C092: owes 4 -> keeps 2 sheep -> would breed a 3rd sheep.
    // With C092: pays 3 food (4 left), grows to 3 (1 newborn -> owes 5 food),
    // so Hearth4 cooks 1 sheep (1 left) and NO sheep breeds. Preview must agree!
    game.public.players[0].supply.food = 7;
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.vegetable = 0;
    game.public.players[1].supply.food = 4;
    let policy = Seat0FeedingPolicy {
        seat0: FeedingPlan {
            c092_grow_family: true,
            ..Default::default()
        },
    };
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &policy,
    )
    .expect("breeding preview matches post-C092 sheep count");
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(game.public.players[0].begging, 0);
    game.validate().expect("valid state");
}

#[test]
fn c092_final_harvest_round_14_scores_extra_family_member() {
    let mut game = seeded_game(2, &["C092"], &[]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C092".into(),
        },
    })
    .expect("play C092");
    game.public.players[0].farm[10].tile = Tile::Room;
    advance_to_final_action_of_round(&mut game, 14);
    game.public.players[0].supply.food = 8;
    game.public.players[1].supply.food = 4;

    let mut declined = game.clone();
    declined
        .apply_with_harvest_policy(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            &Seat0FeedingPolicy {
                seat0: FeedingPlan::default(),
            },
        )
        .expect("round 14 decline");
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &Seat0FeedingPolicy {
            seat0: FeedingPlan {
                c092_grow_family: true,
                ..Default::default()
            },
        },
    )
    .expect("round 14 grow");
    assert!(game.public.finished);
    assert_eq!(game.public.players[0].family, 3);
    let grown_score = score(&game.public.players[0]).total;
    let declined_score = score(&declined.public.players[0]).total;
    assert_eq!(grown_score, declined_score + 3);
    game.validate().expect("valid finished state");
}

#[test]
fn c107_on_play_bake_decline_and_validation() {
    // Reject PlayOccupationBake on an occupation without OnPlayOptionalBakeBread.
    let mut g_wrong = seeded_game(2, &["C113"], &[]);
    grant_improvement(&mut g_wrong, 0, Improvement::ClayOven);
    g_wrong.public.players[0].supply.grain = 1;
    assert!(g_wrong
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationBake {
                card_id: "C113".into(),
                bake: 1,
            },
        })
        .is_err());

    // C107-normal: on play with ClayOven (cap 1, rate 5) + StoneOven (cap 2, rate 4),
    // baking 2 grain converts 1 at 5 food + 1 at 4 food = +9 food.
    let mut g_bake = seeded_game(2, &["C107"], &[]);
    grant_improvement(&mut g_bake, 0, Improvement::ClayOven);
    grant_improvement(&mut g_bake, 0, Improvement::StoneOven);
    g_bake.public.players[0].supply.food = 0;
    g_bake.public.players[0].supply.grain = 3;
    // Exceeding oven capacity (4 > 1+2) fails atomically without playing C107.
    assert!(g_bake
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationBake {
                card_id: "C107".into(),
                bake: 4,
            },
        })
        .is_err());
    assert!(g_bake.public.players[0].played_cards.is_empty());

    g_bake
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationBake {
                card_id: "C107".into(),
                bake: 2,
            },
        })
        .expect("play C107 and bake 2 grain");
    assert_eq!(g_bake.public.players[0].supply.grain, 1);
    assert_eq!(g_bake.public.players[0].supply.food, 9);

    // Without any baking improvement, bake > 0 is rejected, while plain PlayOccupation declines.
    let mut g_decline = seeded_game(2, &["C107"], &[]);
    g_decline
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 0 takes 1 grain legally");
    g_decline
        .apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 filler turn");
    assert!(g_decline
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationBake {
                card_id: "C107".into(),
                bake: 1,
            },
        })
        .is_err());
    let food_before = g_decline.public.players[0].supply.food;
    g_decline
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C107".into(),
            },
        })
        .expect("play C107 declining bake");
    assert_eq!(g_decline.public.players[0].supply.grain, 1);
    assert_eq!(g_decline.public.players[0].supply.food, food_before);
    check_replay(&g_decline).expect("replay matches for C107 decline");
}

#[test]
fn c107_harvest_feeding_bake_uses_freshly_harvested_grain_and_a063_in_round_14() {
    let mut game = seeded_game(2, &["C107"], &["A063"]);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C107".into(),
        },
    })
    .expect("play C107");
    grant_improvement(&mut game, 0, Improvement::ClayOven);
    advance_to_final_action_of_round(&mut game, 4);

    // 0 grain in supply, 1 grain standing in field -> field phase harvests 1 grain,
    // C107 bakes it with ClayOven into 5 food, feeding pays 4 food -> 1 food left!
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.vegetable = 0;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[1].supply.food = 4;

    // C107-edge: declining harvest bake leaves grain unbaked (only used directly as 1 food).
    let mut declined = game.clone();
    declined
        .apply_with_harvest_policy(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            &Seat0FeedingPolicy {
                seat0: FeedingPlan::default(),
            },
        )
        .expect("decline harvest bake");
    assert_eq!(declined.public.players[0].begging, 3); // 1 raw grain feeds 1 of 4

    // Opting in bakes the 1 freshly harvested grain for 5 food -> 0 begging, 1 food left.
    let policy = Seat0FeedingPolicy {
        seat0: FeedingPlan {
            c107_bake_grain: 1,
            ..Default::default()
        },
    };
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &policy,
    )
    .expect("C107 bake in round 4 harvest");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].begging, 0);

    // Play A063 (Dutch Windmill: +3 food on bake in round after a harvest) and
    // verify round 14 harvest bake (immediately following round 13 harvest) adds +3 food.
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 2;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A063".into(),
        },
    })
    .expect("play A063");
    advance_to_final_action_of_round(&mut game, 14);
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.grain = 1;
    game.public.players[1].supply.food = 4;
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &policy,
    )
    .expect("C107 + A063 bake in round 14 harvest");
    // 5 (ClayOven) + 3 (A063) - 4 (feed 2 adults) = 4 food.
    assert_eq!(game.public.players[0].supply.food, 4);
    assert_eq!(game.public.players[0].begging, 0);
    game.validate().expect("valid state");
}

#[test]
fn c107_on_play_bake_triggers_a063_in_post_harvest_round_and_rejects_non_owner() {
    let mut game = seeded_game(2, &["C107"], &["A063"]);
    grant_improvement(&mut game, 0, Improvement::Fireplace2);
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 2;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A063".into(),
        },
    })
    .expect("play A063");
    while game.public.round < 5 {
        finish_round_with_fillers(&mut game);
    }
    // Round 5 immediately follows harvest round 4: baking 1 grain with Fireplace2
    // grants +2 food from bake + 3 food from A063 = +5 food.
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.grain = 1;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationBake {
            card_id: "C107".into(),
            bake: 1,
        },
    })
    .expect("play C107 and bake in round 5");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, 5);

    // Non-owner cannot use c107_bake_grain during harvest.
    let mut g_no = seeded_game(2, &[], &[]);
    grant_improvement(&mut g_no, 0, Improvement::Fireplace2);
    advance_to_final_action_of_round(&mut g_no, 4);
    g_no.public.players[0].supply.grain = 1;
    assert!(g_no
        .apply_with_harvest_policy(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            &Seat0FeedingPolicy {
                seat0: FeedingPlan {
                    c107_bake_grain: 1,
                    ..Default::default()
                },
            },
        )
        .is_err());
}

#[test]
fn c113_on_play_grain_and_end_of_harvest_vegetable_purchase() {
    // C113-normal: immediately gain 1 grain on play (replays cleanly from turn 0).
    let mut game = seeded_game(2, &["C113"], &[]);
    assert_eq!(game.public.players[0].supply.grain, 0);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C113".into(),
        },
    })
    .expect("play C113");
    assert_eq!(game.public.players[0].supply.grain, 1);
    check_replay(&game).expect("replay matches after playing C113");

    // Advance to harvest round 4.
    advance_to_final_action_of_round(&mut game, 4);
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.vegetable = 0;
    game.public.players[1].supply.food = 4;

    // 5 food entering harvest -> feeding spends 4 food -> only 1 food left at end of
    // harvest -> cannot buy vegetable for 2 food (must not jump ahead of feeding).
    game.public.players[0].supply.food = 5;
    let buy_policy = Seat0FeedingPolicy {
        seat0: FeedingPlan {
            c113_buy_vegetable: true,
            ..Default::default()
        },
    };
    let last_action = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    assert!(game
        .apply_with_harvest_policy(last_action.clone(), &buy_policy)
        .is_err());

    // Decline with 6 food -> keeps 2 food after feeding, 0 vegetables.
    game.public.players[0].supply.food = 6;
    let mut declined = game.clone();
    declined
        .apply_with_harvest_policy(
            last_action.clone(),
            &Seat0FeedingPolicy {
                seat0: FeedingPlan::default(),
            },
        )
        .expect("decline C113");
    assert_eq!(declined.public.players[0].supply.food, 2);
    assert_eq!(declined.public.players[0].supply.vegetable, 0);

    // C113-edge: 7 food entering harvest -> 4 food feeds family, 2 food buys 1 veg -> 1 food left.
    game.public.players[0].supply.food = 7;
    game.apply_with_harvest_policy(last_action.clone(), &buy_policy)
        .expect("buy vegetable with C113");
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    assert_eq!(game.public.players[0].begging, 0);

    // Non-owner cannot use c113_buy_vegetable.
    let mut g_no = seeded_game(2, &[], &[]);
    advance_to_final_action_of_round(&mut g_no, 4);
    g_no.public.players[0].supply.food = 10;
    assert!(g_no
        .apply_with_harvest_policy(last_action, &buy_policy)
        .is_err());
}

#[test]
fn c138_dispatch_guards_not_triggered_and_acquisition_bonus() {
    let mut game = seeded_game(4, &["C138", "A153"], &[]);
    // Play C138 (1st occ, free) and A153 (2nd occ, 1 food) on Lessons across rounds.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C138".into(),
        },
    })
    .expect("play C138");
    // C138-not-triggered: Forest does not pause for C138.
    let tr_forest = dispatch_after_worker(
        &game.card_set,
        0,
        Space::Forest,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("dispatch Forest");
    assert_eq!(tr_forest, Transition::Completed);

    // Seat 0 already owns 4 boars + A153 (bonus 3 pts at 5 boars). Buying the 5th
    // boar via C138 triggers `award_animal_acquisition_bonuses`.
    game.public.players[0].played_cards.push("A153".into());
    game.cards.hands[0].retain(|c| c != "A153");
    add_pasture(&mut game, 0, 1, &[2, 3, 4], Some(Animal::Boar), 4);
    game.public.players[0].supply.food = 1;

    let tr_dl = dispatch_after_worker(
        &game.card_set,
        0,
        Space::DayLaborer,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("dispatch DayLaborer");
    assert!(matches!(tr_dl, Transition::Paused(_)));
    let hash = game.state_hash();
    game.pending.as_mut().unwrap().state_hash_before = hash;

    // Out-of-range option and unaffordable cattle (only 1 food) are rejected atomically.
    assert!(game
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "option": 4 }),
        })
        .is_err());
    assert!(game
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "option": 3 }),
        })
        .is_err());
    // Species mismatch in explicit animal_plan is rejected.
    assert!(game
        .resolve_pending(PendingResolution::Custom {
            payload: json!({
                "option": 2,
                "animal_plan": AnimalPlan {
                    animal: Animal::Cattle,
                    to_pastures: vec![(1, 1)],
                    to_stables: vec![],
                    pet: false,
                    cook: 0,
                    discard: 0,
                },
            }),
        })
        .is_err());
    assert!(game.pending.is_some());
    assert_eq!(game.public.players[0].supply.food, 1);

    // Valid boar purchase (option 2, cost 1 food) places 5th boar and awards A153 bonus.
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "option": 2 }),
    })
    .expect("buy 5th boar");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 5);
    assert_eq!(game.public.players[0].animal_acquisition_bonus_points, 3);
    assert!(game.public.players[0]
        .animal_acquisition_bonus_fired
        .contains("A153"));
    game.validate().expect("valid state after A153 bonus");
}

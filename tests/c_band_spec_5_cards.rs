//! Scenario tests for the 5 C-band occupations implemented in this PR:
//! C109 (Schnapps Distiller), C124 (Stone Importer), C127 (Lover),
//! C137 (Charcoal Burner), and C153 (Pattern Maker).

use agricola_re_ai::cards::{
    can_play_in_round, verified_band_c_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{
    Config, Game, Good, House, Improvement, Observation, RoundCard, Space,
};
use agricola_re_ai::score::score_with_cards;

fn filler_card(id: String, kind: CardKind) -> CardDefinition {
    CardDefinition {
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

/// Build a valid `Game` for `players` seats containing the specified band-C
/// cards (from `verified_band_c_cards()`) plus filler cards so every seat
/// starts with 7 occupations and 7 minor improvements.
fn setup_game(
    players: usize,
    band_c_ids: &[&str],
    hand_overrides: &[(usize, &str)],
    played_overrides: &[(usize, &str)],
) -> Game {
    let all_c = verified_band_c_cards();
    let mut defs: Vec<CardDefinition> = band_c_ids
        .iter()
        .map(|id| {
            all_c
                .iter()
                .find(|c| c.id == *id)
                .unwrap_or_else(|| panic!("card {id} not found in verified_band_c_cards"))
                .clone()
        })
        .collect();

    let need_each = players * 7 + 4;
    let occ_count = defs
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count();
    for i in occ_count..need_each {
        defs.push(filler_card(format!("FILL_OCC_{i}"), CardKind::Occupation));
    }
    let min_count = defs
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count();
    for i in min_count..need_each {
        defs.push(filler_card(
            format!("FILL_MIN_{i}"),
            CardKind::MinorImprovement,
        ));
    }

    let mut game = Game::with_cards(
        Config {
            players,
            seed: 42,
            ..Config::default()
        },
        CardSet { definitions: defs },
    )
    .expect("game setup must succeed");

    let strip = |g: &mut Game, id: &str| {
        for h in &mut g.cards.hands {
            h.retain(|c| c != id);
        }
        g.cards.undealt.retain(|c| c != id);
    };

    for &(seat, id) in hand_overrides {
        strip(&mut game, id);
        game.cards.hands[seat].push(id.to_owned());
    }
    for &(seat, id) in played_overrides {
        strip(&mut game, id);
        game.public.players[seat].played_cards.push(id.to_owned());
    }
    game.public.active_player = 0;

    game
}

/// Advance `game` cleanly to `round` via `start_round()` so `revealed.len() == round`.
fn advance_to_round(game: &mut Game, round: u8) {
    while game.public.round < round {
        game.start_round().expect("start_round must succeed");
    }
    game.public.active_player = 0;
}

/// Prepare a 2-player game on a harvest round with only 1 worker left for
/// player 0 so placing that worker triggers the harvest immediately.
fn harvest_ready_game(round: u8, band_c_ids: &[&str], played: &[(usize, &str)]) -> Game {
    let mut game = setup_game(2, band_c_ids, &[], played);
    advance_to_round(&mut game, round);
    // Keep `used.len() == total workers_placed` invariant intact (3 spaces used for 3 placed workers).
    game.public.used = [Space::Forest, Space::ClayPit, Space::ReedBank]
        .into_iter()
        .collect();
    for s in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        game.public.space_occupants.insert(s, 1);
    }
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game
}

fn grain_seeds_action() -> Action {
    Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    }
}

fn eligible_for_players(set: &CardSet, id: &str, players: u8) -> bool {
    let card = set.definition(id).expect("card must exist in band C");
    !card.effects.iter().any(|e| {
        matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(min)
            } if *min > players
        )
    })
}

#[test]
fn player_count_eligibility_matches_specs() {
    let set = CardSet {
        definitions: verified_band_c_cards(),
    };

    // C109 & C124: 2/3/4p
    for id in ["C109", "C124"] {
        assert!(eligible_for_players(&set, id, 2), "{id} eligible in 2p");
        assert!(eligible_for_players(&set, id, 3), "{id} eligible in 3p");
        assert!(eligible_for_players(&set, id, 4), "{id} eligible in 4p");
    }
    // C127 & C137: 3/4p only
    for id in ["C127", "C137"] {
        assert!(!eligible_for_players(&set, id, 2), "{id} excluded in 2p");
        assert!(eligible_for_players(&set, id, 3), "{id} eligible in 3p");
        assert!(eligible_for_players(&set, id, 4), "{id} eligible in 4p");
    }
    // C153: 4p only
    assert!(
        !eligible_for_players(&set, "C153", 2),
        "C153 excluded in 2p"
    );
    assert!(
        !eligible_for_players(&set, "C153", 3),
        "C153 excluded in 3p"
    );
    assert!(eligible_for_players(&set, "C153", 4), "C153 eligible in 4p");
}

#[test]
fn c109_converts_one_vegetable_to_five_food_in_feeding_phase() {
    struct CookC109;
    impl HarvestDetailPolicy for CookC109 {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c109_cook: true,
                ..FeedingPlan::default()
            }
        }
    }

    let mut game = harvest_ready_game(4, &["C109"], &[(0, "C109")]);
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.vegetable = 1;
    game.public.players[1].supply.food = 10;

    game.apply_with_harvest_policy(grain_seeds_action(), &CookC109)
        .expect("harvest succeeds");

    // 1 vegetable -> 5 food, minus 4 food feeding (2 adults) = 1 food left, 0 begging.
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].begging, 0);
}

#[test]
fn c109_declined_or_without_vegetable_does_not_convert() {
    struct DeclineC109;
    impl HarvestDetailPolicy for DeclineC109 {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c109_cook: false,
                ..FeedingPlan::default()
            }
        }
    }
    struct OptInC109;
    impl HarvestDetailPolicy for OptInC109 {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c109_cook: true,
                ..FeedingPlan::default()
            }
        }
    }

    // Case 1: declined -> vegetable untouched
    let mut g_decline = harvest_ready_game(4, &["C109"], &[(0, "C109")]);
    g_decline.public.players[0].supply.food = 4;
    g_decline.public.players[0].supply.vegetable = 1;
    g_decline.public.players[1].supply.food = 10;
    g_decline
        .apply_with_harvest_policy(grain_seeds_action(), &DeclineC109)
        .expect("harvest succeeds");
    assert_eq!(g_decline.public.players[0].supply.vegetable, 1);
    assert_eq!(g_decline.public.players[0].supply.food, 0);

    // Case 2: opted in with 0 vegetables -> no food created
    let mut g_empty = harvest_ready_game(4, &["C109"], &[(0, "C109")]);
    g_empty.public.players[0].supply.food = 4;
    g_empty.public.players[0].supply.vegetable = 0;
    g_empty.public.players[1].supply.food = 10;
    g_empty
        .apply_with_harvest_policy(grain_seeds_action(), &OptInC109)
        .expect("harvest succeeds");
    assert_eq!(g_empty.public.players[0].supply.vegetable, 0);
    assert_eq!(g_empty.public.players[0].supply.food, 0);
}

#[test]
fn c124_buys_two_stone_by_harvest_cost_schedule_in_breeding_phase() {
    struct BuyC124;
    impl HarvestDetailPolicy for BuyC124 {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c124_buy_stone: true,
                ..FeedingPlan::default()
            }
        }
    }

    // 1st..6th harvests: rounds [4, 7, 9, 11, 13, 14] -> costs [2, 2, 3, 3, 4, 1].
    for (round, expected_cost) in [(4u8, 2u32), (7, 2), (9, 3), (11, 3), (13, 4), (14, 1)] {
        let mut game = harvest_ready_game(round, &["C124"], &[(0, "C124")]);
        // 4 food for feeding 2 adults + expected_cost for C124
        game.public.players[0].supply.food = 4 + expected_cost;
        game.public.players[0].supply.stone = 0;
        game.public.players[1].supply.food = 10;

        game.apply_with_harvest_policy(grain_seeds_action(), &BuyC124)
            .expect("harvest succeeds");

        assert_eq!(
            game.public.players[0].supply.stone, 2,
            "round {round} should grant 2 stone"
        );
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "round {round} should spend {expected_cost} food in breeding phase"
        );
    }
}

#[test]
fn c124_skips_when_food_insufficient_or_declined() {
    struct BuyC124;
    impl HarvestDetailPolicy for BuyC124 {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c124_buy_stone: true,
                ..FeedingPlan::default()
            }
        }
    }
    struct DeclineC124;
    impl HarvestDetailPolicy for DeclineC124 {
        fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c124_buy_stone: false,
                ..FeedingPlan::default()
            }
        }
    }

    // 5th harvest (round 13) costs 4 food; P0 has 4 (feeding) + 3 (< 4)
    let mut g_short = harvest_ready_game(13, &["C124"], &[(0, "C124")]);
    g_short.public.players[0].supply.food = 7;
    g_short.public.players[0].supply.stone = 0;
    g_short.public.players[1].supply.food = 10;
    g_short
        .apply_with_harvest_policy(grain_seeds_action(), &BuyC124)
        .expect("harvest succeeds");
    assert_eq!(g_short.public.players[0].supply.stone, 0);
    assert_eq!(g_short.public.players[0].supply.food, 3);

    // Declined with ample food -> no stone bought
    let mut g_declined = harvest_ready_game(13, &["C124"], &[(0, "C124")]);
    g_declined.public.players[0].supply.food = 10;
    g_declined.public.players[0].supply.stone = 0;
    g_declined.public.players[1].supply.food = 10;
    g_declined
        .apply_with_harvest_policy(grain_seeds_action(), &DeclineC124)
        .expect("harvest succeeds");
    assert_eq!(g_declined.public.players[0].supply.stone, 0);
    assert_eq!(g_declined.public.players[0].supply.food, 6);
}

#[test]
fn c127_pays_remaining_rounds_food_and_grows_without_room() {
    let mut game = setup_game(3, &["C127"], &[(0, "C127")], &[]);
    advance_to_round(&mut game, 8); // 14 - 8 = 6 complete rounds left
    game.public.players[0].supply.food = 6;
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].family, 2);

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C127".into(),
        },
    })
    .expect("playing C127 should succeed");

    let p0 = &game.public.players[0];
    assert_eq!(p0.supply.food, 0);
    assert_eq!(p0.family, 3);
    assert_eq!(p0.newborns, 1);
    assert_eq!(p0.rooms(), 2);
}

#[test]
fn c127_rejects_insufficient_food_or_max_family_and_is_free_in_round_14() {
    // Insufficient food in round 8 (needs 6 food, has 5)
    let mut game_low = setup_game(3, &["C127"], &[(0, "C127")], &[]);
    advance_to_round(&mut game_low, 8);
    game_low.public.players[0].supply.food = 5;
    let c127 = game_low.card_set.definition("C127").unwrap();
    assert!(!can_play_in_round(
        &game_low.card_set,
        c127,
        &game_low.public.players[0],
        0,
        8
    ));
    assert!(game_low
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C127".into(),
            },
        })
        .is_err());

    // Family already at max (5) -> rejected
    let mut game_full = setup_game(3, &["C127"], &[(0, "C127")], &[]);
    advance_to_round(&mut game_full, 14);
    game_full.public.players[0].family = 5;
    game_full.public.players[0].supply.food = 10;
    let c127 = game_full.card_set.definition("C127").unwrap();
    assert!(!can_play_in_round(
        &game_full.card_set,
        c127,
        &game_full.public.players[0],
        0,
        14
    ));
    assert!(game_full
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C127".into(),
            },
        })
        .is_err());

    // Round 14: 0 complete rounds left -> 0 extra food
    let mut game_r14 = setup_game(3, &["C127"], &[(0, "C127")], &[]);
    advance_to_round(&mut game_r14, 14);
    game_r14.public.players[0].supply.food = 0;
    game_r14
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C127".into(),
            },
        })
        .expect("round 14 C127 requires 0 remaining-round food");
    assert_eq!(game_r14.public.players[0].family, 3);
    assert_eq!(game_r14.public.players[0].supply.food, 0);
}

#[test]
fn c137_triggers_on_any_player_baking_major_and_upgrade_not_non_baking() {
    let mut game = setup_game(3, &["C137"], &[], &[(1, "C137")]);
    // Advance until MajorImprovement is revealed (Stage 1, rounds 1..=4).
    while !game.public.revealed.contains(&RoundCard::MajorImprovement) {
        game.start_round().expect("start_round must succeed");
    }
    game.public.active_player = 0;
    game.public.players[1].supply.wood = 0;
    game.public.players[1].supply.food = 0;
    // P0 builds Fireplace2 (baking major) -> P1 gains 1 wood + 1 food
    game.public.players[0].supply.clay = 2;

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    })
    .expect("P0 buys Fireplace2");
    assert_eq!(game.public.players[1].supply.wood, 1);
    assert_eq!(game.public.players[1].supply.food, 1);

    // Next round: P1 (self!) builds ClayOven (baking major)
    game.start_round().expect("next round");
    game.public.active_player = 1;
    game.public.players[1].supply.clay = 3;
    game.public.players[1].supply.stone = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::ClayOven,
            instant_bake: 0,
        },
    })
    .expect("P1 buys ClayOven");
    assert_eq!(game.public.players[1].supply.wood, 2);
    assert_eq!(game.public.players[1].supply.food, 2);

    // Next round: P0 upgrades Fireplace2 -> Hearth4 (exchange, len unchanged) -> P1 gains again
    game.start_round().expect("next round");
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Hearth4,
            instant_bake: 0,
        },
    })
    .expect("P0 upgrades Fireplace2 to Hearth4");
    assert_eq!(game.public.players[1].supply.wood, 3);
    assert_eq!(game.public.players[1].supply.food, 3);

    // Next round: P2 builds Well (non-baking major) -> P1 must NOT gain
    game.start_round().expect("next round");
    game.public.active_player = 2;
    game.public.players[2].supply.wood = 1;
    game.public.players[2].supply.stone = 3;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Well,
            instant_bake: 0,
        },
    })
    .expect("P2 buys Well");
    assert_eq!(game.public.players[1].supply.wood, 3);
    assert_eq!(game.public.players[1].supply.food, 3);
}

#[test]
fn c153_exchanges_two_wood_on_other_player_renovation_only() {
    // Case 1: P1 owns C153 with 2 wood -> P0 renovates -> P1 exchanges 2 wood for 1 grain + 1 food + 1 bonus point.
    let mut game = setup_game(4, &["C153"], &[], &[(1, "C153")]);
    while !game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        game.start_round().expect("start_round must succeed");
    }
    game.public.active_player = 0;
    game.public.players[1].supply.wood = 2;
    game.public.players[1].supply.grain = 0;
    game.public.players[1].supply.food = 0;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("P0 renovates");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[1].supply.wood, 0);
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(game.public.players[1].supply.food, 1);
    assert_eq!(game.public.players[1].bonus_points, 1);
    let score_p1 = score_with_cards(&game.public.players[1], &game.card_set);
    assert_eq!(score_p1.categories.get("bonus_points"), Some(&1));

    // Self-renovation: P1 renovates own house with 2 wood -> C153 must NOT trigger for P1
    game.start_round().expect("next round");
    game.public.active_player = 1;
    game.public.players[1].supply.wood = 2;
    game.public.players[1].supply.clay = 2;
    game.public.players[1].supply.reed = 1;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("P1 renovates own house");
    assert_eq!(game.public.players[1].supply.wood, 2);
    assert_eq!(game.public.players[1].bonus_points, 1);

    // Case 2: P1 owns C153 with only 1 wood (< 2) -> P0 renovates -> P1 untouched
    let mut game_low = setup_game(4, &["C153"], &[], &[(1, "C153")]);
    while !game_low
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        game_low.start_round().expect("start_round must succeed");
    }
    game_low.public.active_player = 0;
    game_low.public.players[1].supply.wood = 1;
    game_low.public.players[1].supply.grain = 0;
    game_low.public.players[1].supply.food = 0;
    game_low.public.players[0].supply.clay = 2;
    game_low.public.players[0].supply.reed = 1;
    game_low
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("P0 renovates");
    assert_eq!(game_low.public.players[1].supply.wood, 1);
    assert_eq!(game_low.public.players[1].supply.grain, 0);
    assert_eq!(game_low.public.players[1].supply.food, 0);
    assert_eq!(game_low.public.players[1].bonus_points, 0);
}

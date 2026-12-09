//! End-to-end scenario tests for complex other-player interaction and timing cards:
//! - A029 ビールベンチ (Ale-Benches, 2-4p minor improvement)
//! - C029 ビアテーブル (Beer Table, 2-4p minor improvement)
//! - A156 買い付け人 (Buyer, 4p occupation)
//! - A158 台所の芸術家 (Culinary Artist, 4p occupation)
//! - A159 海の指物師 (Joiner of the Sea, 4p occupation)

use agricola_re_ai::cards::{
    verified_complex_other_player_and_timing_cards_batch2, CardDefinition, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::{FeedingPlan, SimpleHarvestDetails};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, RoundCard, Space, Tile,
};
use agricola_re_ai::pending::{
    CulinaryArtistOption, PendingKind, PendingResolution, Transition,
};
use agricola_re_ai::registry::build_default_registry;

fn build_game(players: usize) -> Game {
    let mut definitions = verified_complex_other_player_and_timing_cards_batch2(players);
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
            id: format!("TEST_O_{occ_idx}"),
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
            id: format!("TEST_M_{min_idx}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        min_idx += 1;
    }

    let cfg = Config {
        seed: 42,
        additional_action_space_enabled: false,
        players,
    };
    let mut game = Game::with_cards(cfg, CardSet { definitions }).expect("valid game with cards");
    game.public.active_player = 0;
    game.public.start_player = 0;
    game
}

fn place_in_played(game: &mut Game, owner: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
        }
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

fn place_in_hand(game: &mut Game, owner: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
        }
    }
    game.cards.hands[owner].push(card_id.to_owned());
}

fn ensure_revealed(game: &mut Game, rc: RoundCard) {
    while !game.public.revealed.contains(&rc) {
        let next = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next);
        game.public.round = game.public.revealed.len() as u8;
    }
}

fn advance_to_round(game: &mut Game, target_round: u8) {
    while game.public.round < target_round {
        let next = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next);
        game.public.round = game.public.revealed.len() as u8;
    }
}

/// Put the game at the final worker placement of the current round (active player = 0).
fn prepare_last_placement_of_round(game: &mut Game) {
    let n = game.public.players.len();
    game.public.active_player = 0;
    for p in 0..n {
        game.public.workers_placed[p] = if p == 0 {
            game.public.work_quota[p] - 1
        } else {
            game.public.work_quota[p]
        };
    }
}

// ============================================================================
// Registry & player-count eligibility
// ============================================================================

#[test]
fn registry_records_exact_player_count_eligibility_for_all_five_cards() {
    let reg = build_default_registry().expect("default registry builds");
    let two: Vec<String> = verified_complex_other_player_and_timing_cards_batch2(2)
        .into_iter()
        .map(|c| c.id)
        .collect();
    let three: Vec<String> = verified_complex_other_player_and_timing_cards_batch2(3)
        .into_iter()
        .map(|c| c.id)
        .collect();
    let four: Vec<String> = verified_complex_other_player_and_timing_cards_batch2(4)
        .into_iter()
        .map(|c| c.id)
        .collect();
    for cid in ["A029", "C029"] {
        assert!(reg.get_by_external(cid).is_some(), "{cid} should be registered");
        assert!(two.contains(&cid.to_owned()), "{cid} must be eligible at 2p");
        assert!(three.contains(&cid.to_owned()), "{cid} must be eligible at 3p");
        assert!(four.contains(&cid.to_owned()), "{cid} must be eligible at 4p");
    }
    for cid in ["A156", "A158", "A159"] {
        assert!(reg.get_by_external(cid).is_some(), "{cid} should be registered");
        assert!(!two.contains(&cid.to_owned()), "{cid} must NOT be eligible at 2p");
        assert!(!three.contains(&cid.to_owned()), "{cid} must NOT be eligible at 3p");
        assert!(four.contains(&cid.to_owned()), "{cid} must be eligible at 4p");
    }
}

// ============================================================================
// A029 ビールベンチ (Ale-Benches)
// ============================================================================

#[test]
fn a029_requires_two_occupations_and_one_wood_to_play() {
    let mut game = build_game(3);
    place_in_hand(&mut game, 0, "A029");
    game.public.players[0].supply.wood = 2;
    // Only 1 occupation played -> prerequisite fails.
    place_in_played(&mut game, 0, "TEST_O_0");

    let play_a029 = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A029".to_owned(),
        },
    };
    assert!(
        game.clone()
            .apply_with_plans(play_a029.clone(), None, None, &SimpleHarvestDetails)
            .is_err(),
        "A029 must reject play with only 1 occupation"
    );

    // 2 occupations played -> succeeds and pays 1 wood.
    place_in_played(&mut game, 0, "TEST_O_1");
    let tr = game
        .apply_with_plans(play_a029, None, None, &SimpleHarvestDetails)
        .expect("A029 plays with 2 occupations");
    assert_eq!(tr, Transition::Completed);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert!(game.public.players[0].played_cards.iter().any(|c| c == "A029"));
}

#[test]
fn a029_returning_home_non_harvest_pay_and_decline_and_zero_grain_skip() {
    // 1. Pay 1 grain -> +1 bonus point, each other player +1 food.
    let mut game = build_game(3);
    place_in_played(&mut game, 1, "A029");
    game.public.players[1].supply.grain = 2;
    game.public.players[0].supply.food = 3;
    game.public.players[1].supply.food = 3;
    game.public.players[2].supply.food = 3;
    prepare_last_placement_of_round(&mut game);

    let score_before = agricola_re_ai::score::score(&game.public.players[1]).total;
    let tr = game
        .apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("last worker pauses for A029 returning home");
    let Transition::Paused(pending) = tr else {
        panic!("expected pause for A029 returning home");
    };
    assert_eq!(pending.player, 1);
    assert!(matches!(
        pending.kind,
        PendingKind::ReturningHomePayGrainForPoints {
            grain_cost: 1,
            bonus_points: 1,
            other_players_food: 1,
            ..
        }
    ));

    let res = game
        .resolve_pending_and_resume(PendingResolution::ReturningHomePayGrainForPoints { pay: true })
        .expect("A029 pay resumes cleanly");
    assert_eq!(res, Transition::Completed);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(game.public.players[1].bonus_points, 1);
    assert_eq!(game.public.players[1].supply.food, 3);
    // P0 got +2 from DayLaborer + 1 from A029 = 6; P2 got +1 from A029 = 4.
    assert_eq!(game.public.players[0].supply.food, 6);
    assert_eq!(game.public.players[2].supply.food, 4);
    assert_eq!(agricola_re_ai::score::score(&game.public.players[1]).total, score_before + 1);
    game.validate().expect("state valid after A029 pay");

    // 2. Decline -> no grain spent, no points, no food for others.
    let mut game2 = build_game(3);
    place_in_played(&mut game2, 1, "A029");
    game2.public.players[1].supply.grain = 1;
    game2.public.players[2].supply.food = 3;
    prepare_last_placement_of_round(&mut game2);
    let tr2 = game2
        .apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pauses for A029");
    assert!(matches!(tr2, Transition::Paused(_)));
    let res2 = game2
        .resolve_pending_and_resume(PendingResolution::ReturningHomePayGrainForPoints { pay: false })
        .expect("decline resumes cleanly");
    assert_eq!(res2, Transition::Completed);
    assert_eq!(game2.public.round, 2);
    assert_eq!(game2.public.players[1].supply.grain, 1);
    assert_eq!(game2.public.players[1].bonus_points, 0);
    assert_eq!(game2.public.players[2].supply.food, 3);

    // 3. 0 grain in supply -> does not pause at all.
    let mut game3 = build_game(3);
    place_in_played(&mut game3, 1, "A029");
    game3.public.players[1].supply.grain = 0;
    prepare_last_placement_of_round(&mut game3);
    let tr3 = game3
        .apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("0 grain skips A029 pause");
    assert_eq!(tr3, Transition::Completed);
    assert_eq!(game3.public.round, 2);
}

#[test]
fn a029_harvest_round_fires_before_harvest_so_others_feed_and_field_grain_is_not_yet_in_supply() {
    // Case A: P1 has 1 grain in supply before round 4 harvest; P2 has only 3 food
    // (needs 4 food for 2 family members). P1 pays via A029 in Returning Home ->
    // P2 receives +1 food BEFORE Harvest and avoids begging!
    let mut game = build_game(3);
    advance_to_round(&mut game, 4);
    place_in_played(&mut game, 1, "A029");
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game.public.players[1].supply.grain = 1;
    game.public.players[2].supply.food = 3;
    prepare_last_placement_of_round(&mut game);

    let tr = game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pauses in Returning Home before round 4 harvest");
    assert!(matches!(tr, Transition::Paused(_)));

    let res = game
        .resolve_pending_and_resume(PendingResolution::ReturningHomePayGrainForPoints { pay: true })
        .expect("resumes into round 4 harvest");
    assert_eq!(res, Transition::Completed);
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[1].bonus_points, 1);
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(
        game.public.players[2].begging, 0,
        "P2 should use the 1 food from A029 in the same round's harvest feeding phase"
    );
    assert_eq!(game.public.players[2].supply.food, 0);

    // Case B: P1 has 0 grain in supply, 1 grain planted on field -> A029 does NOT
    // pause in Returning Home (field phase has not happened yet!).
    let mut game_b = build_game(3);
    advance_to_round(&mut game_b, 4);
    place_in_played(&mut game_b, 1, "A029");
    game_b.public.players[0].supply.food = 10;
    game_b.public.players[1].supply.food = 10;
    game_b.public.players[2].supply.food = 10;
    game_b.public.players[1].supply.grain = 0;
    game_b.public.players[1].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    prepare_last_placement_of_round(&mut game_b);

    let tr_b = game_b
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("A029 must not pause when grain is only on a field before harvest");
    assert_eq!(tr_b, Transition::Completed);
    assert_eq!(game_b.public.round, 5);
    assert_eq!(game_b.public.players[1].bonus_points, 0);
    assert_eq!(game_b.public.players[1].supply.grain, 1);
}

// ============================================================================
// C029 ビアテーブル (Beer Table)
// ============================================================================

#[test]
fn c029_prerequisite_requires_zero_grain_in_supply_ignoring_planted_fields() {
    let mut game = build_game(3);
    place_in_hand(&mut game, 0, "C029");
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.grain = 1;

    let play_c029 = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C029".to_owned(),
        },
    };
    assert!(
        game.clone()
            .apply_with_plans(play_c029.clone(), None, None, &SimpleHarvestDetails)
            .is_err(),
        "C029 must reject play when grain > 0 in supply"
    );

    // 0 grain in supply, even with grain planted on a field -> playable!
    game.public.players[0].supply.grain = 0;
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let tr = game
        .apply_with_plans(play_c029, None, None, &SimpleHarvestDetails)
        .expect("C029 plays with 0 grain in supply even when grain is on field");
    assert_eq!(tr, Transition::Completed);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0].played_cards.iter().any(|c| c == "C029"));
}

#[test]
fn c029_harvest_field_end_uses_just_harvested_grain_and_feeds_other_players() {
    let mut game = build_game(3);
    advance_to_round(&mut game, 4);
    place_in_played(&mut game, 1, "C029");
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game.public.players[2].supply.food = 3; // Needs 4 food for 2 family members.
    // P1 has 0 grain in supply, 1 grain planted on field -> harvested in field phase!
    game.public.players[1].supply.grain = 0;
    game.public.players[1].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    prepare_last_placement_of_round(&mut game);

    let mut plans = vec![FeedingPlan::default(); 3];
    plans[1].c029_beer_table = true;

    let tr = game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Some(plans),
            None,
            &SimpleHarvestDetails,
        )
        .expect("round 4 harvest with C029 succeeds");
    assert_eq!(tr, Transition::Completed);
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(game.public.players[1].bonus_points, 2);
    assert_eq!(
        game.public.players[2].begging, 0,
        "P2 receives +1 food at end of field phase and feeds without begging"
    );
    assert_eq!(game.public.players[2].supply.food, 0);
    game.validate().expect("state valid after C029 harvest");

    // Non-owner cannot claim c029_beer_table.
    let mut game_err = build_game(3);
    advance_to_round(&mut game_err, 4);
    game_err.public.players[0].supply.food = 10;
    game_err.public.players[1].supply.food = 10;
    game_err.public.players[1].supply.grain = 1;
    game_err.public.players[2].supply.food = 10;
    prepare_last_placement_of_round(&mut game_err);
    let mut bad_plans = vec![FeedingPlan::default(); 3];
    bad_plans[1].c029_beer_table = true;
    assert!(
        game_err
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                Some(bad_plans),
                None,
                &SimpleHarvestDetails,
            )
            .is_err(),
        "non-owner must not activate C029"
    );
}

// ============================================================================
// A156 買い付け人 (Buyer, 4p)
// ============================================================================

#[test]
fn a156_triggers_on_reed_stone_sheep_boar_accumulations_and_supports_cooking() {
    // 1. Reed Bank -> owner gives 1 food to actor, gets 1 reed from supply.
    let mut game = build_game(4);
    place_in_played(&mut game, 1, "A156");
    game.public.players[0].supply.food = 2;
    game.public.players[1].supply.food = 3;
    game.public.players[1].supply.reed = 0;

    let tr = game
        .apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("ReedBank pauses for A156");
    let Transition::Paused(pending) = tr else {
        panic!("expected pause for A156 on ReedBank");
    };
    assert_eq!(pending.player, 1);
    assert!(matches!(
        pending.kind,
        PendingKind::BuyOtherAccumulationGood {
            actor: 0,
            space: Space::ReedBank,
            food_to_actor: 1,
            ..
        }
    ));
    let res = game
        .resolve_pending_and_resume(PendingResolution::BuyOtherAccumulationGood {
            buy: true,
            animal_plan: None,
        })
        .expect("A156 ReedBank buy resolves");
    assert_eq!(res, Transition::Completed);
    assert_eq!(game.public.players[0].supply.food, 3);
    assert_eq!(game.public.players[1].supply.food, 2);
    assert_eq!(game.public.players[1].supply.reed, 1);

    // 2. Western Quarry -> 1 stone.
    let mut game_q = build_game(4);
    ensure_revealed(&mut game_q, RoundCard::WesternQuarry);
    *game_q
        .public
        .accumulations
        .entry(Space::WesternQuarry)
        .or_insert(0) = 1;
    place_in_played(&mut game_q, 1, "A156");
    game_q.public.players[1].supply.food = 2;
    let tr_q = game_q
        .apply_with_plans(
            Action {
                space: Space::WesternQuarry,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("WesternQuarry pauses for A156");
    assert!(matches!(tr_q, Transition::Paused(_)));
    game_q
        .resolve_pending_and_resume(PendingResolution::BuyOtherAccumulationGood {
            buy: true,
            animal_plan: None,
        })
        .expect("A156 stone buy resolves");
    assert_eq!(game_q.public.players[1].supply.stone, 1);

    // 3. Sheep Market -> place 1 sheep as pet (default auto_animal_plan).
    let mut game_s = build_game(4);
    ensure_revealed(&mut game_s, RoundCard::SheepMarket);
    *game_s
        .public
        .animal_accumulations
        .entry(Space::SheepMarket)
        .or_insert(0) = 1;
    place_in_played(&mut game_s, 1, "A156");
    game_s.public.players[1].supply.food = 2;
    let tr_s = game_s
        .apply_with_plans(
            Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                }),
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("SheepMarket pauses for A156");
    assert!(matches!(tr_s, Transition::Paused(_)));
    game_s
        .resolve_pending_and_resume(PendingResolution::BuyOtherAccumulationGood {
            buy: true,
            animal_plan: None,
        })
        .expect("A156 sheep buy resolves");
    assert_eq!(game_s.public.players[1].animal_count(Animal::Sheep), 1);

    // 4. Pig Market -> cook immediately with Fireplace (pay 1 food, cook boar for +2 food -> net +1 food!).
    let mut game_p = build_game(4);
    ensure_revealed(&mut game_p, RoundCard::PigMarket);
    *game_p
        .public
        .animal_accumulations
        .entry(Space::PigMarket)
        .or_insert(0) = 1;
    place_in_played(&mut game_p, 1, "A156");
    game_p.public.players[1].supply.food = 2;
    game_p
        .public
        .improvement_market
        .retain(|i| *i != Improvement::Fireplace2);
    game_p.public.players[1]
        .improvements
        .push(Improvement::Fireplace2);
    let tr_p = game_p
        .apply_with_plans(
            Action {
                space: Space::PigMarket,
                detail: Detail::Animals(AnimalPlan {
                    animal: Animal::Boar,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                }),
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("PigMarket pauses for A156");
    assert!(matches!(tr_p, Transition::Paused(_)));
    game_p
        .resolve_pending_and_resume(PendingResolution::BuyOtherAccumulationGood {
            buy: true,
            animal_plan: Some(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![],
                pet: false,
                cook: 1,
                discard: 0,
            }),
        })
        .expect("A156 boar cook resolves");
    // Paid 1 food to P0, cooked 1 boar for 2 food -> 2 - 1 + 2 = 3 food.
    assert_eq!(game_p.public.players[1].supply.food, 3);
    assert_eq!(game_p.public.players[1].animal_count(Animal::Boar), 0);

    // 5. Non-matching space (Forest) & self-use do NOT trigger A156.
    let mut game_no = build_game(4);
    place_in_played(&mut game_no, 1, "A156");
    game_no.public.players[1].supply.food = 5;
    let tr_forest = game_no
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Forest must not trigger A156");
    assert_eq!(tr_forest, Transition::Completed);
    // Now P1 (owner) uses ReedBank themselves -> must not trigger A156.
    let tr_self = game_no
        .apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("owner using ReedBank must not trigger own A156");
    assert_eq!(tr_self, Transition::Completed);
}

// ============================================================================
// A158 台所の芸術家 (Culinary Artist, 4p)
// ============================================================================

#[test]
fn a158_exchanges_grain_sheep_or_vegetable_when_other_uses_traveling_players() {
    // 1. Grain -> +4 food.
    let mut game = build_game(4);
    place_in_played(&mut game, 1, "A158");
    game.public.players[1].supply.grain = 1;
    game.public.players[1].supply.food = 2;

    let tr = game
        .apply_with_plans(
            Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("TravelingPlayers pauses for A158");
    let Transition::Paused(pending) = tr else {
        panic!("expected pause for A158");
    };
    assert_eq!(pending.player, 1);
    assert!(matches!(
        pending.kind,
        PendingKind::CulinaryArtistExchange {
            can_grain: true,
            can_sheep: false,
            can_veg: false,
            ..
        }
    ));
    // Picking unavailable Sheep must fail validation.
    assert!(game
        .resolve_pending_and_resume(PendingResolution::CulinaryArtistExchange {
            choice: Some(CulinaryArtistOption::Sheep),
        })
        .is_err());
    let res = game
        .resolve_pending_and_resume(PendingResolution::CulinaryArtistExchange {
            choice: Some(CulinaryArtistOption::Grain),
        })
        .expect("A158 grain exchange resolves");
    assert_eq!(res, Transition::Completed);
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(game.public.players[1].supply.food, 6);

    // 2. Sheep -> +5 food.
    let mut game_s = build_game(4);
    place_in_played(&mut game_s, 1, "A158");
    game_s.public.players[1].pet = Some(Animal::Sheep);
    game_s.public.players[1].supply.food = 1;
    let tr_s = game_s
        .apply_with_plans(
            Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pauses for A158 sheep");
    assert!(matches!(tr_s, Transition::Paused(_)));
    game_s
        .resolve_pending_and_resume(PendingResolution::CulinaryArtistExchange {
            choice: Some(CulinaryArtistOption::Sheep),
        })
        .expect("A158 sheep exchange resolves");
    assert_eq!(game_s.public.players[1].animal_count(Animal::Sheep), 0);
    assert_eq!(game_s.public.players[1].supply.food, 6);

    // 3. Vegetable -> +7 food.
    let mut game_v = build_game(4);
    place_in_played(&mut game_v, 1, "A158");
    game_v.public.players[1].supply.vegetable = 1;
    game_v.public.players[1].supply.food = 0;
    let tr_v = game_v
        .apply_with_plans(
            Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pauses for A158 veg");
    assert!(matches!(tr_v, Transition::Paused(_)));
    game_v
        .resolve_pending_and_resume(PendingResolution::CulinaryArtistExchange {
            choice: Some(CulinaryArtistOption::Vegetable),
        })
        .expect("A158 veg exchange resolves");
    assert_eq!(game_v.public.players[1].supply.vegetable, 0);
    assert_eq!(game_v.public.players[1].supply.food, 7);

    // 4. Forest does NOT trigger A158; self-use of TravelingPlayers does NOT trigger A158.
    let mut game_no = build_game(4);
    place_in_played(&mut game_no, 1, "A158");
    game_no.public.players[1].supply.grain = 2;
    assert_eq!(
        game_no
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("Forest does not trigger A158"),
        Transition::Completed
    );
    assert_eq!(
        game_no
            .apply_with_plans(
                Action {
                    space: Space::TravelingPlayers,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("self-use of TravelingPlayers does not trigger A158"),
        Transition::Completed
    );
}

// ============================================================================
// A159 海の指物師 (Joiner of the Sea, 4p) & multi-card chaining with A156
// ============================================================================

#[test]
fn a159_fishing_gives_two_food_and_reed_bank_gives_three_food_and_chains_with_a156() {
    // 1. Fishing -> give 1 wood to actor, gain 2 food from general supply.
    let mut game = build_game(4);
    place_in_played(&mut game, 1, "A159");
    game.public.players[0].supply.wood = 0;
    game.public.players[1].supply.wood = 2;
    game.public.players[1].supply.food = 1;

    let tr = game
        .apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Fishing pauses for A159");
    let Transition::Paused(pending) = tr else {
        panic!("expected pause for A159 on Fishing");
    };
    assert_eq!(pending.player, 1);
    assert!(matches!(
        pending.kind,
        PendingKind::GiftGoodToActorForFood {
            actor: 0,
            gift_good: Good::Wood,
            gift_amount: 1,
            food_reward: 2,
            ..
        }
    ));
    game.resolve_pending_and_resume(PendingResolution::GiftGoodToActorForFood { give: true })
        .expect("A159 Fishing resolves");
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[1].supply.wood, 1);
    assert_eq!(game.public.players[1].supply.food, 3);

    // 2. Same owner holds BOTH A156 and A159 when P0 uses ReedBank ->
    //    pauses for A156 first, then pauses for A159 second!
    let mut game_chain = build_game(4);
    place_in_played(&mut game_chain, 1, "A156");
    place_in_played(&mut game_chain, 1, "A159");
    game_chain.public.players[0].supply.food = 0;
    game_chain.public.players[0].supply.wood = 0;
    game_chain.public.players[1].supply.food = 2;
    game_chain.public.players[1].supply.wood = 1;
    game_chain.public.players[1].supply.reed = 0;

    let tr1 = game_chain
        .apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("ReedBank pauses first for A156");
    let Transition::Paused(p1) = tr1 else {
        panic!("expected first pause for A156");
    };
    assert!(matches!(
        p1.kind,
        PendingKind::BuyOtherAccumulationGood {
            space: Space::ReedBank,
            ..
        }
    ));

    let tr2 = game_chain
        .resolve_pending_and_resume(PendingResolution::BuyOtherAccumulationGood {
            buy: true,
            animal_plan: None,
        })
        .expect("resolving A156 chains to A159");
    let Transition::Paused(p2) = tr2 else {
        panic!("expected second pause for A159 on same owner");
    };
    assert!(matches!(
        p2.kind,
        PendingKind::GiftGoodToActorForFood {
            food_reward: 3,
            ..
        }
    ));

    let tr3 = game_chain
        .resolve_pending_and_resume(PendingResolution::GiftGoodToActorForFood { give: true })
        .expect("resolving A159 completes the action");
    assert_eq!(tr3, Transition::Completed);
    // P0 received +1 food from A156 and +1 wood from A159.
    assert_eq!(game_chain.public.players[0].supply.food, 1);
    assert_eq!(game_chain.public.players[0].supply.wood, 1);
    // P1: food 2 - 1 (A156) + 3 (A159) = 4; wood 1 - 1 = 0; reed 0 + 1 = 1.
    assert_eq!(game_chain.public.players[1].supply.food, 4);
    assert_eq!(game_chain.public.players[1].supply.wood, 0);
    assert_eq!(game_chain.public.players[1].supply.reed, 1);
    game_chain
        .validate()
        .expect("state valid after A156+A159 chain");

    // 3. ClayPit does NOT trigger A159.
    let mut game_no = build_game(4);
    place_in_played(&mut game_no, 1, "A159");
    game_no.public.players[1].supply.wood = 2;
    assert_eq!(
        game_no
            .apply_with_plans(
                Action {
                    space: Space::ClayPit,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("ClayPit must not trigger A159"),
        Transition::Completed
    );
}

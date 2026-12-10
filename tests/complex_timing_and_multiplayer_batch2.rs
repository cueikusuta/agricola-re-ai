//! End-to-end scenario tests for complex multiplayer and timing cards (batch 2):
//! - C038 キリスト教 (Christianity, 2-4p minor improvement, 2 VP, prereq: exactly 1 sheep)
//! - B075 木工作業場 (Wood Workshop, 2-4p minor improvement, 0 VP, cost: 1 clay, prereq: 1 occ)
//! - B109 紙すき (Paper Maker, 2-4p occupation, 0 VP)
//! - B158 森林地区管理 (District Manager, 4p occupation, 0 VP)
//! - D017 ドリル鍬 (Drill Harrow, 2-4p minor improvement, 0 VP, cost: 1 wood)

use agricola_re_ai::cards::{
    verified_complex_other_player_and_timing_cards,
    verified_complex_timing_and_multiplayer_batch2_cards, CardDefinition, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, RoundCard, Space, Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

fn build_game_with_batch2(players: usize, extra_cards: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_complex_timing_and_multiplayer_batch2_cards(players);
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
        seed: 77,
        additional_action_space_enabled: false,
        players,
    };
    let mut g =
        Game::with_cards(cfg, CardSet { definitions }).expect("valid game with batch 2 cards");
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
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

// ============================================================================
// Registry & player-count eligibility
// ============================================================================

#[test]
fn batch2_registry_eligibility_matches_player_counts() {
    let reg = build_default_registry().expect("default registry builds");
    for players in [2usize, 3] {
        let ids: Vec<String> = verified_complex_timing_and_multiplayer_batch2_cards(players)
            .into_iter()
            .map(|c| c.id)
            .collect();
        for id in ["C038", "B075", "B109", "D017"] {
            assert!(ids.contains(&id.to_string()), "{id} missing at {players}p");
        }
        assert!(
            !ids.contains(&"B158".to_string()),
            "B158 is 4p-only and must not appear at {players}p"
        );
    }

    let four: Vec<String> = verified_complex_timing_and_multiplayer_batch2_cards(4)
        .into_iter()
        .map(|c| c.id)
        .collect();
    for id in ["C038", "B075", "B109", "D017", "B158"] {
        assert!(four.contains(&id.to_string()), "{id} missing at 4p");
        assert!(
            reg.get_by_external(id).is_some(),
            "{id} missing from default registry"
        );
    }
}

// ============================================================================
// C038 キリスト教 (Christianity)
// ============================================================================

#[test]
fn c038_requires_exact_one_sheep_and_gives_all_other_players_one_food() {
    // 0 sheep -> rejected
    let mut g0 = build_game_with_batch2(4, vec![]);
    place_in_hand(&mut g0, 0, "C038");
    g0.public.players[0].pet = None;
    let err0 = g0.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C038".into(),
        },
    });
    assert!(err0.is_err(), "C038 must be rejected with 0 sheep");

    // 2 sheep -> rejected (prerequisite is EXACTLY 1 sheep, not >= 1)
    let mut g2 = build_game_with_batch2(4, vec![]);
    place_in_hand(&mut g2, 0, "C038");
    g2.public.players[0].pet = Some(Animal::Sheep);
    g2.public.players[0].farm[2].stable = true;
    g2.public.players[0].farm[2].stable_animal = Some(Animal::Sheep);
    assert_eq!(g2.public.players[0].animal_count(Animal::Sheep), 2);
    let err2 = g2.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C038".into(),
        },
    });
    assert!(err2.is_err(), "C038 must be rejected with 2 sheep");

    // Exactly 1 sheep -> succeeds; all other 3 players gain +1 food, owner gains 0 food and +2 VP
    let mut g1 = build_game_with_batch2(4, vec![]);
    place_in_hand(&mut g1, 0, "C038");
    g1.public.players[0].pet = Some(Animal::Sheep);
    let food_before: Vec<u32> = g1.public.players.iter().map(|p| p.supply.food).collect();

    g1.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C038".into(),
        },
    })
    .expect("C038 plays legally with exactly 1 sheep");

    assert!(g1.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "C038"));
    assert_eq!(g1.public.players[0].card_points, 2);
    assert_eq!(
        g1.public.players[0].supply.food, food_before[0],
        "owner must not receive the other-players food"
    );
    for other in 1..4 {
        assert_eq!(
            g1.public.players[other].supply.food,
            food_before[other] + 1,
            "player {other} must gain 1 food when C038 is played"
        );
    }
    g1.validate().expect("state valid after C038");
}

// ============================================================================
// B075 木工作業場 (Wood Workshop)
// ============================================================================

#[test]
fn b075_grants_one_wood_before_minor_and_major_improvements_and_not_for_self() {
    let wood_minor = CardDefinition {
        use_limit: None,
        id: "TEST_WOOD_MINOR".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut game = build_game_with_batch2(2, vec![wood_minor]);
    ensure_revealed(&mut game, RoundCard::MajorImprovement);

    // Playing B075 requires 1 occupation and 1 clay, and must NOT grant 1 wood to itself.
    place_in_played(&mut game, 0, "TEST_O_0");
    place_in_hand(&mut game, 0, "B075");
    place_in_hand(&mut game, 0, "TEST_WOOD_MINOR");
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.wood = 0;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B075".into(),
        },
    })
    .expect("B075 plays with 1 occupation and 1 clay");
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "playing B075 itself must not trigger B075's pre-improvement wood gain"
    );

    // P1 takes a dummy space so turn returns to P0
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("P1 DayLaborer");

    // P0 has 0 wood, but B075 grants 1 wood BEFORE paying for TEST_WOOD_MINOR (cost 1 wood)!
    assert_eq!(game.public.players[0].supply.wood, 0);
    let hints = game.detail_hints(Space::MajorImprovement);
    assert!(
        hints.minors.contains(&"TEST_WOOD_MINOR".to_string()),
        "B075 must make 1-wood minor improvement playable with 0 wood in supply"
    );

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "TEST_WOOD_MINOR".into(),
        },
    })
    .expect("1-wood minor succeeds with 0 wood via B075");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "TEST_WOOD_MINOR"));

    // Next test: Major Improvement Joinery (cost: 2 wood, 2 stone) with only 1 wood + 2 stone!
    let mut game2 = build_game_with_batch2(2, vec![]);
    ensure_revealed(&mut game2, RoundCard::MajorImprovement);
    place_in_played(&mut game2, 0, "B075");
    game2.public.players[0].supply.wood = 1;
    game2.public.players[0].supply.stone = 2;

    assert!(
        game2.legal_spaces().contains(&Space::MajorImprovement),
        "B075 must unlock MajorImprovement for Joinery with 1 wood + 2 stone"
    );
    let hints2 = game2.detail_hints(Space::MajorImprovement);
    assert!(
        hints2.improvements.contains(&Improvement::Joinery),
        "Joinery must be listed as affordable with 1 wood + 2 stone + B075"
    );
    game2
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        })
        .expect("Joinery succeeds with 1 wood + 2 stone via B075");
    assert_eq!(game2.public.players[0].supply.wood, 0);
    assert_eq!(game2.public.players[0].supply.stone, 0);
    assert!(game2.public.players[0]
        .improvements
        .contains(&Improvement::Joinery));
    game2
        .validate()
        .expect("state valid after B075 major build");
}

// ============================================================================
// B109 紙すき (Paper Maker)
// ============================================================================

#[test]
fn b109_optional_wood_to_food_before_subsequent_occupations_funds_fee() {
    // 1) Playing B109 as 1st occupation does NOT trigger itself
    let mut game = build_game_with_batch2(2, vec![]);
    place_in_hand(&mut game, 0, "B109");
    place_in_hand(&mut game, 0, "TEST_O_0");
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;

    let tr = game
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B109".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("playing B109 succeeds without pausing");
    assert!(
        matches!(tr, Transition::Completed),
        "playing B109 itself must not trigger B109"
    );
    assert_eq!(game.public.players[0].supply.wood, 1);

    // 2) With B109 + 1 other occupation (2 occupations total), 0 food, 1 wood:
    // Lessons (fee 1 food) is legal via B109, pauses for optional exchange,
    // accepting pays 1 wood -> gains 2 food -> pays 1 food fee -> net 1 food!
    let mut g2 = build_game_with_batch2(2, vec![]);
    place_in_played(&mut g2, 0, "B109");
    place_in_played(&mut g2, 0, "TEST_O_0");
    place_in_hand(&mut g2, 0, "TEST_O_1");
    g2.public.players[0].supply.wood = 1;
    g2.public.players[0].supply.food = 0;

    assert!(
        g2.legal_spaces().contains(&Space::Lessons),
        "B109 must unlock Lessons when player has 0 food and 1 wood"
    );
    let tr2 = g2
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "TEST_O_1".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Lessons pauses for B109");
    let Transition::Paused(decision) = tr2 else {
        panic!("expected B109 pause before Lessons");
    };
    assert_eq!(decision.player, 0);
    match &decision.kind {
        PendingKind::BeforeWorkerExchange {
            source_card,
            pay_good,
            pay_amount,
            gain_good,
            gain_amount,
            auto_take,
        } => {
            assert_eq!(source_card, "B109");
            assert_eq!(*pay_good, Good::Wood);
            assert_eq!(*pay_amount, 1);
            assert_eq!(*gain_good, Good::Food);
            assert_eq!(*gain_amount, 2); // 2 occupations already in play BEFORE TEST_O_1
            assert!(*auto_take);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let resumed = g2
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
        .expect("accepting B109 funds Lessons fee");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(g2.public.players[0].supply.wood, 0);
    assert_eq!(g2.public.players[0].supply.food, 1); // +2 from B109, -1 Lessons fee
    assert!(g2.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "TEST_O_1"));
    g2.validate().expect("state valid after B109");

    // 3) Declining B109 when player already has food keeps wood intact
    let mut g3 = build_game_with_batch2(2, vec![]);
    place_in_played(&mut g3, 0, "B109");
    place_in_hand(&mut g3, 0, "TEST_O_1");
    g3.public.players[0].supply.wood = 2;
    g3.public.players[0].supply.food = 3;

    let tr3 = g3
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "TEST_O_1".into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Lessons pauses for B109 decline test");
    assert!(matches!(tr3, Transition::Paused(_)));
    let res3 = g3
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
        .expect("declining B109 pays Lessons from existing food");
    assert!(matches!(res3, Transition::Completed));
    assert_eq!(g3.public.players[0].supply.wood, 2);
    assert_eq!(g3.public.players[0].supply.food, 2);
}

// ============================================================================
// B158 森林地区管理 (District Manager, 4p)
// ============================================================================

#[test]
fn b158_grants_five_food_at_work_phase_end_only_when_owner_used_both_forest_and_grove() {
    // Round 4 (harvest round!): P0 has B158, 0 food, 2 family (needs 4 food in harvest).
    // P0 uses Forest AND Grove -> gains 5 food at end of work phase BEFORE harvest ->
    // feeds 4 food with 0 begging and ends with 1 food!
    let mut g = build_game_with_batch2(4, vec![]);
    advance_to_round(&mut g, 4);
    place_in_played(&mut g, 0, "B158");
    for p in &mut g.public.players {
        p.supply.food = 4;
    }
    g.public.players[0].supply.food = 0;

    // 4 players x 2 workers = 8 placements; P0 takes Forest and Grove.
    let moves = [
        Space::Forest,     // P0 #1
        Space::ClayPit,    // P1 #1
        Space::ReedBank,   // P2 #1
        Space::Fishing,    // P3 #1
        Space::Grove,      // P0 #2
        Space::Copse,      // P1 #2
        Space::Hollow,     // P2 #2
        Space::DayLaborer, // P3 #2 (ends round 4 work phase + harvest!)
    ];
    for sp in moves {
        g.apply(Action {
            space: sp,
            detail: Detail::None,
        })
        .unwrap_or_else(|e| panic!("move {sp:?} failed: {e}"));
    }

    assert_eq!(g.public.round, 5);
    assert_eq!(
        g.public.players[0].begging, 0,
        "B158's 5 food at work phase end must feed P0's 2-person family in round 4 harvest"
    );
    assert_eq!(g.public.players[0].supply.food, 1); // 0 + 5 - 4 = 1
    g.validate().expect("state valid after B158 harvest");

    // Negative case: P0 uses Forest, P1 uses Grove -> B158 must NOT trigger.
    let mut g_neg = build_game_with_batch2(4, vec![]);
    place_in_played(&mut g_neg, 0, "B158");
    g_neg.public.players[0].supply.food = 0;

    let neg_moves = [
        Space::Forest,     // P0 #1
        Space::Grove,      // P1 #1 (blocks P0!)
        Space::ClayPit,    // P2 #1
        Space::ReedBank,   // P3 #1
        Space::Copse,      // P0 #2
        Space::Fishing,    // P1 #2
        Space::Hollow,     // P2 #2
        Space::DayLaborer, // P3 #2 (ends round 1)
    ];
    for sp in neg_moves {
        g_neg
            .apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap_or_else(|e| panic!("neg move {sp:?} failed: {e}"));
    }
    assert_eq!(g_neg.public.round, 2);
    assert_eq!(
        g_neg.public.players[0].supply.food, 0,
        "B158 must not grant food when another player used Grove"
    );
}

// ============================================================================
// D017 ドリル鍬 (Drill Harrow)
// ============================================================================

#[test]
fn d017_plows_before_unconditional_sow_and_composes_with_other_player_a132() {
    // 1) P0 has D017, 3 food, 1 grain, 0 fields!
    // GrainUtilization is legal because D017 can plow cell 2 before sowing into cell 2!
    let mut extra = verified_complex_other_player_and_timing_cards(3);
    extra.retain(|c| c.id == "A132");
    let mut g = build_game_with_batch2(3, extra);
    ensure_revealed(&mut g, RoundCard::GrainUtilization);
    place_in_played(&mut g, 0, "D017");
    place_in_played(&mut g, 1, "A132"); // other player also triggers before unconditional Sow!
    g.public.players[0].supply.food = 3;
    g.public.players[0].supply.grain = 1;
    g.public.players[1].supply.grain = 1;

    assert!(
        g.legal_spaces().contains(&Space::GrainUtilization),
        "D017 must unlock GrainUtilization when player has 0 fields, >=3 food, and grain"
    );

    let tr1 = g
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("GrainUtilization pauses for D017");
    let Transition::Paused(d1) = tr1 else {
        panic!("expected D017 pause");
    };
    assert_eq!(d1.player, 0);
    assert!(matches!(
        d1.kind,
        PendingKind::BeforeSowOptionalPlow {
            pay_good: Good::Food,
            pay_amount: 3,
            ..
        }
    ));

    // Accept D017 plowing cell 2 -> next pauses for P1's A132!
    let tr2 = g
        .resolve_pending_and_resume(PendingResolution::BeforeSowOptionalPlow { cell: Some(2) })
        .expect("D017 plow succeeds and advances to P1 A132");
    let Transition::Paused(d2) = tr2 else {
        panic!("expected P1 A132 pause after D017");
    };
    assert_eq!(d2.player, 1);
    assert!(matches!(
        d2.kind,
        PendingKind::BeforeOtherPlayerSowGift { .. }
    ));

    // P1 gives 1 grain for +1 bonus point -> P0 sows into newly plowed cell 2!
    let tr3 = g
        .resolve_pending_and_resume(PendingResolution::BeforeOtherPlayerSowGift { give: true })
        .expect("A132 gift resolves and P0 sows into cell 2");
    assert!(matches!(tr3, Transition::Completed));
    assert_eq!(g.public.players[0].supply.food, 0); // paid 3 food for D017
    assert_eq!(g.public.players[0].supply.grain, 1); // 1 start + 1 from A132 - 1 sowed
    assert_eq!(g.public.players[1].bonus_points, 1);
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    g.validate().expect("state valid after D017 + A132");

    // 2) Declining D017 keeps food and plows nothing; baking-only does NOT trigger D017
    let mut g_dec = build_game_with_batch2(2, vec![]);
    ensure_revealed(&mut g_dec, RoundCard::GrainUtilization);
    place_in_played(&mut g_dec, 0, "D017");
    g_dec.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g_dec.public.players[0].supply.food = 4;
    g_dec.public.players[0].supply.grain = 1;

    let tr_dec = g_dec
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("pauses for D017 decline");
    assert!(matches!(tr_dec, Transition::Paused(_)));
    let res_dec = g_dec
        .resolve_pending_and_resume(PendingResolution::BeforeSowOptionalPlow { cell: None })
        .expect("declining D017 still sows existing field");
    assert!(matches!(res_dec, Transition::Completed));
    assert_eq!(g_dec.public.players[0].supply.food, 4);
    assert_eq!(g_dec.public.players[0].fields(), 1);

    // Baking only (no sow plantings) must NOT trigger D017
    let mut g_bake = build_game_with_batch2(2, vec![]);
    ensure_revealed(&mut g_bake, RoundCard::GrainUtilization);
    place_in_played(&mut g_bake, 0, "D017");
    g_bake.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    g_bake.public.players[0].supply.food = 4;
    g_bake.public.players[0].supply.grain = 1;

    let tr_bake = g_bake
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("bake-only completes without D017 pause");
    assert!(
        matches!(tr_bake, Transition::Completed),
        "D017 must not trigger when GrainUtilization only bakes bread"
    );
    assert_eq!(g_bake.public.players[0].fields(), 0);
}

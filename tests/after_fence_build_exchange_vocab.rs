use std::collections::BTreeMap;

use agricola_re_ai::card_events::apply_after_worker_optional_decision;
use agricola_re_ai::cards::CardEffect;
use agricola_re_ai::model::{
    pasture_border, validate_player_state, Good, Pasture, Player, Space, Tile,
};
use agricola_re_ai::pending::{PendingDecision, PendingKind};

#[test]
fn fence_payment_ledger_tracks_budget_and_enforces_15_fence_limit() {
    let mut player = Player::new(0, 3);
    assert_eq!(player.fences_paid, 0);
    assert_eq!(player.fence_budget_used(), 0);
    assert_eq!(player.fence_materials_remaining(), 15);

    // Zero fences_paid is omitted from serialization to keep LOG_VERSION=5 hashes stable.
    let serialized_zero = serde_json::to_string(&player).expect("serialize player");
    assert!(!serialized_zero.contains("fences_paid"));

    // Place 4 fences on the farm, then pay 2 fence materials to a card.
    player.farm[1].tile = Tile::Pasture { id: 1 };
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![1],
        animal: None,
        quantity: 0,
    });
    player.fences = pasture_border(&[1]);
    assert_eq!(player.fence_budget_used(), 4);
    assert_eq!(player.fence_materials_remaining(), 11);

    player
        .pay_fence_materials(2)
        .expect("pay 2 fence materials");
    assert_eq!(player.fences_paid, 2);
    assert_eq!(player.fence_budget_used(), 6);
    assert_eq!(player.fence_materials_remaining(), 9);
    assert!(validate_player_state(&[2], &[0], 0, &player).is_ok());

    // Paying more than remaining fails cleanly without mutating state.
    assert!(player.pay_fence_materials(10).is_err());
    assert_eq!(player.fences_paid, 2);

    // Paying the exact remaining 9 reaches 15 and still passes validation.
    player
        .pay_fence_materials(9)
        .expect("pay remaining 9 fence materials");
    assert_eq!(player.fence_budget_used(), 15);
    assert_eq!(player.fence_materials_remaining(), 0);
    assert!(validate_player_state(&[2], &[0], 0, &player).is_ok());

    // Exceeding 15 combined fences + fences_paid fails validate_player_state.
    player.fences_paid += 1;
    assert!(validate_player_state(&[2], &[0], 0, &player).is_err());
}

#[test]
fn after_fence_build_exchange_effect_metadata_and_optional_decision_resolution() {
    let effect = CardEffect::AfterFenceBuildExchange {
        wood_amount: 1,
        fence_amount: 1,
        food_amount: 2,
        points: 1,
    };
    assert_eq!(effect.public_tag(), "after_fence_build_exchange");

    let mut player = Player::new(0, 0);
    player.supply.wood = 3;
    player.fences.insert((0, 0));
    player.fences.insert((0, 1));
    player.fences.insert((1, 0));
    player.fences.insert((1, 1));

    let pending = PendingDecision::new(
        0,
        0,
        PendingKind::Custom {
            source_card: "TEST_AFBE".to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": "TEST_AFBE",
                "space": Space::Fencing,
                "action": "after_fence_build_exchange",
                "cost_good": Good::Wood,
                "cost_amount": 1,
                "fence_amount": 1,
                "food_amount": 2,
                "points": 1,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );

    let mut delayed_well = BTreeMap::new();
    let mut well_food_schedule = BTreeMap::new();

    // Declining leaves resources, fences_paid, and bonus_points unchanged.
    let mut declined = player.clone();
    apply_after_worker_optional_decision(
        &pending,
        &mut declined,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        false,
    )
    .expect("decline decision");
    assert_eq!(declined.supply.wood, 3);
    assert_eq!(declined.supply.food, 0);
    assert_eq!(declined.fences_paid, 0);
    assert_eq!(declined.bonus_points, 0);

    // Confirming pays 1 wood + 1 fence material and grants 2 food + 1 bonus point.
    apply_after_worker_optional_decision(
        &pending,
        &mut player,
        &mut delayed_well,
        &mut well_food_schedule,
        None,
        1,
        true,
    )
    .expect("confirm decision");
    assert_eq!(player.supply.wood, 2);
    assert_eq!(player.supply.food, 2);
    assert_eq!(player.fences_paid, 1);
    assert_eq!(player.fence_materials_remaining(), 10);
    assert_eq!(player.bonus_points, 1);
}

#[path = "card_scenarios/harness.rs"]
mod harness;

#[test]
fn physical_and_substituted_fences_share_the_reserve_limit() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::{CostSubstitutionEntry, CostSubstitutionPlan, RoundCard};
    use harness::Scenario;

    for clay in [false, true] {
        for (paid, allowed) in [(10, true), (11, true), (12, false)] {
            let mut s = Scenario::new(2);
            s.reveal_round_card(RoundCard::Fencing);
            if clay {
                s.give_hand_card(0, "A016")
                    .set_good(0, Good::Clay, 3)
                    .set_good(0, Good::Wood, 0);
                s.play_minor("A016").unwrap();
                s.apply(Space::DayLaborer, Detail::None).unwrap();
            } else {
                s.set_good(0, Good::Wood, 4);
            }
            s.game.public.players[0].pay_fence_materials(paid).unwrap();
            let before = s.game.save_json().unwrap();
            let fence = Detail::Fence {
                pastures: vec![vec![1]],
            };
            let detail = if clay {
                Detail::WithCostSubstitution {
                    detail: Box::new(fence),
                    plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                        material_from: Good::Wood,
                        material_to: Good::Clay,
                        amount: 4,
                    }]),
                }
            } else {
                fence
            };
            let action = Action {
                space: Space::Fencing,
                detail,
            };
            assert_eq!(
                s.game.fence_hints().proposals.is_empty(),
                !allowed,
                "paid={paid} clay={clay}"
            );
            assert_eq!(s.game.validate_action(&action).is_ok(), allowed);
            assert_eq!(s.game.apply(action).is_ok(), allowed);
            if allowed {
                let p = s.player(0);
                assert_eq!(p.fences.len(), 4);
                assert_eq!(p.fences_paid, paid);
                assert_eq!(p.fence_budget_used(), paid as usize + 4);
            } else {
                assert_eq!(s.game.save_json().unwrap(), before);
            }
        }
    }
}

#[test]
fn rebuilds_and_card_storage_share_the_remaining_personal_reserve() {
    use agricola_re_ai::card_storage::CardStorageState;
    use agricola_re_ai::farm_accum_vocab_ops::rebuild_fences;
    use harness::Scenario;

    let mut s = Scenario::new(2);
    s.game.public.players[0].pay_fence_materials(10).unwrap();
    let mut storage = CardStorageState::default();
    assert_eq!(
        storage.place_fences_from_personal_reserve(s.player(0), 2, 9),
        3
    );
    let before = s.game.save_json().unwrap();
    assert!(rebuild_fences(&mut s.game, 0, &[vec![1, 2]], 9, true).is_err());
    assert_eq!(s.game.save_json().unwrap(), before);
    assert!(rebuild_fences(&mut s.game, 0, &[vec![1]], 9, true).is_ok());
    assert_eq!(s.player(0).fence_materials_remaining(), 1);
}

#[test]
fn real_fence_exchange_is_optional_and_replays_exactly() {
    use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set};

    for set in [
        card_set_for_game(2, true),
        verified_basic_card_set(2).unwrap(),
    ] {
        check_fence_exchange_replay(set);
    }
}

fn check_fence_exchange_replay(mut set: agricola_re_ai::cards::CardSet) {
    use agricola_re_ai::cards::{CardDefinition, CardKind, PostPlayDestination};
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use agricola_re_ai::{Config, Game};
    const TEST: &str = "TEST_AFBE";

    set.definitions.push(CardDefinition {
        use_limit: None,
        id: TEST.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterFenceBuildExchange {
            wood_amount: 1,
            fence_amount: 1,
            food_amount: 2,
            points: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    });
    let mut hands = vec![vec![TEST.to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut rest = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != TEST);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = 7 - usize::from(kind == CardKind::MinorImprovement && seat == 0);
            hand.extend(rest.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let take = |space| Action {
        space,
        detail: Detail::None,
    };
    g.apply(take(Space::Forest)).unwrap();
    g.apply(take(Space::Fishing)).unwrap();
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: TEST.to_owned(),
        },
    })
    .unwrap();
    g.apply(take(Space::DayLaborer)).unwrap();
    for _ in 2..=3 {
        for space in [
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
            Space::DayLaborer,
        ] {
            g.apply(take(space)).unwrap();
        }
    }
    assert_eq!(g.public.round, 4);
    assert_eq!(g.public.players[0].fences_paid, 0);
    let before = g.save_json().unwrap();
    assert_eq!(
        Game::load_json(&before).unwrap().save_json().unwrap(),
        before
    );
    let Transition::Paused(pending) = g
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![1, 2, 3]],
            },
        })
        .unwrap()
    else {
        panic!("no optional exchange")
    };
    assert_eq!(pending.player, 0);
    let PendingKind::Custom { source_card, .. } = pending.kind else {
        panic!("not a fence exchange")
    };
    assert_eq!(source_card, TEST);
    let paused = g.save_json().unwrap();
    let food = g.public.players[0].supply.food;
    let wood = g.public.players[0].supply.wood;
    let opponent = g.public.players[1].clone();
    for accept in [false, true] {
        let mut replay = Game::load_json(&paused).unwrap();
        replay
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":accept}),
            })
            .unwrap();
        let p = &replay.public.players[0];
        assert_eq!(p.fences.len(), 8);
        assert_eq!(p.fences_paid, u32::from(accept));
        assert_eq!(p.supply.wood, wood - u32::from(accept));
        assert_eq!(p.supply.food, food + 2 * u32::from(accept));
        assert_eq!(p.bonus_points, i32::from(accept));
        assert_eq!(replay.public.players[1], opponent);
        let after = replay.save_json().unwrap();
        assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);

        // A second real build must offer a new exchange regardless of the
        // first answer, while resource collection between builds must not.
        for space in [
            Space::Fishing,
            Space::Forest,
            Space::DayLaborer,
            Space::Forest,
            Space::Fishing,
        ] {
            replay.apply(take(space)).unwrap();
            assert!(replay.pending().is_none());
        }
        assert_eq!(replay.public.round, 5);
        let before_second = replay.save_json().unwrap();
        let Transition::Paused(second) = replay
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![1, 2, 3], vec![4]],
                },
            })
            .unwrap()
        else {
            panic!("the second fence build must offer its own exchange")
        };
        assert_eq!(second.player, 0);
        assert!(matches!(second.kind,
            PendingKind::Custom { ref source_card, .. } if source_card == TEST));
        let second_pause = replay.save_json().unwrap();
        let second_player = replay.public.players[0].clone();
        let other_player = replay.public.players[1].clone();
        for accept_second in [false, true] {
            let mut second_replay = Game::load_json(&second_pause).unwrap();
            second_replay
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":accept_second}),
                })
                .unwrap();
            let player = &second_replay.public.players[0];
            assert_eq!(player.fences.len(), 11);
            assert_eq!(
                player.fences_paid,
                u32::from(accept) + u32::from(accept_second)
            );
            assert_eq!(
                player.supply.wood,
                second_player.supply.wood - u32::from(accept_second)
            );
            assert_eq!(
                player.supply.food,
                second_player.supply.food + 2 * u32::from(accept_second)
            );
            assert_eq!(
                player.bonus_points,
                i32::from(accept) + i32::from(accept_second)
            );
            assert_eq!(second_replay.public.players[1], other_player);
            let save = second_replay.save_json().unwrap();
            assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        }
        assert_eq!(
            Game::load_json(&before_second)
                .unwrap()
                .save_json()
                .unwrap(),
            before_second
        );
    }
}

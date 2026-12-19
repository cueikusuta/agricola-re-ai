use agricola_re_ai::engine::{GrantedFencePlan, GrantedFencePricing, PastureOccupancy};
use agricola_re_ai::model::{Good, Player, Tile};

fn plan(pastures: Vec<Vec<usize>>) -> GrantedFencePlan {
    GrantedFencePlan {
        pastures,
        occupancy: None,
        substitution: None,
    }
}

#[test]
fn granted_fence_field_discount_exists_only_for_the_single_grant() {
    let mut p = Player::new(0, 0);
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.supply.wood = 7;
    let first = plan(vec![vec![1]]);
    let mut normal = p.clone();
    assert!(GrantedFencePricing::Normal
        .settle(&mut normal, Some(&first))
        .unwrap());
    assert_eq!(normal.supply.wood, 3);
    assert!(GrantedFencePricing::FreeNewFieldEdges
        .settle(&mut p, Some(&first))
        .unwrap());
    assert_eq!(p.supply.wood, 4);
    assert_eq!(p.fences, normal.fences);
    assert!(!p.free_field_fences_once);
    // Split a connected two-cell extension from the present pasture.
    // Cell 6 shares one edge with old cell 1 but not with field 2.
    assert!(GrantedFencePricing::Normal
        .settle(&mut p, Some(&plan(vec![vec![6]])))
        .unwrap());
    assert_eq!(p.supply.wood, 1);
}

#[test]
fn granted_fence_decline_and_late_invalid_plan_keep_everything() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 5;
    let before = p.clone();
    assert!(!GrantedFencePricing::FreeNewFieldEdges
        .settle(&mut p, None)
        .unwrap());
    assert_eq!(p, before);
    let mut invalid = plan(vec![vec![1]]);
    invalid.occupancy = Some(vec![PastureOccupancy {
        animal: None,
        quantity: 1,
    }]);
    let error = GrantedFencePricing::FreeNewFieldEdges
        .settle(&mut p, Some(&invalid))
        .unwrap_err();
    assert!(error.contains("occupancy"), "{error}");
    assert_eq!(p, before);
}

#[test]
fn granted_fence_keeps_owner_selected_shapes_and_normal_cost_substitutions() {
    let mut p = Player::new(0, 0);
    p.supply.wood = 5;
    p.supply.clay = 2;
    p.cost_substitutions
        .push(agricola_re_ai::model::CostSubstitutionRule {
            scope: agricola_re_ai::model::CostSubstitutionScope::FenceBuilding,
            material_from: Good::Wood,
            material_to: Good::Clay,
            max_per_action: None,
        });
    let mut two = plan(vec![vec![1, 2], vec![3]]);
    two.substitution = Some(agricola_re_ai::model::CostSubstitutionPlan::new(vec![
        agricola_re_ai::model::CostSubstitutionEntry {
            material_from: Good::Wood,
            material_to: Good::Clay,
            amount: 2,
        },
    ]));
    // The regions require nine segments (6 + 4 minus their shared edge).
    // Too little ordinary wood must not burn either material.
    let before = p.clone();
    assert!(GrantedFencePricing::Normal
        .settle(&mut p, Some(&two))
        .is_err());
    assert_eq!(p, before);
    p.supply.wood = 7;
    assert!(GrantedFencePricing::Normal
        .settle(&mut p, Some(&two))
        .unwrap());
    assert_eq!(p.fences.len(), 9);
    assert_eq!(p.pastures.len(), 2);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
}

const GRANT_CARD: &str = "Z2248";

fn game_before_card_play(
    pricing: &[GrantedFencePricing],
    extra_wood: bool,
) -> agricola_re_ai::Game {
    fence_test_game(pricing, extra_wood, false)
}

fn fence_test_game(
    pricing: &[GrantedFencePricing],
    extra_wood: bool,
    with_a068: bool,
) -> agricola_re_ai::Game {
    use agricola_re_ai::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
    };
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Space;

    let mut cards = card_set_for_game(2, true);
    assert!(cards.definition(GRANT_CARD).is_none());
    cards.definitions.push(CardDefinition {
        id: GRANT_CARD.into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: pricing
            .iter()
            .map(|pricing| CardEffect::OnPlayOptionalFence { pricing: *pricing })
            .collect(),
    });
    let mut hands = [vec![GRANT_CARD.to_owned()], Vec::new()];
    if with_a068 {
        assert!(cards.definition("A068").is_some());
        hands[0].push("A068".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = cards.definitions.iter().filter(|card| {
            card.kind == kind && card.id != GRANT_CARD && (!with_a068 || card.id != "A068")
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let supplied = if seat == 0 && kind == CardKind::MinorImprovement {
                1 + usize::from(with_a068)
            } else {
                0
            };
            let needed = 7 - supplied;
            hand.extend(definitions.by_ref().take(needed).map(|c| c.id.clone()));
        }
    }
    let mut game = agricola_re_ai::Game::with_cards_and_hands_with_start_player(
        agricola_re_ai::Config {
            players: 2,
            ..Default::default()
        },
        cards,
        Vec::from(hands),
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    if extra_wood {
        for space in [Space::Forest, Space::Fishing] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    game
}

fn buy_grant() -> agricola_re_ai::engine::Action {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Space;

    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: GRANT_CARD.into(),
        },
    }
}

#[test]
fn granted_fencing_is_optional_after_actual_card_play_and_replays() {
    use agricola_re_ai::model::Space;
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use agricola_re_ai::Game;

    let initial = game_before_card_play(&[GrantedFencePricing::FreeNewFieldEdges], false);
    let mut game = initial.clone();
    let count = game.public.workers_placed[0];
    let wood = game.public.players[0].supply.wood;
    assert_eq!(wood, 3);
    let Transition::Paused(offer) = game.apply_with_decisions(buy_grant()).unwrap() else {
        panic!("playing the grant card must offer immediate fencing");
    };
    assert!(matches!(
        offer.kind,
        PendingKind::GrantedFence { source_card, pricing: GrantedFencePricing::FreeNewFieldEdges }
            if source_card == GRANT_CARD
    ));
    let paused = game.save_json().unwrap();
    let mut resumed = Game::load_json(&paused).unwrap();
    assert!(resumed
        .resolve_pending_and_resume(PendingResolution::GrantedFence {
            plan: Some(plan(vec![vec![2]])), // the actual field cannot be fenced
        })
        .is_err());
    assert_eq!(resumed.save_json().unwrap(), paused);
    assert!(matches!(
        resumed
            .resolve_pending_and_resume(PendingResolution::GrantedFence {
                plan: Some(plan(vec![vec![1]])),
            })
            .unwrap(),
        Transition::Completed
    ));
    assert!(resumed.public.used.contains(&Space::MeetingPlace));
    assert!(!resumed.public.used.contains(&Space::Fencing));
    assert_eq!(resumed.public.workers_placed[0], count + 1);
    assert_eq!(resumed.public.players[0].fences.len(), 4);
    assert_eq!(resumed.public.players[0].supply.wood, 0);
    let done = resumed.save_json().unwrap();
    assert_eq!(Game::load_json(&done).unwrap().save_json().unwrap(), done);
    assert!(resumed
        .resolve_pending_and_resume(PendingResolution::GrantedFence { plan: None })
        .is_err());
    assert_eq!(resumed.save_json().unwrap(), done);

    let mut declined = Game::load_json(&paused).unwrap();
    assert!(matches!(
        declined
            .resolve_pending_and_resume(PendingResolution::GrantedFence { plan: None })
            .unwrap(),
        Transition::Completed
    ));
    assert_eq!(declined.public.players[0].supply.wood, wood);
    assert!(declined.public.players[0].fences.is_empty());
    assert!(!declined.public.players[0].free_field_fences_once);
    let mut headless = initial;
    headless.apply(buy_grant()).unwrap();
    assert_eq!(headless.state_hash(), declined.state_hash());
}

#[test]
fn granted_fencing_resumes_the_next_offer_only_once() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use agricola_re_ai::Game;

    let mut game = game_before_card_play(
        &[
            GrantedFencePricing::FreeNewFieldEdges,
            GrantedFencePricing::Normal,
        ],
        true,
    );
    let Transition::Paused(first) = game.apply_with_decisions(buy_grant()).unwrap() else {
        panic!("first fence grant must pause");
    };
    let Transition::Paused(second) = game
        .resolve_pending_and_resume(PendingResolution::GrantedFence { plan: None })
        .unwrap()
    else {
        panic!("declining the first effect must reach exactly the next grant");
    };
    assert_ne!(first.id, second.id);
    assert!(matches!(
        second.kind,
        PendingKind::GrantedFence {
            pricing: GrantedFencePricing::Normal,
            ..
        }
    ));
    let wood = game.public.players[0].supply.wood;
    let mut loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert!(matches!(
        loaded
            .resolve_pending_and_resume(PendingResolution::GrantedFence {
                plan: Some(plan(vec![vec![1]])),
            })
            .unwrap(),
        Transition::Completed
    ));
    assert_eq!(loaded.public.players[0].fences.len(), 4);
    assert_eq!(loaded.public.players[0].supply.wood, wood - 4);
    assert!(loaded.pending().is_none());
    let after = loaded.save_json().unwrap();
    assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
}

fn last_worker_fence_state() -> agricola_re_ai::Game {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Space;
    let mut game = fence_test_game(&[GrantedFencePricing::FreeNewFieldEdges], false, true);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A068".into(),
        },
    })
    .unwrap();
    for space in [
        // R2: leave enough food for the R4 harvest.
        Space::Fishing,
        Space::DayLaborer,
        Space::ReedBank,
        // R3: seat 1 takes Meeting Place to start R4.
        Space::Forest,
        Space::MeetingPlace,
        Space::ClayPit,
        Space::Fishing,
        // R4: leave the last worker for the card owner, seat 0.
        Space::Fishing,
        Space::Forest,
        Space::ReedBank,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    game
}

#[test]
fn last_worker_finishes_fence_before_harvest_and_fires_real_build_hooks() {
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use agricola_re_ai::Game;
    let mut game = last_worker_fence_state();
    let before = game.public.players[0].supply.vegetable;
    let Transition::Paused(_) = game.apply_with_decisions(buy_grant()).unwrap() else {
        panic!("the last worker must prompt before harvest");
    };
    let paused = game.save_json().unwrap();
    let mut accept = Game::load_json(&paused).unwrap();
    accept
        .resolve_pending_and_resume(PendingResolution::GrantedFence {
            plan: Some(plan(vec![vec![1]])),
        })
        .unwrap();
    assert_eq!(accept.public.round, 5);
    assert_eq!(accept.public.players[0].fences.len(), 4);
    assert_eq!(
        accept.public.players[0].supply.vegetable,
        before + 1,
        "A068 sees the new fences at R4"
    );
    let end = accept.save_json().unwrap();
    assert_eq!(Game::load_json(&end).unwrap().save_json().unwrap(), end);
    let mut decline = Game::load_json(&paused).unwrap();
    decline
        .resolve_pending_and_resume(PendingResolution::GrantedFence { plan: None })
        .unwrap();
    assert_eq!(decline.public.round, 5);
    assert!(decline.public.players[0].fences.is_empty());
    assert_eq!(decline.public.players[0].supply.vegetable, before);
}

#[test]
fn granted_fencing_web_choices_preserve_the_ordinary_and_final_worker_routes() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::web::Session;
    use agricola_re_ai::{Config, Game};
    use serde_json::json;
    for final_worker in [false, true] {
        for accepted in [false, true] {
            let game = if final_worker {
                last_worker_fence_state()
            } else {
                game_before_card_play(&[GrantedFencePricing::FreeNewFieldEdges], false)
            };
            let mut session = Session::new(Config::default()).unwrap();
            let mut import = session.export_save().unwrap();
            import["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&import).unwrap();
            let buy = buy_grant();
            session
                .play(&json!({"space":buy.space,"detail":buy.detail}))
                .unwrap();
            let offered = session.view();
            assert_eq!(offered["decision"]["type"], "granted_fence");
            let id = offered["decision"]["decision_id"].as_u64().unwrap();
            let valid = plan(vec![vec![1]]);
            assert!(session
                .resolve_decision(&json!({"decision_id":id+1,"plan":valid}))
                .is_err());
            assert!(session
                .resolve_decision(&json!({"decision_id":id,"plan":plan(vec![vec![2]])}))
                .is_err());
            assert_eq!(session.view(), offered);
            session
                .resolve_decision(&json!({"decision_id":id,"plan":accepted.then_some(valid)}))
                .unwrap();
            let after = session.view();
            let expected = if accepted { 4 } else { 0 };
            if final_worker {
                assert_eq!(after["harvest"]["phase"], "feeding");
                assert_eq!(
                    after["harvest"]["preview"]["players"][0]["fences"]
                        .as_array()
                        .unwrap()
                        .len(),
                    expected
                );
                session
                    .harvest(&json!({"feeding":FeedingPlan::default()}))
                    .unwrap();
                let feeding_finished = session.view();
                assert_eq!(feeding_finished["harvest"]["phase"], "breeding");
                let player: Player = serde_json::from_value(
                    feeding_finished["harvest"]["preview"]["players"][0].clone(),
                )
                .unwrap();
                session
                    .harvest(&json!({"breeding":BreedingPlan::simple(&player)}))
                    .unwrap();
                assert_eq!(session.view()["public"]["round"], 5);
            }
            let saved = session.export_save().unwrap();
            let restored = Game::load_json(&saved["game"].to_string()).unwrap();
            assert_eq!(restored.public.players[0].fences.len(), expected);
            assert_eq!(
                session.view()["public"]["players"][0]["fences"]
                    .as_array()
                    .unwrap()
                    .len(),
                expected
            );
        }
    }
}

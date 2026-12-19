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
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != GRANT_CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let needed = 7 - usize::from(kind == CardKind::MinorImprovement && seat == 0);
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

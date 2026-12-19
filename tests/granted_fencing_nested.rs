use agricola_re_ai::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, GrantedFencePlan, GrantedFencePricing};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

const MINOR: &str = "TESTFENCENESTED";

fn fixture() -> Game {
    let mut definitions = vec![
        verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A095")
            .unwrap(),
        CardDefinition {
            id: MINOR.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::OnPlayOptionalFence {
                    pricing: GrantedFencePricing::Normal,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        },
    ];
    let mut hands = vec![vec!["A095".to_string(), MINOR.to_string()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            for index in 0..if seat == 0 { 6 } else { 7 } {
                let id = format!("FILL_{kind:?}_{seat}_{index}");
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    cost: Vec::new(),
                    points: 0,
                    effects: Vec::new(),
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.accumulations[&Space::Fishing], 1);
    game
}

#[test]
fn angler_buys_once_and_preserves_the_nested_granted_fence_decision() {
    let mut game = fixture();
    let food = game.public.players[0].supply.food;
    let Transition::Paused(angler) = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("ordinary Fishing must offer A095");
    };
    let PendingKind::MajorOrMinorImprovementAction { options, .. } = &angler.kind else {
        panic!("not a real granted improvement action");
    };
    let option = options
        .iter()
        .position(|o| {
            matches!(
                o, MajorOrMinorOption::Minor { card_id, .. } if card_id == MINOR
            )
        })
        .expect("the payable minor must be offered");
    let answer = PendingResolution::MajorOrMinorImprovementAction {
        option: Some(option),
    };
    let child = game.resolve_pending_and_resume(answer).unwrap();
    let Transition::Paused(child) = child else {
        panic!("the purchased minor's fencing grant was skipped: {child:?}");
    };
    assert_ne!(child.id, angler.id);
    assert!(
        matches!(child.kind, PendingKind::NestedGrantedFence { ref source_card, .. } if source_card == MINOR)
    );
    assert_eq!(
        game.public.players[0].supply.food, food,
        "one food from Fishing, one spent on the card"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 4,
        "the purchase's OnPlay ran once"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| *id == MINOR)
            .count()
            == 1
    );

    let saved = game.save_json().unwrap();
    for build in [false, true] {
        let mut from_save = Game::load_json(&saved).unwrap();
        let invalid = PendingResolution::GrantedFence {
            plan: Some(GrantedFencePlan {
                pastures: vec![vec![0]],
                occupancy: None,
                substitution: None,
            }),
        };
        assert!(from_save.resolve_pending_and_resume(invalid).is_err());
        assert_eq!(from_save.save_json().unwrap(), saved);
        let plan = build.then(|| GrantedFencePlan {
            pastures: vec![vec![2]],
            occupancy: None,
            substitution: None,
        });
        assert_eq!(
            from_save
                .resolve_pending_and_resume(PendingResolution::GrantedFence { plan })
                .unwrap(),
            Transition::Completed,
        );
        assert_eq!(from_save.public.workers_placed[0], 2);
        assert!(from_save.public.used.contains(&Space::Fishing));
        assert!(!from_save.public.used.contains(&Space::Fencing));
        assert_eq!(from_save.public.players[0].supply.food, food);
        assert_eq!(
            from_save.public.players[0].supply.wood,
            if build { 0 } else { 4 }
        );
        assert_eq!(
            from_save.public.players[0].fences.len(),
            if build { 4 } else { 0 }
        );
        let finished = from_save.save_json().unwrap();
        assert_eq!(
            Game::load_json(&finished).unwrap().save_json().unwrap(),
            finished
        );
    }
}

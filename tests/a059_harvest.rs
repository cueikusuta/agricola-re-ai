use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest_window_and_adjacency::HarvestDecisionChoice;
use agricola_re_ai::model::{Crop, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

// Deterministic recorded supply from a test-only occupation, then real
// purchase, plow, sow, work placement and harvest. No state injection.
fn r4(stock_after_harvest: u32) -> (Game, Action) {
    let mut set = card_set_for_game(2, true);
    let minor = set.definitions.iter_mut().find(|c| c.id == "A001").unwrap();
    minor.id = "A059".into();
    minor.cost = vec![(Good::Wood, 1)];
    minor.points = 0;
    minor.effects.clear();
    let occupation = set
        .definitions
        .iter_mut()
        .find(|c| c.kind == CardKind::Occupation)
        .unwrap();
    occupation.id = "A059-test-seed".into();
    occupation.effects = vec![
        CardEffect::OnPlayGain {
            good: Good::Vegetable,
            amount: stock_after_harvest,
        },
        // Isolate the field conversion: ordinary feed must not eat the test vegetables.
        CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 4,
        },
    ];
    let mut hands = vec![vec!["A059".to_owned(), "A059-test-seed".to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !c.id.starts_with("A059"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|c| c.id.clone()),
            );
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
    let mut field = None;
    let mut sown = false;
    for _ in 0..20 {
        let p = &g.public.players[0];
        let legal = g.legal_spaces();
        let specific = if g.public.active_player != 0 {
            None
        } else if p.supply.get(Good::Wood) >= 1
            && !p.played_cards.iter().any(|id| id == "A059")
            && legal.contains(&Space::MeetingPlace)
        {
            Some(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A059".into(),
                },
            })
        } else if !p.played_cards.iter().any(|id| id == "A059-test-seed")
            && legal.contains(&Space::Lessons)
        {
            Some(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A059-test-seed".into(),
                },
            })
        } else if field.is_none() && legal.contains(&Space::Farmland) {
            let (cell, action) = (0..p.farm.len())
                .map(|cell| {
                    (
                        cell,
                        Action {
                            space: Space::Farmland,
                            detail: Detail::Plow { cell },
                        },
                    )
                })
                .find(|(_, a)| g.validate_action(a).is_ok())
                .unwrap();
            field = Some(cell);
            Some(action)
        } else if field.is_some()
            && !sown
            && p.supply.get(Good::Vegetable) > 0
            && legal.contains(&Space::GrainUtilization)
        {
            sown = true;
            Some(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: field.unwrap(),
                        crop: Crop::Vegetable,
                        extra: false,
                    }],
                    bake: 0,
                },
            })
        } else {
            None
        };
        let action = specific.unwrap_or_else(|| Action {
            space: [
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|s| legal.contains(s))
            .unwrap(),
            detail: Detail::None,
        });
        let placed: u32 = g.public.workers_placed.iter().map(|&x| u32::from(x)).sum();
        let quotas: u32 = g.public.work_quota.iter().map(|&x| u32::from(x)).sum();
        if g.public.round == 4 && placed + 1 == quotas {
            assert!(sown);
            assert!(g.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "A059"));
            return (g, action);
        }
        g.apply(action).unwrap();
    }
    panic!("did not reach the final worker of R4");
}

fn response(choice: HarvestDecisionChoice) -> PendingResolution {
    PendingResolution::HarvestDecisionWindow {
        choice,
        chosen_follow_up: None,
        sites: Vec::new(),
    }
}

#[test]
fn a059_optional_accept_decline_and_mandatory_each_replay() {
    let (mut game, action) = r4(3);
    let mut plain = game.clone();
    assert!(matches!(
        game.apply_with_decisions(action.clone()).unwrap(),
        Transition::Paused(_)
    ));
    assert!(
        matches!(&game.pending().unwrap().kind, PendingKind::HarvestDecisionWindow(payload)
        if payload.offer.card_id == "A059" && payload.offer.player == 0 && payload.offer.optional)
    );
    assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 3);
    let saved = game.save_json().unwrap();
    let mut loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.pending(), game.pending());
    for (g, choice, vegetables) in [
        (&mut game, HarvestDecisionChoice::Accept, 2),
        (&mut loaded, HarvestDecisionChoice::Decline, 3),
    ] {
        assert_eq!(
            g.resolve_pending_and_resume(response(choice)).unwrap(),
            Transition::Completed
        );
        assert_eq!(g.public.players[0].supply.get(Good::Vegetable), vegetables);
        assert_eq!(g.public.round, 5);
        let saved = g.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
    plain.apply(action).unwrap();
    assert_eq!(plain.public.players[0].supply.get(Good::Vegetable), 3);
    assert_eq!(
        plain.public.players[0].supply.get(Good::Food),
        loaded.public.players[0].supply.get(Good::Food)
    );
    let (mut mandatory, action) = r4(4);
    assert_eq!(
        mandatory.apply_with_decisions(action).unwrap(),
        Transition::Completed
    );
    assert_eq!(mandatory.public.players[0].supply.get(Good::Vegetable), 3);
    assert!(!mandatory.has_pending());
    let saved = mandatory.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn a059_feeding_preview_sees_mandatory_gain_but_not_unanswered_optional_gain() {
    use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
    use agricola_re_ai::model::Observation;
    use std::cell::Cell;

    struct Capture(Cell<Option<(u32, u32)>>);
    impl HarvestDetailPolicy for Capture {
        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
            if obs.player_id == 0 {
                let supply = &obs.public.players[0].supply;
                self.0
                    .set(Some((supply.get(Good::Vegetable), supply.get(Good::Food))));
            }
            FeedingPlan::default()
        }
    }
    let mut quotes = Vec::new();
    for stock in [3, 4] {
        let (mut game, action) = r4(stock);
        let capture = Capture(Cell::new(None));
        game.apply_with_harvest_policy(action, &capture).unwrap();
        let quote = capture.0.get().unwrap();
        assert_eq!(
            quote.0, 3,
            "exactly one vegetable was spent only if mandatory"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 3);
        quotes.push(quote);
    }
    assert_eq!(quotes[1].1, quotes[0].1 + 6);
}

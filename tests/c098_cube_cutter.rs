//! C098 from the experimental deck, through real work, field, feeding and breeding.
use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::harvest_window_and_adjacency::{
    HarvestDecisionChoice, HarvestFollowUpAction, HarvestSubStage,
};
use agricola_re_ai::model::{Animal, Crop, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::score::score_with_cards;
use agricola_re_ai::{Config, Game};
use Space::*;

const C098: &str = "C098";

fn board(players: usize, starters: &[&str]) -> Game {
    let set = card_set_for_game(players, true);
    let deal = |kind, first: &[&str]| {
        let mut ids: Vec<_> = first.iter().copied().map(String::from).collect();
        ids.extend(
            set.definitions
                .iter()
                .filter(|c| c.kind == kind && !first.contains(&c.id.as_str()))
                .take(7 * players - first.len())
                .map(|c| c.id.clone()),
        );
        ids
    };
    let occupations = deal(CardKind::Occupation, starters);
    let minors = deal(CardKind::MinorImprovement, &["B062"]);
    let hands: Vec<Vec<String>> = (0..players)
        .map(|seat| {
            let first = seat * 7;
            occupations[first..first + 7]
                .iter()
                .chain(&minors[first..first + 7])
                .cloned()
                .collect()
        })
        .collect();
    for seed in 0..64 {
        let g = Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                ..Config::default()
            },
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let first: Vec<_> = g
            .public
            .revealed
            .iter()
            .chain(g.hidden_round_deck.iter().rev())
            .take(3)
            .collect();
        if first.contains(&&RoundCard::Fencing)
            && first.contains(&&RoundCard::GrainUtilization)
            && first[1..].contains(&&RoundCard::SheepMarket)
        {
            return g;
        }
    }
    panic!("no normal seed with fencing, sowing and a sheep pair by R4");
}

#[test]
fn cube_cutter_is_experimental_at_every_supported_player_count() {
    let standard = verified_basic_card_set(2).unwrap();
    assert_eq!(standard.definitions.len(), 58);
    assert!(standard.definition(C098).is_none());
    for players in 2..=4 {
        let experimental = card_set_for_game(players, true);
        let mut matches = experimental.definitions.iter().filter(|c| c.id == C098);
        let found = matches.next().expect("C098 in the experimental registry");
        assert_eq!(found.kind, CardKind::Occupation);
        assert_eq!(found.points, 0);
        assert!(matches.next().is_none());
        assert!(card_set_for_game(players, false).definition(C098).is_none());
        let initial = board(players, &[C098]);
        assert!(initial.cards.hands[0].iter().any(|id| id == C098));
    }
}

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}
fn job(id: &str) -> Action {
    Action {
        space: Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}
fn work(g: &mut Game, action: Action) {
    let label = format!(
        "R{} seat{} {action:?}",
        g.public.round, g.public.active_player
    );
    g.apply(action).unwrap_or_else(|e| panic!("{label}: {e}"));
}
fn works(g: &mut Game, actions: impl IntoIterator<Item = Action>) {
    for action in actions {
        work(g, action);
    }
}
fn response(accept: bool) -> PendingResolution {
    PendingResolution::HarvestDecisionWindow {
        choice: if accept {
            HarvestDecisionChoice::Accept
        } else {
            HarvestDecisionChoice::Decline
        },
        chosen_follow_up: None,
        sites: vec![],
    }
}
fn same_after_save(g: &Game) -> Game {
    let bytes = g.save_json().unwrap();
    let loaded = Game::load_json(&bytes).unwrap();
    assert!(bytes == loaded.save_json().unwrap());
    assert_eq!(g.log.events, loaded.log.events);
    assert_eq!(g.pending(), loaded.pending());
    loaded
}
fn assert_c098_offer(g: &Game) {
    let pending = g.pending().expect("expected C098 choice");
    assert_eq!(pending.player, 0);
    let PendingKind::HarvestDecisionWindow(payload) = &pending.kind else {
        panic!("{pending:?}")
    };
    assert_eq!(payload.offer.card_id, C098);
    assert_eq!(payload.offer.stage, HarvestSubStage::FieldPhaseAfterFields);
    assert_eq!(
        payload.offer.follow_up,
        Some(HarvestFollowUpAction::BonusPointExchange)
    );
    assert!(payload.offer.optional);
}

fn breeding_at_first_harvest() -> Game {
    let mut g = board(2, &[C098]);
    works(
        &mut g,
        [
            job(C098),
            collect(Fishing),
            Action {
                space: Farmland,
                detail: Detail::Plow { cell: 10 },
            },
            collect(ReedBank),
        ],
    );
    assert_eq!(g.public.players[0].supply.wood, 1, "only the play award");
    works(
        &mut g,
        [
            collect(GrainSeeds),
            collect(Fishing),
            collect(Forest),
            collect(ClayPit),
        ],
    );
    works(
        &mut g,
        [
            Action {
                space: Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![6, 7]],
                },
            },
            collect(Fishing),
            Action {
                space: GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 10,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            },
            collect(ReedBank),
        ],
    );
    assert_eq!(g.public.round, 4);
    let count = g.public.animal_accumulations[&SheepMarket];
    assert!((2..=3).contains(&count));
    let pasture = g.public.players[0].pastures[0].id;
    works(
        &mut g,
        [
            Action {
                space: SheepMarket,
                detail: Detail::Animals(AnimalPlan {
                    to_pastures: vec![(pasture, count)],
                    discard: 0,
                    ..AnimalPlan::discard_all(Animal::Sheep, count)
                }),
            },
            collect(Fishing),
            collect(DayLaborer),
        ],
    );
    assert_eq!(g.public.active_player, 1);
    assert_eq!(g.public.players[0].supply.food, 4);
    assert_eq!(g.public.players[0].supply.wood, 1);
    g
}

#[test]
fn real_field_feed_and_breeding_resume_exactly_once() {
    let g = breeding_at_first_harvest();
    let sheep = g.public.players[0].animal_count(Animal::Sheep);
    let mut staged = g.clone();
    assert!(matches!(
        staged.apply_with_decisions(collect(ReedBank)).unwrap(),
        Transition::Paused(_)
    ));
    assert_c098_offer(&staged);
    assert_eq!(staged.public.players[0].supply.grain, 1);
    assert_eq!(staged.public.players[0].supply.food, 4);
    assert_eq!(staged.public.players[0].animal_count(Animal::Sheep), sheep);
    assert!(matches!(
        staged.public.players[0].farm[10].tile,
        Tile::Field { remaining: 2, .. }
    ));
    let saved = staged.save_json().unwrap();
    let mut denied = same_after_save(&staged);
    let invalid = PendingResolution::HarvestDecisionWindow {
        choice: HarvestDecisionChoice::Accept,
        chosen_follow_up: None,
        sites: vec![10],
    };
    assert!(denied.resolve_pending_and_resume(invalid).is_err());
    assert!(denied.save_json().unwrap() == saved);
    denied.resolve_pending_and_resume(response(false)).unwrap();
    let mut headless = g;
    work(&mut headless, collect(ReedBank));
    assert!(denied.save_json().unwrap() == headless.save_json().unwrap());
    for accept in [false, true] {
        let mut resumed = same_after_save(&staged);
        let bonus = i32::from(accept);
        resumed
            .resolve_pending_and_resume(response(accept))
            .unwrap();
        let mut live = staged.clone();
        live.resolve_pending_and_resume(response(accept)).unwrap();
        assert_eq!(live.state_hash(), resumed.state_hash());
        assert_eq!(live.log.events, resumed.log.events);
        let p = &resumed.public.players[0];
        assert_eq!(resumed.public.round, 5);
        assert_eq!(p.bonus_points, bonus);
        assert_eq!(
            score_with_cards(agricola_re_ai::score::ScoringInput::new(p, resumed.cards.hands[p.id].len()), &resumed.card_set).categories["bonus_points"],
            bonus
        );
        assert_eq!(p.supply.wood, 1 - u32::from(accept));
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.grain, 1 - u32::from(accept));
        assert_eq!(p.animal_count(Animal::Sheep), sheep + 1);
        assert!(matches!(p.farm[10].tile, Tile::Field { remaining: 2, .. }));
        assert_eq!(resumed.public.players[1].bonus_points, 0);
        assert!(resumed.resolve_pending_and_resume(response(true)).is_err());
        same_after_save(&resumed);
    }
}

fn zero_wood_at_last_worker(field_card: &str) -> Game {
    let mut g = board(4, &[C098, field_card]);
    works(
        &mut g,
        [
            job(C098),
            collect(DayLaborer),
            collect(Fishing),
            collect(ReedBank),
            Action {
                space: MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B062".into(),
                },
            },
            collect(ClayPit),
            collect(Hollow),
            collect(TravelingPlayers),
        ],
    );
    works(
        &mut g,
        [
            job(field_card),
            collect(DayLaborer),
            collect(Fishing),
            collect(ReedBank),
            collect(GrainSeeds),
            collect(ClayPit),
            collect(Hollow),
            collect(TravelingPlayers),
        ],
    );
    works(
        &mut g,
        [
            collect(DayLaborer),
            collect(Grove),
            collect(Fishing),
            collect(ReedBank),
            collect(GrainSeeds),
            collect(ClayPit),
            collect(Hollow),
            collect(TravelingPlayers),
        ],
    );
    works(
        &mut g,
        [
            collect(DayLaborer),
            collect(Fishing),
            collect(ReedBank),
            collect(ClayPit),
            collect(GrainSeeds),
            collect(Hollow),
            collect(TravelingPlayers),
        ],
    );
    assert_eq!((g.public.round, g.public.active_player), (4, 3));
    assert_eq!(g.public.players[0].supply.wood, 0);
    g
}

#[test]
fn woods_from_a104_and_a118_are_available_but_no_offer_without_wood() {
    for (id, offer) in [("A104", true), ("A118", true), ("E107", false)] {
        let mut g = zero_wood_at_last_worker(id);
        let before_food = g.public.players[0].supply.food;
        assert_eq!(g.public.accumulations[&Grove], 2);
        let transition = g.apply_with_decisions(collect(Copse)).unwrap();
        if offer {
            assert!(matches!(transition, Transition::Paused(_)));
            assert_c098_offer(&g);
            assert_eq!(g.public.players[0].supply.wood, 1);
            let food = before_food + u32::from(id == "A104");
            assert_eq!(g.public.players[0].supply.food, food);
            same_after_save(&g);
            g.resolve_pending_and_resume(response(true)).unwrap();
            assert_eq!(g.public.players[0].supply.wood, 0);
            assert_eq!(g.public.players[0].supply.food, food - 1 - 4);
            assert_eq!(g.public.players[0].bonus_points, 1);
        } else {
            assert_eq!(transition, Transition::Completed);
            assert_eq!(g.public.players[0].supply.wood, 0);
            assert_eq!(g.public.players[0].bonus_points, 0);
        }
        assert_eq!(g.public.round, 5);
        same_after_save(&g);
    }
}

#[test]
fn forged_bonus_balance_is_rejected_without_changing_printed_points() {
    let mut g = breeding_at_first_harvest();
    g.apply_with_decisions(collect(ReedBank)).unwrap();
    g.resolve_pending_and_resume(response(true)).unwrap();
    g.public.players[0].bonus_points = 0;
    g.public.players[1].bonus_points = 1;
    assert!(Game::load_json(&g.save_json().unwrap())
        .unwrap_err()
        .contains("saved bonus points differ from logged action replay"));
}

#[test]
fn no_offer_if_food_is_missing_and_later_harvest_gets_a_fresh_choice() {
    let mut foodless = board(2, &[C098, "A118", "E107"]);
    for occupation in [C098, "A118", "E107"] {
        works(
            &mut foodless,
            [
                job(occupation),
                collect(DayLaborer),
                collect(ClayPit),
                collect(Fishing),
            ],
        );
    }
    assert_eq!(foodless.public.players[0].supply.food, 0);
    works(
        &mut foodless,
        [collect(Forest), collect(Fishing), collect(ReedBank)],
    );
    assert_eq!(
        foodless.apply_with_decisions(collect(DayLaborer)).unwrap(),
        Transition::Completed
    );
    assert_eq!(foodless.public.players[0].bonus_points, 0);
    assert!(foodless.public.players[0].supply.wood > 0);
    same_after_save(&foodless);

    let mut g = breeding_at_first_harvest();
    g.apply_with_decisions(collect(ReedBank)).unwrap();
    let first = g.pending().unwrap().id;
    g.resolve_pending_and_resume(response(true)).unwrap();
    for round in [5, 6, 7] {
        assert_eq!(g.public.round, round);
        works(
            &mut g,
            [collect(Forest), collect(Fishing), collect(DayLaborer)],
        );
        if round < 7 {
            work(&mut g, collect(ReedBank));
        }
    }
    assert!(matches!(
        g.apply_with_decisions(collect(ReedBank)).unwrap(),
        Transition::Paused(_)
    ));
    assert_c098_offer(&g);
    assert!(g.pending().unwrap().id > first);
    assert!(matches!(
        g.public.players[0].farm[10].tile,
        Tile::Field { remaining: 1, .. }
    ));
    same_after_save(&g);
    g.resolve_pending_and_resume(response(true)).unwrap();
    assert_eq!(g.public.round, 8);
    assert_eq!(g.public.players[0].bonus_points, 2);
    assert!(matches!(
        g.public.players[0].farm[10].tile,
        Tile::Field { remaining: 1, .. }
    ));
    same_after_save(&g);
}

fn two_sheep_before_harvest(cooker: bool) -> Game {
    let initial = board(2, &[C098]);
    let set = (*initial.card_set).clone();
    let mut g = (0..64)
        .find_map(|seed| {
            let g = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                initial.cards.hands.clone(),
                0,
            )
            .unwrap();
            let first: Vec<_> = g
                .public
                .revealed
                .iter()
                .chain(g.hidden_round_deck.iter().rev())
                .take(3)
                .collect();
            (first[2] == &RoundCard::SheepMarket
                && first.contains(&&RoundCard::Fencing)
                && first.contains(&&RoundCard::MajorImprovement))
            .then_some(g)
        })
        .unwrap();
    works(
        &mut g,
        [
            job(C098),
            collect(Fishing),
            collect(ClayPit),
            collect(ReedBank),
        ],
    );
    works(
        &mut g,
        [
            collect(ClayPit),
            collect(Fishing),
            collect(Forest),
            collect(ReedBank),
        ],
    );
    let burner = if cooker {
        Action {
            space: MajorImprovement,
            detail: Detail::Buy {
                improvement: agricola_re_ai::model::Improvement::Fireplace2,
                instant_bake: 0,
            },
        }
    } else {
        collect(ClayPit)
    };
    works(
        &mut g,
        [
            Action {
                space: Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![6, 7]],
                },
            },
            collect(Fishing),
            burner,
            collect(ReedBank),
        ],
    );
    assert_eq!(g.public.animal_accumulations[&SheepMarket], 2);
    let pasture = g.public.players[0].pastures[0].id;
    works(
        &mut g,
        [
            Action {
                space: SheepMarket,
                detail: Detail::Animals(AnimalPlan {
                    to_pastures: vec![(pasture, 2)],
                    discard: 0,
                    ..AnimalPlan::discard_all(Animal::Sheep, 2)
                }),
            },
            collect(Fishing),
            collect(DayLaborer),
        ],
    );
    let p = &g.public.players[0];
    assert_eq!(p.supply.food, 4);
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.animal_count(Animal::Sheep), 2);
    g
}

#[test]
fn opt_in_replans_after_the_exchange_without_overwriting_human_choices() {
    use agricola_re_ai::breeding::{BirthDestination, BreedingPlan};
    use agricola_re_ai::harvest::{FeedSource, FeedingPlan};

    for (cooker, accepted) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut g = two_sheep_before_harvest(cooker);
        let last = collect(ReedBank);
        assert!(matches!(
            g.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        assert_c098_offer(&g);
        let mut legacy_decline = g.clone();
        legacy_decline
            .resolve_pending_and_resume(response(false))
            .unwrap();
        let choice = if accepted {
            HarvestDecisionChoice::Accept
        } else {
            HarvestDecisionChoice::Decline
        };
        g.resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans { choice })
            .unwrap();
        assert!(matches!(
            g.pending().unwrap().kind,
            PendingKind::HarvestFeedingPlans
        ));
        assert_eq!(g.public.players[0].supply.food, 4 - u32::from(accepted));
        assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(g.public.players[0].feeding_phases_completed, 0);
        g = same_after_save(&g);
        let before_feeding = g.save_json().unwrap();

        let mut plans = vec![FeedingPlan::default(); 2];
        plans[0].preserve_pairs_first = false;
        // Keep stored food first, but choose an explicit non-default order.
        plans[0].priorities.swap(1, 2);
        assert_eq!(plans[0].priorities[0], FeedSource::StoredFood);
        for mut invalid in [
            plans[0].clone(),
            plans[0].clone(),
            plans[0].clone(),
            plans[0].clone(),
        ]
        .into_iter()
        .enumerate()
        {
            match invalid.0 {
                0 => invalid.1.c063_brew = true,
                1 => invalid.1.a118_wood_buys = 1,
                2 => invalid.1.d070_fields = vec![10],
                _ => invalid.1.a166_cattle_buy = Some(AnimalPlan::discard_all(Animal::Cattle, 1)),
            }
            let mut stale = plans.clone();
            stale[0] = invalid.1;
            assert_eq!(
                g.resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans {
                    plans: stale
                })
                .unwrap_err(),
                "feeding cannot change already resolved field choices",
            );
            assert!(g.save_json().unwrap() == before_feeding);
        }
        let stale_breed: Vec<_> = g.public.players.iter().map(BreedingPlan::simple).collect();
        let feeding = PendingResolution::HarvestFeedingPlans { plans };
        g.resolve_pending_and_resume(feeding.clone()).unwrap();
        assert_eq!(
            g.log.events.last().unwrap().payload["PendingResolution"]["resolution"],
            serde_json::to_value(feeding).unwrap(),
        );
        assert!(matches!(
            g.pending().unwrap().kind,
            PendingKind::HarvestBreedingPlans
        ));
        let eaten = u32::from(accepted && cooker);
        assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2 - eaten);
        assert_eq!(g.public.players[0].feeding_phases_completed, 1);
        g = same_after_save(&g);
        if eaten == 1 {
            let before = g.save_json().unwrap();
            assert!(g
                .resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans {
                    plans: stale_breed
                })
                .unwrap_err()
                .contains("one birth decision required"));
            assert!(g.save_json().unwrap() == before);
        }

        let mut actual: Vec<_> = g.public.players.iter().map(BreedingPlan::simple).collect();
        // With no cooker on an accepted payment, keep the user's deliberate
        // discard of the birth instead of the default pasture placement.
        let choose_discard = accepted && !cooker;
        if choose_discard {
            actual[0].births[0].destination = BirthDestination::Discard;
        }
        let breeding = PendingResolution::HarvestBreedingPlans { plans: actual };
        g.resolve_pending_and_resume(breeding.clone()).unwrap();
        assert!(g.pending().is_none());
        assert_eq!(g.public.round, 5);
        assert_eq!(g.public.players[0].feeding_phases_completed, 1);
        assert_eq!(g.public.players[0].bonus_points, i32::from(accepted));
        assert_eq!(
            g.public.players[0].animal_count(Animal::Sheep),
            if eaten == 1 {
                1
            } else if choose_discard {
                2
            } else {
                3
            }
        );
        assert_eq!(
            g.log.events.last().unwrap().payload["PendingResolution"]["resolution"],
            serde_json::to_value(breeding).unwrap(),
        );
        if !accepted {
            assert_eq!(g.public, legacy_decline.public);
        }
        same_after_save(&g);
    }
}

#[test]
fn refreshing_plans_does_not_answer_another_offer() {
    use agricola_re_ai::harvest_window_and_adjacency::{HarvestDecisionOffer, QueuedHarvestOffer};

    for stage in [
        HarvestSubStage::FieldPhaseAfterFields,
        HarvestSubStage::FeedingPhaseBeforeFeed,
    ] {
        let mut g = two_sheep_before_harvest(true);
        g.enqueue_harvest_offer(QueuedHarvestOffer {
            offer: HarvestDecisionOffer {
                offer_id: "following-fixture".into(),
                card_id: "fixture".into(),
                player: 1,
                stage,
                discard_down_to: vec![],
                follow_up: None,
                optional: true,
            },
            follow_up_choices: vec![],
        });
        g.apply_with_decisions(collect(ReedBank)).unwrap();
        assert_c098_offer(&g);
        let pending = g.pending().cloned();
        let game = g.public.clone();
        let events = g.log.events.clone();
        for choice in [
            HarvestDecisionChoice::Accept,
            HarvestDecisionChoice::Decline,
        ] {
            assert!(g
                .resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans {
                    choice
                })
                .unwrap_err()
                .contains("cannot refresh harvest plans before other field or feeding offers"));
            assert_eq!(g.pending().cloned(), pending);
            assert_eq!(g.public, game);
            assert_eq!(g.log.events, events);
        }
    }
}

#[test]
fn a_confirmed_c063_reservation_survives_revised_feeding() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::engine::RecordedAction;
    use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
    use agricola_re_ai::model::Observation;

    struct Brew;
    impl HarvestDetailPolicy for Brew {
        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
            FeedingPlan {
                c063_brew: obs.player_id == 0,
                ..FeedingPlan::default()
            }
        }
    }
    for shortage in [false, true] {
        let initial = board(2, &[C098]);
        let mut hands = initial.cards.hands.clone();
        let own = hands[0].iter().position(|id| id == "B062").unwrap();
        if let Some(other) = hands[1].iter().position(|id| id == "C063") {
            hands[1][other] = "B062".into();
        }
        hands[0][own] = "C063".into();
        let config = initial.config;
        let set = (*initial.card_set).clone();
        let mut old = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        works(
            &mut old,
            [
                job(C098),
                collect(Fishing),
                Action {
                    space: Farmland,
                    detail: Detail::Plow { cell: 10 },
                },
                collect(ReedBank),
                collect(Forest),
                collect(Fishing),
                collect(GrainSeeds),
                collect(ReedBank),
                collect(ClayPit),
                collect(Fishing),
                Action {
                    space: MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "C063".into(),
                    },
                },
                collect(ReedBank),
                Action {
                    space: GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![Plant {
                            cell: 10,
                            crop: Crop::Grain,
                            extra: false,
                        }],
                        bake: 0,
                    },
                },
                collect(Fishing),
            ],
        );
        if shortage {
            // Eat both earlier crops. The third is the final standing grain,
            // which is reserved for C063 and leaves no supply grain to pay.
            works(&mut old, [collect(ClayPit), collect(ReedBank)]);
            for round in 5..=8 {
                assert_eq!(old.public.round, round);
                works(
                    &mut old,
                    [
                        collect(Forest),
                        collect(Fishing),
                        collect(ClayPit),
                        collect(ReedBank),
                    ],
                );
            }
            assert_eq!(old.public.round, 9);
            assert_eq!(old.public.players[0].supply.grain, 0);
            works(
                &mut old,
                [collect(DayLaborer), collect(Fishing), collect(Forest)],
            );
        } else {
            work(&mut old, collect(DayLaborer));
        }

        let work_index = old.log.events.len();
        old.apply_with_harvest_policy(collect(ReedBank), &Brew)
            .unwrap();
        // Legacy C098 decline keeps the initially confirmed C063 plan. Its
        // genuine paused work event is reused in the explicit replan below.
        assert_eq!(old.public.players[0].card_points, 0);
        assert_eq!(
            old.public.players[0].bonus_points,
            if shortage { 0 } else { 2 }
        );
        same_after_save(&old);
        let mut events = old.log.events[..=work_index + 1].to_vec();
        let event = events.last_mut().unwrap();
        let mut answer: RecordedAction = serde_json::from_value(event.payload.clone()).unwrap();
        let RecordedAction::PendingResolution { resolution, .. } = &mut answer else {
            panic!("{answer:?}")
        };
        assert_eq!(*resolution, response(false));
        *resolution = PendingResolution::HarvestBonusAndRefreshPlans {
            choice: HarvestDecisionChoice::Decline,
        };
        event.payload = serde_json::to_value(answer).unwrap();
        // An explicit decline changes bookkeeping only, not the v5 state hash.
        event.after = event.before.clone();
        let replay = |events: &[agricola_re_ai::model::Event]| {
            Game::replay_with_setup_and_start_player(
                config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(0),
                events,
            )
            .unwrap()
        };
        let declined = replay(&events);
        let event = events.last_mut().unwrap();
        let mut answer: RecordedAction = serde_json::from_value(event.payload.clone()).unwrap();
        let RecordedAction::PendingResolution { resolution, .. } = &mut answer else {
            panic!("{answer:?}");
        };
        *resolution = PendingResolution::HarvestBonusAndRefreshPlans {
            choice: HarvestDecisionChoice::Accept,
        };
        event.payload = serde_json::to_value(answer).unwrap();
        // Specify the expected event digest from the printed payment. The
        // actual second game must reach it by replaying the genuine Work and
        // validating the typed exchange, not by mutating the actual board.
        let mut expected = declined.clone();
        expected.public.players[0].supply.wood -= 1;
        expected.public.players[0].supply.food -= 1;
        event.after = expected.state_hash();
        let accepted = replay(&events);

        for (mut g, paid_c098) in [(declined, false), (accepted, true)] {
            assert!(matches!(
                g.pending().unwrap().kind,
                PendingKind::HarvestFeedingPlans
            ));
            assert!(matches!(
                g.public.players[0].farm[10].tile,
                Tile::Field { remaining, .. } if remaining == u8::from(!shortage)
            ));
            assert_eq!(g.public.players[0].supply.grain, u32::from(!shortage));
            g = same_after_save(&g);
            let before = g.save_json().unwrap();
            assert_eq!(
                g.resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans {
                    plans: vec![FeedingPlan::default(); 2]
                })
                .unwrap_err(),
                "feeding cannot change already resolved field choices",
            );
            assert!(g.save_json().unwrap() == before);
            g.resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans {
                plans: vec![
                    FeedingPlan {
                        c063_brew: true,
                        ..FeedingPlan::default()
                    },
                    FeedingPlan::default(),
                ],
            })
            .unwrap();
            let owner = &g.public.players[0];
            assert_eq!(owner.card_points, 0);
            assert_eq!(
                owner.bonus_points,
                if shortage { 0 } else { 2 } + i32::from(paid_c098)
            );
            assert_eq!(owner.supply.grain, 0);
            assert!(matches!(
                owner.farm[10].tile,
                Tile::Field { remaining: 1, .. }
            ));
            g = same_after_save(&g);
            let plans = g.public.players.iter().map(BreedingPlan::simple).collect();
            g.resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans { plans })
                .unwrap();
            if paid_c098 {
                assert_eq!(
                    g.public.players[0].supply.wood + 1,
                    old.public.players[0].supply.wood
                );
                assert_eq!(
                    g.public.players[0].bonus_points,
                    old.public.players[0].bonus_points + 1
                );
            } else {
                assert_eq!(g.public, old.public);
            }
            same_after_save(&g);
        }
    }
}

//! Full-turn proof with a local-only C105 definition. Does not register the card.
use agricola_re_ai::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{BasketCarrierPurchase, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Observation, Space};

fn before_final_worker(owner_is_last: bool, cube_cutter: bool) -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("C105").is_none());
    set.definitions.push(CardDefinition {
        id: "C105".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    let mut hands = vec![vec!["C105".into()], Vec::new()];
    if cube_cutter {
        hands[0].push("C098".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !matches!(c.id.as_str(), "C105" | "C098"));
        hands[0].extend(
            cards
                .by_ref()
                .take(if kind == CardKind::Occupation {
                    6 - usize::from(cube_cutter)
                } else {
                    7
                })
                .map(|c| c.id.clone()),
        );
        hands[1].extend(cards.take(7).map(|c| c.id.clone()));
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for round in 1..=4 {
        g.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        g.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        if round == 1 {
            g.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C105".into(),
                },
            })
            .unwrap();
        } else if cube_cutter && round == 2 {
            g.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            })
            .unwrap();
        } else {
            g.apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .unwrap();
        }
        if round != 4 {
            let action = if owner_is_last && round == 3 {
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::None,
                }
            } else {
                final_action()
            };
            g.apply(action).unwrap();
        }
    }
    assert_eq!(g.public.round, 4);
    assert_eq!(g.public.active_player, usize::from(!owner_is_last));
    assert!(g.will_harvest_after_work());
    if !owner_is_last {
        assert_eq!(g.public.players[0].supply.food, 10);
    }
    g
}

fn final_action() -> Action {
    Action {
        space: Space::ReedBank,
        detail: Detail::None,
    }
}

struct PurchasePlan(Option<BasketCarrierPurchase>, usize);
impl HarvestDetailPolicy for PurchasePlan {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        FeedingPlan {
            c105_basket_purchase: if obs.player_id == self.1 {
                self.0
            } else {
                None
            },
            ..FeedingPlan::default()
        }
    }
}

#[test]
fn owner_round_four_purchase_and_decline_are_saved_and_replayed() {
    let before = before_final_worker(false, false);
    for choice in [
        None,
        Some(BasketCarrierPurchase::BeforeFeedingPayment),
        Some(BasketCarrierPurchase::AfterBreeding),
    ] {
        let mut g = before.clone();
        g.apply_with_harvest_policy(final_action(), &PurchasePlan(choice, 0))
            .unwrap();
        assert_eq!(g.public.round, 5);
        let s = &g.public.players[0].supply;
        let buy = u32::from(choice.is_some());
        assert_eq!(
            (s.food, s.wood, s.reed, s.grain),
            (6 - 2 * buy, buy, buy, buy)
        );
        let bytes = g.save_json().unwrap();
        assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
    }
    let mut unauthorized = before.clone();
    let bytes = unauthorized.save_json().unwrap();
    assert!(unauthorized
        .apply_with_harvest_policy(
            final_action(),
            &PurchasePlan(Some(BasketCarrierPurchase::AfterBreeding), 1)
        )
        .is_err());
    assert_eq!(unauthorized.save_json().unwrap(), bytes);
}

#[test]
fn session_offers_c105_at_the_real_human_workers_harvest_and_replays() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let game = before_final_worker(true, false);
    let mut payouts = Vec::new();
    for (early, late) in [(false, false), (true, false), (false, true)] {
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut save = session.export_save().unwrap();
        save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&save).unwrap();
        session
            .play(&json!({"space":"reed_bank","detail":"None"}))
            .unwrap();
        assert_eq!(session.view()["c105_checkpoint"], "before_feeding_payment");
        let mut feeding = serde_json::to_value(FeedingPlan::default()).unwrap();
        if early {
            feeding["c105_basket_purchase"] = json!("before_feeding_payment");
        }
        let before = session.view();
        assert!(session
            .harvest(&json!({"feeding":feeding,"c105_after_breeding":true}))
            .is_err());
        assert_eq!(session.view(), before);
        session.harvest(&json!({"feeding":feeding})).unwrap();
        let after_feeding = session.view();
        if early {
            assert!(after_feeding["c105_checkpoint"].is_null());
            assert!(session
                .harvest(&json!({"breeding":{"births":[]},"c105_after_breeding":true}))
                .is_err());
            assert_eq!(session.view(), after_feeding);
        } else {
            assert_eq!(after_feeding["c105_checkpoint"], "after_breeding");
        }
        session
            .harvest(&json!({"breeding":{"births":[]},"c105_after_breeding":late}))
            .unwrap();
        let save = session.export_save().unwrap();
        let bytes = save["game"].to_string();
        let loaded = Game::load_json(&bytes).unwrap();
        assert_eq!(loaded.public.round, 5);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&loaded.save_json().unwrap()).unwrap(),
            save["game"]
        );
        payouts.push(loaded.public.players[0].supply.clone());
    }
    let baseline = &payouts[0];
    for paid in &payouts[1..] {
        assert_eq!(
            (paid.food, paid.wood, paid.reed, paid.grain),
            (
                baseline.food - 2,
                baseline.wood + 1,
                baseline.reed + 1,
                baseline.grain + 1
            )
        );
    }
}

#[test]
fn c098_replans_offer_both_c105_windows_and_quote_the_actual_selection() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let game = before_final_worker(true, true);
    for (early, late) in [(true, false), (false, true)] {
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut save = session.export_save().unwrap();
        save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&save).unwrap();
        session
            .play(&json!({"space":"reed_bank","detail":"None"}))
            .unwrap();
        let offer = session.view();
        assert_eq!(offer["decision"]["type"], "cube_cutter");
        session
            .resolve_decision(&json!({
                "cube_cutter":true, "decision_id":offer["decision"]["decision_id"], "confirmed":true
            }))
            .unwrap();
        let stage = session.view();
        assert_eq!(stage["c105_checkpoint"], "before_feeding_payment");
        let feeding = serde_json::to_value(FeedingPlan {
            c105_basket_purchase: early.then_some(BasketCarrierPurchase::BeforeFeedingPayment),
            ..FeedingPlan::default()
        })
        .unwrap();
        let input = json!({"cube_cutter":true,"decision_id":stage["harvest"]["decision_id"],"feeding":feeding});
        if early {
            assert_eq!(
                session.preview_c105_harvest(&input).unwrap()["affordable"],
                true
            );
            assert_eq!(session.view(), stage);
        }
        session.harvest(&input).unwrap();
        let stage = session.view();
        let input = json!({"cube_cutter":true,"decision_id":stage["harvest"]["decision_id"],
            "breeding":{"births":[]},"c105_after_breeding":late});
        if late {
            assert_eq!(stage["c105_checkpoint"], "after_breeding");
            assert_eq!(
                session.preview_c105_harvest(&input).unwrap()["affordable"],
                true
            );
            assert_eq!(session.view(), stage);
        } else {
            assert!(stage["c105_checkpoint"].is_null());
            let mut invalid = input.clone();
            invalid["c105_after_breeding"] = json!(true);
            assert!(session.harvest(&invalid).is_err());
            assert_eq!(session.view(), stage);
        }
        session.harvest(&input).unwrap();
        let saved = session.export_save().unwrap();
        let loaded = Game::load_json(&saved["game"].to_string()).unwrap();
        let owner = &loaded.public.players[0];
        assert_eq!(owner.bonus_points, 1);
        assert_eq!(owner.supply.wood, 1);
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&loaded.save_json().unwrap()).unwrap(),
            saved["game"]
        );
    }
}

use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest_and_trigger_ops::AssetValuePurchase;
use agricola_re_ai::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestFollowUpAction};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn real_game(owner: usize, d099_owner: Option<usize>) -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("B082").is_none());
    set.definitions.push(CardDefinition {
        id: "B082".into(),
        kind: CardKind::MinorImprovement,
        use_limit: None,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PostHarvestBuildingResourcePurchase],
        post_play: PostPlayDestination::PlayedArea,
    });
    let mut hands: [Vec<String>; 2] = Default::default();
    hands[owner].push("B082".into());
    if let Some(seat) = d099_owner {
        assert!(set.definition("D099").is_some());
        hands[seat].push("D099".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !matches!(c.id.as_str(), "B082" | "D099"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = (seat == owner && kind == CardKind::MinorImprovement)
                || (d099_owner == Some(seat) && kind == CardKind::Occupation);
            let take = if reserved { 6 } else { 7 };
            hand.extend(cards.by_ref().take(take).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(Config::default(), set, hands.to_vec(), owner)
        .unwrap()
}

fn gather(game: &Game) -> Action {
    let available = game.available_spaces();
    let priorities = if game.public.active_player == 0 {
        [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::GrainSeeds,
        ]
    } else {
        [
            Space::ClayPit,
            Space::GrainSeeds,
            Space::ReedBank,
            Space::Forest,
            Space::DayLaborer,
        ]
    };
    Action {
        space: priorities
            .into_iter()
            .find(|s| available.contains(s))
            .unwrap(),
        detail: Detail::None,
    }
}

fn answer(purchase: Option<AssetValuePurchase>) -> PendingResolution {
    PendingResolution::HarvestDecisionWindow {
        choice: if purchase.is_some() {
            HarvestDecisionChoice::Accept
        } else {
            HarvestDecisionChoice::Decline
        },
        chosen_follow_up: purchase.map(HarvestFollowUpAction::PurchaseBuildingResource),
        sites: vec![],
    }
}

#[test]
fn b082_real_harvest_one_purchase_or_decline_and_save_replay() {
    let mut game = real_game(0, None);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B082".into(),
        },
    })
    .unwrap();
    while !game.will_harvest_after_work() {
        assert!(game.public.round <= 4 && !game.has_pending());
        game.apply(gather(&game)).unwrap();
    }
    let mut headless = game.clone();
    headless.apply(gather(&game)).unwrap();
    assert_eq!(headless.public.round, 5);
    let Transition::Paused(offer) = game.apply_with_decisions(gather(&game)).unwrap() else {
        panic!("missing purchase offer");
    };
    assert_eq!(game.public.round, 4);
    assert_eq!(offer.player, 0);
    let PendingKind::HarvestDecisionWindow(payload) = offer.kind else {
        panic!("wrong choice kind")
    };
    assert_eq!(payload.offer.card_id, "B082");
    assert_eq!(payload.follow_up_choices.len(), 4);
    let paused = game.save_json().unwrap();
    let mut invalid = Game::load_json(&paused).unwrap();
    assert!(invalid
        .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Accept,
            chosen_follow_up: None,
            sites: vec![],
        })
        .is_err());
    assert_eq!(invalid.save_json().unwrap(), paused);
    for purchase in std::iter::once(None).chain(AssetValuePurchase::ALL.into_iter().map(Some)) {
        let mut branch = Game::load_json(&paused).unwrap();
        assert_eq!(
            branch.resolve_pending_and_resume(answer(purchase)).unwrap(),
            Transition::Completed
        );
        assert_eq!(branch.public.round, 5);
        assert!(!branch.has_pending());
        for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            assert_eq!(
                branch.public.players[0].supply.get(good),
                headless.public.players[0].supply.get(good)
                    + u32::from(purchase.is_some_and(|item| item.good() == good)),
            );
        }
        assert_eq!(
            branch.public.players[0].supply.food
                + purchase.map_or(0, AssetValuePurchase::food_cost),
            headless.public.players[0].supply.food
        );
        assert_eq!(
            branch.public.players[1].supply,
            headless.public.players[1].supply
        );
        let save = branch.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        assert!(branch.resolve_pending_and_resume(answer(purchase)).is_err());
    }
}

fn web_final_worker_game(owner: usize, d099_owner: Option<usize>) -> Game {
    web_final_worker_game_with_clay(owner, d099_owner, true)
}

fn web_final_worker_game_with_clay(
    owner: usize,
    d099_owner: Option<usize>,
    collect_clay: bool,
) -> Game {
    let mut game = real_game(owner, d099_owner);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B082".into(),
        },
    })
    .unwrap();
    let target = if d099_owner.is_some() { 14 } else { 4 };
    while game.public.round != target || !game.will_harvest_after_work() {
        assert!(game.public.round <= target && !game.has_pending());
        let active = game.public.active_player;
        let available = game.available_spaces();
        let round = game.public.round;
        let action = if round == 2
            && d099_owner == Some(active)
            && game.cards.hands[active].iter().any(|c| c == "D099")
            && available.contains(&Space::Lessons)
        {
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "D099".into(),
                },
            }
        } else if round + 1 == target && active == 1 && available.contains(&Space::MeetingPlace) {
            Action {
                space: Space::MeetingPlace,
                detail: Detail::None,
            }
        } else if collect_clay
            && d099_owner == Some(active)
            && game.public.players[active].supply.clay < 3
            && available.contains(&Space::ClayPit)
        {
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            }
        } else if active == owner && available.contains(&Space::DayLaborer) {
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            }
        } else if active != owner && available.contains(&Space::ReedBank) {
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            }
        } else if !collect_clay && active == owner && gather(&game).space == Space::ClayPit {
            Action {
                space: [Space::GrainSeeds, Space::ReedBank, Space::Forest]
                    .into_iter()
                    .find(|space| available.contains(space))
                    .unwrap(),
                detail: Detail::None,
            }
        } else {
            gather(&game)
        };
        game.apply(action).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|c| c == "B082"));
    if let Some(seat) = d099_owner {
        assert!(game.public.players[seat]
            .played_cards
            .iter()
            .any(|c| c == "D099"));
    }
    game
}

fn web_after_breeding(game: &Game) -> agricola_re_ai::web::Session {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let mut web = Session::new(game.config.clone()).unwrap();
    let mut snapshot = web.export_save().unwrap();
    snapshot["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    if let Some(path) = std::env::var_os("B082_CHROME_FIXTURE") {
        if game.public.round == 4
            && game.public.players[0]
                .played_cards
                .iter()
                .any(|c| c == "B082")
        {
            std::fs::write(
                path,
                json!({
                    "save_text":snapshot.to_string(), "last_space":gather(game).space,
                })
                .to_string(),
            )
            .unwrap();
        }
    }
    web.import_save(&snapshot).unwrap();
    web.play(&json!({"space":gather(game).space,"detail":"None"}))
        .unwrap();
    assert_eq!(web.view()["harvest"]["phase"], "feeding");
    assert_eq!(web.view()["decision"], serde_json::Value::Null);
    web.harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    assert_eq!(web.view()["harvest"]["phase"], "breeding");
    assert_eq!(web.view()["decision"], serde_json::Value::Null);
    let p = serde_json::from_value(web.view()["harvest"]["preview"]["players"][0].clone()).unwrap();
    web.harvest(&json!({"breeding":BreedingPlan::simple(&p)}))
        .unwrap();
    web
}

fn web_game_after_save(web: &agricola_re_ai::web::Session) -> Game {
    let save = web.export_save().unwrap();
    Game::load_json(&save["game"].to_string()).unwrap()
}

#[test]
fn b082_web_feeds_and_breeds_before_presenting_owner_purchase() {
    use serde_json::json;
    let mut web = web_after_breeding(&web_final_worker_game(0, None));
    let decision = web.view()["decision"].clone();
    assert_eq!(decision["type"], "asset_value_purchase");
    let id = decision["decision_id"].as_u64().unwrap();
    assert!(web
        .resolve_decision(&json!({"decision_id":id,"b082_purchase":["wood","stone"]}))
        .is_err());
    assert_eq!(web.view()["decision"], decision);
    assert!(web
        .resolve_decision(&json!({"decision_id":id+1,"b082_purchase":"wood"}))
        .is_err());
    for resource in [json!("wood"), serde_json::Value::Null] {
        let mut branch = web.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"b082_purchase":resource}))
            .unwrap();
        let save = branch.export_save().unwrap();
        let after = Game::load_json(&save["game"].to_string()).unwrap();
        assert_eq!(after.public.round, 5);
        assert!(!after.has_pending());
    }
}

#[test]
fn b082_web_r14_keeps_d099_and_auto_declines_only_the_cpu_purchase() {
    use serde_json::json;
    for (buyer, potter) in [(0, 0), (1, 0), (0, 1)] {
        let mut web = web_after_breeding(&web_final_worker_game(buyer, Some(potter)));
        let mut decided = vec![];
        if buyer == 0 {
            let offer = web.view()["decision"].clone();
            assert_eq!(offer["type"], "asset_value_purchase");
            web.resolve_decision(&json!({
                "decision_id":offer["decision_id"],"b082_purchase":"stone"
            }))
            .unwrap();
            decided.push(offer["decision_id"].clone());
        }
        if potter == 0 {
            let offer = web.view()["decision"].clone();
            assert_eq!(offer["type"], "final_harvest_bonus");
            assert!(!decided.contains(&offer["decision_id"]));
            web.resolve_decision(&json!({"decision_id":offer["decision_id"],"count":1}))
                .unwrap();
        }
        let after = web_game_after_save(&web);
        assert!(after.public.finished);
        assert!(!after.has_pending());
        assert_eq!(
            after.public.players[potter].bonus_points,
            if potter == 0 { 1 } else { 2 }
        );
        assert_eq!(
            after.public.players[buyer].supply.stone,
            u32::from(buyer == 0)
        );
    }
}

#[test]
fn b082_web_cpu_purchase_does_not_block_r5() {
    let game = web_final_worker_game(1, None);
    let after = web_game_after_save(&web_after_breeding(&game));
    assert_eq!(after.public.round, 5);
    assert!(!after.has_pending());
    assert_eq!(after.public.players[1].supply.stone, 0);
}

#[test]
fn b082_web_buys_the_first_clay_before_d099_or_declines_both() {
    use serde_json::json;
    let game = web_final_worker_game_with_clay(0, Some(0), false);
    assert_eq!(game.public.players[0].supply.clay, 0);
    let web = web_after_breeding(&game);
    let offer = web.view()["decision"].clone();
    assert_eq!(offer["type"], "asset_value_purchase");
    for buy in [true, false] {
        let mut branch = web.clone();
        branch
            .resolve_decision(&json!({
                "decision_id":offer["decision_id"],
                "b082_purchase":buy.then_some("clay"),
            }))
            .unwrap();
        if buy {
            let bonus = branch.view()["decision"].clone();
            assert_eq!(bonus["type"], "final_harvest_bonus");
            assert_eq!(bonus["maximum"], 1);
            assert_ne!(bonus["decision_id"], offer["decision_id"]);
            branch
                .resolve_decision(&json!({"decision_id":bonus["decision_id"],"count":1}))
                .unwrap();
        }
        let end = web_game_after_save(&branch);
        assert!(end.public.finished);
        assert_eq!(end.public.players[0].bonus_points, i32::from(buy));
        assert_eq!(end.public.players[0].supply.clay, 0);
    }
}

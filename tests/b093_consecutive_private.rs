use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Config, Game, Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
};

fn funded_r1(players: usize, top_up: bool) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition("B093").is_none());
    set.definitions.push(CardDefinition {
        id: "B093".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 },
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::Sow, RoundSpaceGrantedAction::Fence],
            }),
            from_supply: true,
        }],
    });
    let mut hands = vec![Vec::new(); players];
    hands[0].push("B093".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut available = set
            .definitions
            .iter()
            .filter(|d| d.kind == kind && d.id != "B093");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                available
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::Occupation))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: if top_up {
            Space::DayLaborer
        } else {
            Space::Forest
        },
        detail: Detail::None,
    })
    .unwrap();
    for _ in 1..players {
        let legal = game.legal_spaces();
        let space = [
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(
        game.public.players[0].supply.food,
        if top_up { 4 } else { 2 }
    );
    game
}

#[test]
fn paid_food_goes_on_exactly_the_next_two_to_four_spaces() {
    let play = |rounds| Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationWithRoundSpaces {
            card_id: "B093".into(),
            rounds,
        },
    };
    for players in [2, 3, 4] {
        let game = funded_r1(players, true);
        for rounds in [vec![], vec![2], vec![3, 4], vec![2, 4], vec![2, 3, 4, 5, 6]] {
            let mut wrong = game.clone();
            assert!(wrong.apply(play(rounds)).is_err());
            assert_eq!(wrong.save_json().unwrap(), game.save_json().unwrap());
        }
        for count in 2..=4 {
            let mut branch = game.clone();
            let targets: Vec<_> = (2..=1 + count).collect();
            branch.apply(play(targets.clone())).unwrap();
            let owner = &branch.public.players[0];
            assert_eq!(owner.supply.food, 4 - u32::from(count));
            assert_eq!(
                owner
                    .round_space_deliveries
                    .keys()
                    .copied()
                    .collect::<Vec<_>>(),
                targets
            );
            for reserved in owner.round_space_deliveries.values() {
                assert_eq!(reserved.len(), 1);
                assert_eq!(
                    reserved[0].payload,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1
                    }
                );
            }
            let save = branch.save_json().unwrap();
            assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        }
    }
}

#[test]
fn web_request_preserves_exact_consecutive_funding() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let board = funded_r1(3, true);
    let mut session = Session::new(board.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(
        session.view()["detail_hints"]["lessons"]["b093_rounds"],
        json!([[2, 3], [2, 3, 4], [2, 3, 4, 5]])
    );
    let before = session.export_save().unwrap();
    let request = |rounds| {
        json!({
            "space": "lessons",
            "detail": {"PlayOccupationWithRoundSpaces":{"card_id":"B093","rounds":rounds}}
        })
    };
    assert!(session.play(&request(vec![3, 4])).is_err());
    assert_eq!(session.export_save().unwrap(), before);
    session.play(&request(vec![2, 3, 4])).unwrap();
    let saved = session.export_save().unwrap();
    let result = Game::load_json(&saved["game"].to_string()).unwrap();
    let player = &result.public.players[0];
    assert_eq!(player.supply.food, 1);
    assert_eq!(
        player
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [2, 3, 4]
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result.save_json().unwrap()).unwrap(),
        saved["game"]
    );
    let pending = session.view()["decision"].clone();
    assert_eq!(pending["type"], "b093_round_action");
    let id = &pending["decision_id"];
    assert!(session.resolve_decision(&json!({"decision_id":id,"b093_option":null,"b093_detail":{"Sow":{"plantings":[],"bake":0}}})).is_err());
    assert_eq!(session.export_save().unwrap(), saved);
    session
        .resolve_decision(&json!({"decision_id":id,"b093_option":null}))
        .unwrap();
    let collected = session.export_save().unwrap();
    let result = Game::load_json(&collected["game"].to_string()).unwrap();
    assert_eq!(result.public.round, 2);
    assert_eq!(result.public.players[0].supply.food, 2);
    assert_eq!(
        result.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [3, 4]
    );
    assert!(!result.has_pending());
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result.save_json().unwrap()).unwrap(),
        collected["game"]
    );
}

#[test]
fn consecutive_choices_never_skip_the_next_round_or_target_round_fifteen() {
    let target = RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 };
    assert!(target.validate_selection(12, &[13, 14]).is_ok());
    for rounds in [vec![], vec![14], vec![14, 15], vec![13, 14, 15]] {
        assert!(target.validate_selection(13, &rounds).is_err());
    }
}

#[test]
fn web_quotes_only_the_number_of_rounds_the_player_can_fund() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let board = funded_r1(3, false);
    let mut session = Session::new(board.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    let before = session.export_save().unwrap();
    assert_eq!(
        session.view()["detail_hints"]["lessons"]["b093_rounds"],
        json!([[2, 3]])
    );
    assert!(session.play(&json!({"space":"lessons","detail":{"PlayOccupationWithRoundSpaces":{"card_id":"B093","rounds":[2,3,4]}}})).is_err());
    assert_eq!(session.export_save().unwrap(), before);
    session.play(&json!({"space":"lessons","detail":{"PlayOccupationWithRoundSpaces":{"card_id":"B093","rounds":[2,3]}}})).unwrap();
    let saved = session.export_save().unwrap();
    let result = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(result.public.players[0].supply.food, 0);
    assert_eq!(
        result.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [2, 3]
    );
    assert!(matches!(
        result.pending().map(|pending| &pending.kind),
        Some(agricola_re_ai::pending::PendingKind::RoundSpace { round: 2, entries })
            if entries.iter().any(|entry| entry.card_id == "B093")
    ));
}

#[test]
#[ignore = "Run explicitly to regenerate Chromium fixtures"]
fn export_b093_first_play_fixtures() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let file = std::env::var_os("AGRI_B093_FIXTURE_FILE").unwrap();
    let save = |top_up| {
        let board = funded_r1(3, top_up);
        let session = Session::new(board.config.clone()).unwrap();
        let mut wrapper = session.export_save().unwrap();
        wrapper["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
        // Keep the inner save as a string so Chromium won't round u64 seeds.
        serde_json::to_string(&wrapper).unwrap()
    };
    let fixtures = json!({"funded": save(true), "constrained": save(false)});
    std::fs::write(file, fixtures.to_string()).unwrap();
}

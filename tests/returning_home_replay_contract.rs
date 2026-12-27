use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::returning_home::ReturningHomeStage;
use serde_json::{json, Value};

#[test]
fn real_four_player_harvest_preserves_the_pending_returning_home_continuation() {
    use agricola_re_ai::cards::CardKind;
    use agricola_re_ai::pending::{Continuation, PendingResolution, Transition};

    let cards = card_set_for_game(4, true);
    assert!(cards.definition("A152").is_some());
    let mut hands = vec![vec!["A152".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|def| def.kind == kind && def.id != "A152");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|def| def.id.clone()));
        }
    }
    let config = Config {
        players: 4,
        seed: 152,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let decline = || PendingResolution::Custom {
        payload: json!({"action":"decline"}),
    };
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        let spaces = [
            if round == 1 {
                Space::Lessons
            } else {
                Space::DayLaborer
            },
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::Copse,
            Space::Grove,
        ];
        for (n, space) in spaces.into_iter().enumerate() {
            assert_eq!(game.public.active_player, n % 4);
            assert!(game.available_spaces().contains(&space));
            let detail = if round == 1 && n == 0 {
                Detail::PlayOccupation {
                    card_id: "A152".into(),
                }
            } else {
                Detail::None
            };
            let step = game.apply_with_decisions(Action { space, detail }).unwrap();
            if round > 1 && n == 7 {
                assert!(matches!(step, Transition::Paused(_)));
            } else {
                assert_eq!(step, Transition::Completed);
            }
        }
        if matches!(round, 2 | 3) {
            assert_eq!(
                game.resolve_pending_and_resume(decline()).unwrap(),
                Transition::Completed
            );
        }
    }

    let pending = game
        .pending()
        .expect("normal R4 Night-School decision before harvest");
    assert_eq!(pending.player, 0);
    assert!(matches!(
        pending.continuation,
        Continuation::ReturningHome(_)
    ));
    assert_eq!(game.public.returning_home.placements.len(), 8);
    let saved = game.save_json().unwrap();
    let mut loaded = Game::load_json(&saved)
        .expect("ordinary pending save must reproduce the home continuation");
    assert_eq!(loaded.pending(), Some(pending));
    assert_eq!(loaded.public.returning_home, game.public.returning_home);
    for branch in [&mut game, &mut loaded] {
        assert_eq!(
            branch.resolve_pending_and_resume(decline()).unwrap(),
            Transition::Completed
        );
        assert_eq!(branch.public.round, 5);
    }
    assert_eq!(loaded.public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("canonical replay through the recorded owner answer");
    assert_eq!(replay.public.returning_home, game.public.returning_home);
    assert_eq!(replay.public, game.public);
}

#[test]
fn ordinary_save_requires_the_same_returning_workers_and_home_progress_as_replay() {
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .unwrap();
    let first = game.public.active_player;
    for space in [Space::Forest, Space::Fishing] {
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let home = &game.public.returning_home;
    assert_eq!(home.placements.len(), 2);
    assert_eq!(home.placements[0].owner, first);
    assert_eq!(home.placements[1].owner, 1 - first);
    assert_eq!(home.placements[0].space, Space::Forest);
    assert_eq!(home.placements[1].space, Space::Fishing);
    assert!(!home.workers_returned);
    assert!(home.completed_stages.is_empty());

    let saved = game.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.public.returning_home, *home);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public.returning_home, *home);

    let original: Value = serde_json::from_str(&saved).unwrap();
    let mut without_ledger = original.clone();
    without_ledger["public"]
        .as_object_mut()
        .unwrap()
        .remove("returning_home");
    let reconstructed = Game::load_json(&without_ledger.to_string()).unwrap();
    assert_eq!(reconstructed.public.returning_home, *home);

    type LedgerMutation = (&'static str, fn(&mut Value));
    let mutations: [LedgerMutation; 7] = [
        ("owner", |home| {
            let owner = home["placements"][0]["owner"].as_u64().unwrap();
            home["placements"][0]["owner"] = json!(1 - owner);
        }),
        ("origin", |home| {
            home["placements"][0]["space"] = json!(Space::DayLaborer);
        }),
        ("order", |home| {
            home["placements"].as_array_mut().unwrap().swap(0, 1);
        }),
        ("person kind", |home| {
            home["placements"][0]["is_newborn"] = json!(true);
        }),
        ("return boundary", |home| {
            home["workers_returned"] = json!(true);
        }),
        ("stage", |home| {
            home["completed_stages"] = json!([ReturningHomeStage::DuringReturningHome]);
        }),
        ("omitted placement", |home| {
            home["placements"].as_array_mut().unwrap().pop();
        }),
    ];
    for (label, change) in mutations {
        let mut inconsistent = original.clone();
        change(&mut inconsistent["public"]["returning_home"]);
        let result = Game::load_json(&inconsistent.to_string());
        assert!(result.is_err(), "{label} must agree with canonical replay");
        assert!(
            result
                .unwrap_err()
                .contains("returning-home ledger differs"),
            "{label}: failed before the returning-home comparison"
        );
    }
}

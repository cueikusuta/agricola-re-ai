//! This fixture adds B092 to its own card set, never to the standard pool.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Config, Game, Space};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::web::Session;
use serde_json::json;

fn owner_action(game: &mut Game, action: Action) {
    assert_eq!(game.public.active_player, 0);
    game.apply(action).unwrap();
    while game.public.active_player != 0 {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::GrainSeeds,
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
}

fn sheep_market(game: &Game) -> Action {
    let n = game.public.animal_accumulations[&Space::SheepMarket];
    Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, n)),
    }
}

fn before_round_four() -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("B092").is_none());
    set.definitions.push(CardDefinition {
        id: "B092".into(),
        kind: CardKind::Occupation,
        points: 0,
        cost: vec![],
        effects: vec![CardEffect::AfterWorkerSpaceFamilyGrowth {
            space: Space::SheepMarket,
            food_amount: 0,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    let mut hands = vec![vec!["B092".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B092");
        hands[0].extend(
            cards
                .by_ref()
                .take(if kind == CardKind::Occupation { 6 } else { 7 })
                .map(|c| c.id.clone()),
        );
        hands[1].extend(cards.take(7).map(|c| c.id.clone()));
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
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
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B092".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        ),
        (Space::ReedBank, Detail::None),
    ] {
        owner_action(&mut game, Action { space, detail });
    }
    game
}

#[test]
fn round_four_does_not_offer_growth_and_round_five_does() {
    let mut game = before_round_four();
    assert_eq!(game.public.round, 4);
    let action = sheep_market(&game);
    let mut preview = game.clone();
    assert!(matches!(
        preview.apply_with_decisions(action.clone()).unwrap(),
        Transition::Completed
    ));
    owner_action(&mut game, action);
    owner_action(
        &mut game,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
    );
    assert_eq!(game.public.round, 5);
    let action = sheep_market(&game);
    assert!(matches!(
        game.apply_with_decisions(action).unwrap(),
        Transition::Paused(_)
    ));
    let paused = game.save_json().unwrap();
    for confirmed in [true, false] {
        let mut result = Game::load_json(&paused).unwrap();
        result
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed":confirmed}),
            })
            .unwrap();
        assert_eq!(
            result.public.players[0].family,
            if confirmed { 3 } else { 2 }
        );
        assert_eq!(result.public.players[0].newborns, u8::from(confirmed));
        assert_eq!(result.public.workers_placed[0], 1);
        let save = result.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}

fn simple(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn final_worker_web_growth_changes_the_harvest_quote_and_replays_manual_plans() {
    let mut game = before_round_four();
    while game.public.round < 6 {
        let space = if game.legal_spaces().contains(&Space::Forest) {
            Space::Forest
        } else {
            Space::ReedBank
        };
        owner_action(&mut game, simple(space));
    }
    game.apply(simple(Space::Forest)).unwrap();
    assert_eq!(game.public.active_player, 1);
    game.apply(simple(Space::MeetingPlace)).unwrap();
    game.apply(simple(Space::ReedBank)).unwrap();
    game.apply(simple(Space::DayLaborer)).unwrap();
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 1);
    game.apply(simple(Space::DayLaborer)).unwrap();
    game.apply(simple(Space::ReedBank)).unwrap();
    game.apply(simple(Space::Fishing)).unwrap();
    assert_eq!(game.public.active_player, 0);
    let action = sheep_market(&game);
    for (confirmed, owed_food, family) in [(false, 4, 2), (true, 5, 3)] {
        let mut session = Session::new(game.config.clone()).unwrap();
        let mut save = session.export_save().unwrap();
        save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        session.import_save(&save).unwrap();
        session
            .play(&json!({"space":action.space,"detail":action.detail}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "b092_family_growth");
        assert_eq!(offer["cancellable"], true);
        // As with the existing staged Cattle sequence, saves are temporarily
        // disabled rather than dropping the chosen action or its answers.
        assert!(session.export_save().is_err());
        session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"confirmed":confirmed}))
            .unwrap();
        assert_eq!(session.view()["feeding_hints"]["owed_food"], owed_food);
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        session.harvest(&json!({"breeding":{"births":[]}})).unwrap();
        let saved = session.export_save().unwrap();
        let result = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(result.public.round, 8);
        assert_eq!(result.public.players[0].family, family);
        assert_eq!(result.public.players[0].newborns, 0);
        let mut restored = Session::new(game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.export_save().unwrap(), saved);
    }
}

#[test]
fn sheep_market_uses_effective_housing_not_just_physical_rooms() {
    use agricola_re_ai::model::Tile;
    let mut game = before_round_four();
    owner_action(&mut game, simple(Space::Forest));
    owner_action(&mut game, simple(Space::ReedBank));
    assert_eq!(game.public.round, 5);
    // Synthetic housing contrast, not a saved-game fixture.
    game.public.players[0].farm[1].tile = Tile::Empty;
    let action = sheep_market(&game);
    let mut no_room = game.clone();
    assert!(matches!(
        no_room.apply_with_decisions(action.clone()).unwrap(),
        Transition::Completed
    ));
    game.public.players[0].extra_housing = 1;
    assert_eq!(game.public.players[0].rooms(), 2);
    assert!(matches!(
        game.apply_with_decisions(action).unwrap(),
        Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"confirmed":true}),
    })
    .unwrap();
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].newborns, 1);
}

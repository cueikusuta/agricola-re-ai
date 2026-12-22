use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn lessons(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.into(),
        },
    }
}

fn game_with_occupations(additional: bool, ids: [&str; 2]) -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![ids.iter().map(|id| (*id).into()).collect(), vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !ids.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                5
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 22,
            additional_action_space_enabled: additional,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn before_placement(additional: bool) -> Game {
    let mut game = game_with_occupations(additional, ["D092", "E113"]);
    let build = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    };
    for [first, second] in [
        [work(Space::Forest), work(Space::ReedBank)],
        [work(Space::Forest), work(Space::ReedBank)],
        [build, lessons("D092")],
        [lessons("E113"), work(Space::ReedBank)],
    ] {
        game.apply(first).unwrap();
        game.apply(work(Space::ClayPit)).unwrap();
        game.apply(second).unwrap();
        game.apply(work(Space::DayLaborer)).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (5, 0));
    game
}

#[test]
fn godmother_after_the_actual_d092_growth() {
    let mut game = before_placement(false);
    let before = game.public.players[0].supply.vegetable;
    let Transition::Paused(choice) = game.apply_with_decisions(work(Space::Fishing)).unwrap()
    else {
        panic!("expected D092");
    };
    assert!(
        matches!(choice.kind, PendingKind::Custom { source_card, .. } if source_card == "D092")
    );
    for confirm in [false, true] {
        let mut g = Game::load_json(&game.save_json().unwrap()).unwrap();
        g.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": confirm}),
        })
        .unwrap();
        let save = g.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        let p = &g.public.players[0];
        assert_eq!(p.family, 2 + u8::from(confirm));
        assert_eq!(p.supply.vegetable, before + u32::from(confirm));
    }
}

fn finish_round(game: &mut Game) {
    let round = game.public.round;
    while game.public.round == round {
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::ReedBank,
            Space::Forest,
            Space::ClayPit,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| game.legal_spaces().contains(space))
        .expect("available ordinary move");
        game.apply(work(space)).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
}

#[test]
fn godmother_rewards_the_owners_wishes_once_and_not_the_other_seat() {
    let mut game = before_placement(false);
    while !game.legal_spaces().contains(&Space::FamilyGrowthWithRoom) {
        assert!(game.public.round < 8);
        finish_round(&mut game);
    }
    let before = game.public.players[0].supply.vegetable;
    game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].supply.vegetable, before + 1);
    finish_round(&mut game);
    while !game.legal_spaces().contains(&Space::FamilyGrowthNoRoom) {
        assert!(game.public.round < 14);
        finish_round(&mut game);
    }
    let owner_vegetables = game.public.players[0].supply.vegetable;
    let other_vegetables = game.public.players[1].supply.vegetable;
    game.apply(work(Space::DayLaborer)).unwrap();
    game.apply(work(Space::FamilyGrowthNoRoom)).unwrap();
    assert_eq!(game.public.players[1].family, 3);
    assert_eq!(game.public.players[1].supply.vegetable, other_vegetables);
    assert_eq!(game.public.players[0].supply.vegetable, owner_vegetables);
    finish_round(&mut game);
    let before = game.public.players[0].supply.vegetable;
    game.apply(work(Space::FamilyGrowthNoRoom)).unwrap();
    assert_eq!(game.public.players[0].family, 4);
    assert_eq!(game.public.players[0].supply.vegetable, before + 1);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn godmother_rewards_the_two_player_modest_growth() {
    let mut game = before_placement(true);
    assert!(game.legal_spaces().contains(&Space::ModestFamilyGrowth));
    let before = game.public.players[0].supply.vegetable;
    game.apply(work(Space::ModestFamilyGrowth)).unwrap();
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].supply.vegetable, before + 1);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn godmother_rewards_the_paid_a093_room_followup_only_on_acceptance() {
    let mut game = game_with_occupations(false, ["A093", "E113"]);
    for [first, second] in [
        [work(Space::Forest), work(Space::ReedBank)],
        [work(Space::Forest), work(Space::ReedBank)],
        [lessons("A093"), work(Space::GrainSeeds)],
    ] {
        game.apply(first).unwrap();
        game.apply(work(Space::ClayPit)).unwrap();
        game.apply(second).unwrap();
        game.apply(work(Space::DayLaborer)).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (4, 0));
    game.apply(lessons("E113")).unwrap();
    game.apply(work(Space::DayLaborer)).unwrap();
    let Transition::Paused(choice) = game
        .apply_with_decisions(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .unwrap()
    else {
        panic!("expected A093 after building an actual room");
    };
    assert!(
        matches!(choice.kind, PendingKind::Custom { source_card, .. } if source_card == "A093")
    );
    let paused = game.save_json().unwrap();
    let initial = &game.public.players[0].supply;
    for confirmed in [false, true] {
        let mut g = Game::load_json(&paused).unwrap();
        g.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": confirmed}),
        })
        .unwrap();
        let p = &g.public.players[0];
        assert_eq!(p.family, 2 + u8::from(confirmed));
        assert_eq!(p.supply.grain, initial.grain - u32::from(confirmed));
        assert_eq!(p.supply.wood, initial.wood - u32::from(confirmed));
        assert_eq!(p.supply.vegetable, initial.vegetable + u32::from(confirmed));
        let saved = g.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

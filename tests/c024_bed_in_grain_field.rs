use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, Space};

fn game_with_bed() -> Game {
    for seats in 2..=4 {
        assert!(card_set_for_game(seats, true).definition("C024").is_none());
    }
    let mut deck = card_set_for_game(2, true);
    // Verification-only: the shared deal never contains this card.
    deck.definitions.push(CardDefinition {
        id: "C024".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumFieldsWithCrop {
                    crop: Crop::Grain,
                    number: 1,
                },
            },
            CardEffect::ScheduleNextHarvestGrowth,
        ],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    });
    assert!(deck.definition("C108").is_some());
    let mut hands = vec![vec!["C024".to_owned(), "C108".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = deck
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !matches!(card.id.as_str(), "C024" | "C108"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 { 6 } else { 7 };
            hand.extend(definitions.by_ref().take(n).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            ..Config::default()
        },
        deck,
        hands,
        0,
    )
    .unwrap()
}

fn play(game: &mut Game, space: Space, detail: Detail) {
    let actor = game.public.active_player;
    let round = game.public.round;
    game.apply(Action { space, detail })
        .unwrap_or_else(|err| panic!("R{round} seat{actor} {space:?}: {err}"));
}

fn fallback(game: &Game) -> Space {
    let legal = game.legal_spaces();
    [
        Space::DayLaborer,
        Space::ClayPit,
        Space::Fishing,
        Space::ReedBank,
        Space::Forest,
        Space::GrainSeeds,
        Space::WesternQuarry,
        Space::EasternQuarry,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .expect("a base fallback")
}

fn bed() -> Detail {
    Detail::PlayMinor {
        card_id: "C024".to_owned(),
    }
}

fn until_harvest(room_before_r7: bool) -> Game {
    until_harvest_with_last_worker(room_before_r7, false, false)
}

fn until_harvest_with_last_worker(
    room_before_r7: bool,
    human_last: bool,
    skip_harvest: bool,
) -> Game {
    let mut game = game_with_bed();
    let before = game.save_json().unwrap();
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: bed()
        })
        .is_err());
    assert_eq!(game.save_json().unwrap(), before);
    let mut planted = false;
    let mut purchased = false;
    while game.public.round < 7 || !game.will_harvest_after_work() {
        assert!(game.public.round <= 7);
        let p = &game.public.players[0];
        let round = game.public.round;
        let legal = game.legal_spaces();
        let action = if skip_harvest
            && game.public.active_player == 0
            && round >= 6
            && p.supply.food > 0
            && !p.c108_next_harvest_skip.armed
            && legal.contains(&Space::Lessons)
        {
            Some((
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C108".to_owned(),
                },
            ))
        } else if human_last
            && round == 6
            && game.public.active_player == 1
            && legal.contains(&Space::MeetingPlace)
        {
            Some((Space::MeetingPlace, Detail::None))
        } else if game.public.active_player == 0
            && p.farm_fields() == 0
            && legal.contains(&Space::Farmland)
        {
            Some((Space::Farmland, Detail::Plow { cell: 2 }))
        } else if game.public.active_player == 0
            && !planted
            && p.supply.grain == 0
            && legal.contains(&Space::GrainSeeds)
        {
            Some((Space::GrainSeeds, Detail::None))
        } else if game.public.active_player == 0
            && !planted
            && p.farm_fields() == 1
            && p.supply.grain > 0
            && legal.contains(&Space::GrainUtilization)
        {
            planted = true;
            Some((
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            ))
        } else if game.public.active_player == 0
            && planted
            && !purchased
            && round >= 5
            && legal.contains(&Space::MeetingPlace)
        {
            purchased = true;
            Some((Space::MeetingPlace, bed()))
        } else if game.public.active_player == 0
            && p.supply.wood < 5
            && p.rooms() < 3
            && legal.contains(&Space::Forest)
        {
            Some((Space::Forest, Detail::None))
        } else if game.public.active_player == 0
            && p.supply.reed < 2
            && p.rooms() < 3
            && legal.contains(&Space::ReedBank)
        {
            Some((Space::ReedBank, Detail::None))
        } else if game.public.active_player == 0
            && room_before_r7
            && p.rooms() < 3
            && p.supply.wood >= 5
            && p.supply.reed >= 2
            && legal.contains(&Space::FarmExpansion)
        {
            Some((
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![6],
                    stables: vec![],
                },
            ))
        } else {
            None
        };
        let (space, detail) = action.unwrap_or_else(|| (fallback(&game), Detail::None));
        play(&mut game, space, detail);
        if purchased {
            let pending = game.public.players[0]
                .future_delivery_windows
                .pending_harvest_growth()
                .unwrap();
            assert_eq!(pending.target_harvest_round, Some(7));
            assert!(!pending.consumed);
        }
    }
    assert!(planted && purchased);
    assert_eq!(
        game.public.players[0].rooms(),
        if room_before_r7 { 3 } else { 2 }
    );
    assert_eq!(game.public.players[0].family, 2);
    game
}

#[test]
fn c024_next_harvest_room_growth_and_same_feeding_projection() {
    let mut game = until_harvest(true);
    let work = Action {
        space: fallback(&game),
        detail: Detail::None,
    };
    let before = game.save_json().unwrap();
    let preview = game.preview_harvest(&work, None).unwrap();
    assert_eq!(preview.players[0].family, 3);
    assert_eq!(preview.players[0].newborns, 1);
    assert_eq!(preview.players[1].family, 2);
    assert_eq!(game.save_json().unwrap(), before);
    game = Game::load_json(&before).unwrap();
    game.apply(work).unwrap();
    assert_eq!(game.public.round, 8);
    assert_eq!(game.public.players[0].family, 3);
    assert!(
        game.public.players[0]
            .future_delivery_windows
            .pending_harvest_growth()
            .unwrap()
            .consumed
    );
    while game.public.round <= 9 {
        let space = fallback(&game);
        play(&mut game, space, Detail::None);
    }
    assert_eq!(game.public.players[0].family, 3);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn c024_no_space_consumes_only_the_next_harvest_opportunity() {
    let mut game = until_harvest(false);
    let space = fallback(&game);
    play(&mut game, space, Detail::None);
    assert_eq!(game.public.players[0].family, 2);
    assert!(
        game.public.players[0]
            .future_delivery_windows
            .pending_harvest_growth()
            .unwrap()
            .consumed
    );
    while game.public.round <= 9 {
        let p = &game.public.players[0];
        let build = game.public.active_player == 0
            && p.rooms() < 3
            && p.supply.get(Good::Wood) >= 5
            && p.supply.get(Good::Reed) >= 2
            && game.legal_spaces().contains(&Space::FarmExpansion);
        let (space, detail) = if build {
            (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![6],
                    stables: vec![],
                },
            )
        } else {
            (fallback(&game), Detail::None)
        };
        play(&mut game, space, detail);
    }
    assert_eq!(game.public.players[0].rooms(), 3);
    assert_eq!(game.public.players[0].family, 2);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn c024_real_web_final_work_recalculates_feeding_before_commit_and_replay() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use agricola_re_ai::web::Session;
    use serde_json::json;

    for has_room in [false, true] {
        let game = until_harvest_with_last_worker(has_room, true, false);
        assert_eq!(game.public.active_player, 0);
        let mut web = Session::new(game.config.clone()).unwrap();
        let mut export = web.export_save().unwrap();
        export["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
        web.import_save(&export).unwrap();
        web.play(&json!({"space": fallback(&game), "detail": "None"}))
            .unwrap();
        let feed = web.view()["harvest"].clone();
        assert_eq!(feed["phase"], "feeding");
        assert_eq!(
            feed["preview"]["players"][0]["family"],
            2 + u8::from(has_room)
        );
        assert_eq!(
            feed["preview"]["players"][0]["newborns"],
            u8::from(has_room)
        );
        assert_eq!(feed["preview"]["players"][1]["family"], 2);
        web.harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let breeding = web.view()["harvest"].clone();
        assert_eq!(breeding["phase"], "breeding");
        let player = serde_json::from_value(breeding["preview"]["players"][0].clone()).unwrap();
        web.harvest(&json!({"breeding": BreedingPlan::simple(&player)}))
            .unwrap();
        let save = web.export_save().unwrap();
        let replay = Game::load_json(&save["game"].to_string()).unwrap();
        assert_eq!(replay.public.round, 8);
        assert_eq!(replay.public.players[0].family, 2 + u8::from(has_room));
        assert!(
            replay.public.players[0]
                .future_delivery_windows
                .pending_harvest_growth()
                .unwrap()
                .consumed
        );
    }
}

#[test]
fn c024_does_not_move_the_skipped_harvest_to_the_following_harvest() {
    let mut game = until_harvest_with_last_worker(true, false, true);
    assert!(game.public.players[0].c108_next_harvest_skip.armed);
    let work = Action {
        space: fallback(&game),
        detail: Detail::None,
    };
    assert_eq!(
        game.preview_harvest(&work, None).unwrap().players[0].family,
        2
    );
    game.apply(work).unwrap();
    assert_eq!(game.public.round, 8);
    assert!(!game.public.players[0].c108_next_harvest_skip.armed);
    assert!(
        game.public.players[0]
            .future_delivery_windows
            .pending_harvest_growth()
            .unwrap()
            .consumed
    );
    while game.public.round <= 9 {
        let space = fallback(&game);
        play(&mut game, space, Detail::None);
    }
    assert_eq!(game.public.players[0].family, 2);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

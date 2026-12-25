use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::Observation;
use agricola_re_ai::model::{Config, Game, Space};

fn apply(game: &mut Game, space: Space, detail: Detail) {
    let actor = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("seat {actor}, {space:?}: {error}"));
}

fn game_with_a141(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    // C140 包装の達人 (3+/4p occupation) joining the deal pool reshuffled the
    // 3p/4p decks, exhausting the old 256-seed window (the a054 precedent):
    // widen the search, keep the normally-dealt contract.
    (1..=2048)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                set.clone(),
            )
            .unwrap();
            game.cards.hands[game.public.active_player]
                .iter()
                .any(|id| id == "A141")
                .then_some(game)
        })
        .expect("A141 dealt to a starting player")
}

fn check_round(players: usize, omitted: &[Space]) {
    let mut game = game_with_a141(players);
    let owner = game.public.active_player;
    let initial_veg = game
        .public
        .players
        .iter()
        .map(|p| p.supply.vegetable)
        .collect::<Vec<_>>();
    apply(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A141".to_owned(),
        },
    );
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "A141"));
    for space in [Space::DayLaborer, Space::GrainSeeds] {
        if !omitted.contains(&space) {
            assert_ne!(game.public.active_player, owner);
            apply(&mut game, space, Detail::None);
        }
    }
    let max_filler_round = game.public.round;
    let safe = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::MeetingPlace,
        Space::Farmland,
        Space::Grove,
        Space::Hollow,
    ];
    let mut remaining = safe.into_iter();
    while game.public.round == max_filler_round {
        let legal = game.legal_spaces();
        let space = remaining
            .find(|s| legal.contains(s))
            .expect("normal action space in the starting round");
        let detail = if space == Space::Farmland {
            Detail::Plow { cell: 2 }
        } else {
            Detail::None
        };
        apply(&mut game, space, detail);
    }
    assert_eq!(game.public.round, 2);
    for (seat, acquired) in initial_veg.iter().enumerate() {
        assert_eq!(
            game.public.players[seat].supply.vegetable,
            acquired + u32::from(omitted.is_empty() && seat == owner),
            "{players} players, omit {omitted:?}, seat {seat}"
        );
    }
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn a141_normal_deal_and_return_home_owner_gain() {
    assert!(card_set_for_game(2, true).definition("A141").is_none());
    for players in [3, 4] {
        check_round(players, &[]);
        check_round(players, &[Space::DayLaborer]);
        check_round(players, &[Space::GrainSeeds]);
        check_round(players, &[Space::DayLaborer, Space::GrainSeeds]);
    }
}

#[test]
fn a141_actual_returning_home_gain_reaches_same_harvest_feeding() {
    let mut game = game_with_a141(3);
    let owner = game.public.active_player;
    apply(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A141".into(),
        },
    );
    while game.public.round < 4 {
        let space = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::MeetingPlace,
            Space::DayLaborer,
        ]
        .into_iter()
        .find(|s| game.legal_spaces().contains(s))
        .unwrap();
        apply(&mut game, space, Detail::None);
    }
    for s in [
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ] {
        apply(&mut game, s, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[owner].supply.vegetable, 0);
    let final_work = Action {
        space: Space::Fishing,
        detail: Detail::None,
    };
    let before = game.save_json().unwrap();
    let preview = game.preview_harvest(&final_work, None).unwrap();
    assert_eq!(before, game.save_json().unwrap());
    assert_eq!(preview.players[owner].supply.vegetable, 1);
    struct VegetableFirst(usize);
    impl HarvestDetailPolicy for VegetableFirst {
        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
            let mut plan = FeedingPlan::default();
            if obs.player_id == self.0 {
                plan.priorities
                    .retain(|source| *source != FeedSource::Vegetables);
                plan.priorities.insert(0, FeedSource::Vegetables);
            }
            plan
        }
    }
    let policy = VegetableFirst(owner);
    let plans: Vec<_> = (0..3)
        .map(|seat| policy.plan_feeding(&game.observation(seat).unwrap()))
        .collect();
    let projected = game.preview_harvest(&final_work, Some(&plans)).unwrap();
    assert_eq!(projected.players[owner].supply.vegetable, 0);
    assert_eq!(before, game.save_json().unwrap());
    let normal_plans = [
        FeedingPlan::default(),
        FeedingPlan::default(),
        FeedingPlan::default(),
    ];
    let stored_first = game
        .preview_harvest(&final_work, Some(&normal_plans))
        .unwrap();
    assert_eq!(
        projected.players[owner].supply.food,
        stored_first.players[owner].supply.food + 1
    );
    game.apply_with_harvest_policy(final_work, &policy).unwrap();
    assert_eq!(game.public.round, 5);
    assert_eq!(
        game.public.players[owner].supply,
        projected.players[owner].supply
    );
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

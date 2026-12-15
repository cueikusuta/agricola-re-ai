//! A114 (Issue #759): play actual occupations; no edits to a running game.
use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn setup(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let preferred = ["A114", "A112", "A117", "B077"];
    let ids = |kind: CardKind| {
        preferred
            .iter()
            .filter(|id| set.definition(id).unwrap().kind == kind)
            .map(|id| id.to_string())
            .chain(
                set.definitions
                    .iter()
                    .filter(|c| c.kind == kind && !preferred.contains(&c.id.as_str()))
                    .map(|c| c.id.clone()),
            )
            .take(players * 7)
            .collect::<Vec<_>>()
    };
    let occ = ids(CardKind::Occupation);
    let minors = ids(CardKind::MinorImprovement);
    let hands = (0..players)
        .map(|seat| {
            let i = seat * 7;
            occ[i..i + 7]
                .iter()
                .chain(&minors[i..i + 7])
                .cloned()
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 114,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn take(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn learn(game: &mut Game, id: &str) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    })
    .unwrap();
}

fn labor(good: Good) -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::DayLaborerGain(good),
    }
}

fn reject(game: &mut Game, action: Action) {
    let before = game.save_json().unwrap();
    assert!(game.validate_action(&action).is_err());
    assert!(game.apply(action).is_err());
    assert_eq!(game.save_json().unwrap(), before);
}

fn restored(game: &Game) -> Game {
    let copy = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), game.state_hash());
    assert_eq!(copy.integrity_hash(), game.integrity_hash());
    assert_eq!(copy.public, game.public);
    assert_eq!(copy.log.events, game.log.events);
    copy
}

// The second path earns B077 legally after three occupations. It shares the
// Day Laborer trigger but grants clay, so both ordering choices are observable.
fn reach_four(players: usize, with_loam_pit: bool) -> Game {
    let mut game = setup(players);
    for (round, id) in ["A114", "A112", "A117"].into_iter().enumerate() {
        assert_eq!(usize::from(game.public.round), round + 1);
        learn(&mut game, id);
        first_opponent_turns(&mut game);
        if round == 2 && with_loam_pit {
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B077".into(),
                },
            })
            .unwrap();
        } else {
            take(&mut game, Space::DayLaborer);
        }
        last_opponent_turns(&mut game);
    }
    assert_eq!(game.public.round, 4);
    game
}

fn first_opponent_turns(game: &mut Game) {
    for space in [Space::Forest, Space::ClayPit, Space::Grove]
        .into_iter()
        .take(game.public.players.len() - 1)
    {
        take(game, space);
    }
}

fn last_opponent_turns(game: &mut Game) {
    for space in [Space::Fishing, Space::GrainSeeds, Space::Hollow]
        .into_iter()
        .take(game.public.players.len() - 1)
    {
        take(game, space);
    }
}

fn finish_round(game: &mut Game) {
    first_opponent_turns(game);
    take(game, Space::ReedBank);
    last_opponent_turns(game);
}

#[test]
fn a114_is_an_experimental_occupation_for_two_through_four_players() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let c = set.definition("A114").unwrap();
        assert_eq!(c.kind, CardKind::Occupation);
        assert!(c.cost.is_empty());
        assert_eq!(c.points, 0);
    }
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("A114")
        .is_none());
}

#[test]
fn only_the_owner_may_select_a_printed_day_laborer_reward() {
    let mut game = setup(2);
    reject(&mut game, labor(Good::Grain));
    learn(&mut game, "A114");
    reject(&mut game, labor(Good::Grain));
    take(&mut game, Space::DayLaborer);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[1].supply.grain, 0);
    reject(
        &mut game,
        Action {
            space: Space::Forest,
            detail: Detail::DayLaborerGain(Good::Grain),
        },
    );
    take(&mut game, Space::Forest);
    assert_eq!(game.public.players[0].supply.grain, 0);
    restored(&game);
}

#[test]
fn a114_round_four_five_and_six_grant_exactly_one_printed_bonus() {
    for players in 2..=4 {
        let mut game = reach_four(players, false);
        for round in [4, 5] {
            assert_eq!(game.public.round, round);
            let before = game.public.players[0].supply.clone();
            reject(&mut game, labor(Good::Vegetable));
            if round == 4 {
                game.apply(labor(Good::Grain)).unwrap();
            } else {
                take(&mut game, Space::DayLaborer);
            }
            let after = &game.public.players[0].supply;
            assert_eq!(after.grain, before.grain + 1);
            assert_eq!(after.food, before.food + 2);
            assert_eq!(after.vegetable, before.vegetable);
            finish_round(&mut game);
        }
        assert_eq!(game.public.round, 6);
        reject(&mut game, labor(Good::Wood));
        for detail in [
            Detail::None,
            Detail::DayLaborerGain(Good::Grain),
            Detail::DayLaborerGain(Good::Vegetable),
        ] {
            let mut branch = game.clone();
            let mut expected = game.public.players[0].supply.clone();
            expected.gain(Good::Food, 2);
            expected.gain(
                if matches!(detail, Detail::DayLaborerGain(Good::Vegetable)) {
                    Good::Vegetable
                } else {
                    Good::Grain
                },
                1,
            );
            branch
                .apply(Action {
                    space: Space::DayLaborer,
                    detail,
                })
                .unwrap();
            assert_eq!(branch.public.players[0].supply, expected);
            assert!(branch.pending.is_none());
            restored(&branch);
        }
    }
}

#[test]
fn selected_vegetable_survives_both_trigger_orders_and_a_paused_save() {
    let mut game = reach_four(2, true);
    for _ in 4..6 {
        take(&mut game, Space::DayLaborer);
        finish_round(&mut game);
    }
    assert_eq!(game.public.round, 6);
    let mut expected = game.public.players[0].supply.clone();
    expected.gain(Good::Food, 2);
    expected.gain(Good::Vegetable, 1);
    expected.gain(Good::Clay, 3);
    let mut headless = game.clone();
    headless.apply(labor(Good::Vegetable)).unwrap();
    assert_eq!(headless.public.players[0].supply, expected);
    restored(&headless);
    // Every use qualifies. The existing empty payment wrapper must not
    // silently lose the explicitly chosen reward on the next round.
    finish_round(&mut headless);
    assert_eq!(headless.public.round, 7);
    let mut again = headless.public.players[0].supply.clone();
    again.gain(Good::Food, 2);
    again.gain(Good::Vegetable, 1);
    again.gain(Good::Clay, 3);
    let wrapped = Action {
        space: Space::DayLaborer,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::DayLaborerGain(Good::Vegetable)),
            plan: Default::default(),
        },
    };
    headless.validate_action(&wrapped).unwrap();
    headless.apply(wrapped).unwrap();
    assert_eq!(headless.public.players[0].supply, again);
    restored(&headless);
    let Transition::Paused(pending) = game.apply_with_decisions(labor(Good::Vegetable)).unwrap()
    else {
        panic!("both effects should trigger")
    };
    let PendingKind::ChooseTriggerOrder { triggers, .. } = &pending.kind else {
        panic!("expected a trigger order")
    };
    assert_eq!(
        triggers.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
        ["A114", "B077"]
    );
    for chosen_order in [vec![0, 1], vec![1, 0]] {
        let mut branch = restored(&game);
        let result = branch
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
            .unwrap();
        assert!(matches!(result, Transition::Completed));
        assert_eq!(branch.public.players[0].supply, expected);
        assert_eq!(branch.public.active_player, 1);
        restored(&branch);
    }
}

//! E003 returns one worker during the placement that plays the passing minor.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, RoundCard, Space};
use agricola_re_ai::validation::{check_incremental, Verdict};
use agricola_re_ai::worker_relocation::PlacementStatus;

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play(space: Space) -> Action {
    Action {
        space,
        detail: Detail::PlayMinor {
            card_id: "E003".into(),
        },
    }
}

fn round_two(owner: usize) -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec![]; 2];
    hands[owner].push("E003".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut rest = set
            .definitions
            .iter()
            .filter(|d| d.kind == kind && d.id != "E003");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(kind == CardKind::MinorImprovement && seat == owner);
            hand.extend(rest.by_ref().take(7 - reserved).map(|d| d.id.clone()));
        }
    }
    let mut g = (0..128)
        .find_map(|seed| {
            let g = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                owner,
            )
            .unwrap();
            let pair: Vec<_> = g
                .public
                .revealed
                .iter()
                .chain(g.hidden_round_deck.iter().rev())
                .take(2)
                .collect();
            (pair.contains(&&RoundCard::MajorImprovement)
                && pair.contains(&&RoundCard::GrainUtilization))
            .then_some(g)
        })
        .unwrap();
    for action in [
        Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        },
        plain(Space::Forest),
        plain(Space::GrainSeeds),
        plain(Space::ReedBank),
    ] {
        g.apply(action).unwrap();
    }
    assert_eq!((g.public.round, g.public.active_player), (2, owner));
    g
}

fn before_return(owner: usize) -> Game {
    let mut g = round_two(owner);
    g.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();
    g.apply(plain(Space::ClayPit)).unwrap();
    g
}

#[test]
fn flail_reopens_the_space_passes_left_and_releases_another_turn() {
    for owner in 0..2 {
        for space in [Space::MajorImprovement, Space::MeetingPlace] {
            let mut g = before_return(owner);
            let food = g.public.players[owner].supply.food;
            let old = g.save_json().unwrap();
            g.validate_action(&play(space)).unwrap();
            assert_eq!(g.save_json().unwrap(), old);
            g.apply(play(space)).unwrap();
            let grain = Space::GrainUtilization;
            assert_eq!(g.public.workers_placed, vec![1, 1]);
            assert_eq!(g.public.players[owner].supply.food, food - 1);
            assert!(!g.public.used.contains(&grain));
            assert!(!g.public.space_occupants.contains_key(&grain));
            assert!(!g.public.space_occupant_owner.contains_key(&grain));
            assert!(!g.public.used_by_player[owner].contains(&grain));
            assert!(g.public.used_by_player[owner].contains(&space));
            assert_eq!(
                g.public.round_placement_history.records[0].status,
                PlacementStatus::RetrievedHome
            );
            assert!(g.cards.hands[1 - owner].iter().any(|id| id == "E003"));
            assert!(!g.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "E003"));
            let save = g.save_json().unwrap();
            let mut loaded = Game::load_json(&save).unwrap();
            assert_eq!(loaded.save_json().unwrap(), save);
            loaded.apply(plain(Space::Fishing)).unwrap();
            assert_eq!(
                (loaded.public.round, loaded.public.active_player),
                (2, owner)
            );
            loaded.apply(plain(Space::Forest)).unwrap();
            assert_eq!(loaded.public.round, 3);
            let end = loaded.save_json().unwrap();
            assert_eq!(Game::load_json(&end).unwrap().save_json().unwrap(), end);
        }
    }
}

#[test]
fn missing_worker_and_inconsistent_return_bookkeeping_still_fail() {
    let mut no_worker = round_two(0);
    let start = no_worker.save_json().unwrap();
    assert!(no_worker.apply(play(Space::MajorImprovement)).is_err());
    assert_eq!(no_worker.save_json().unwrap(), start);

    let pre = before_return(0);
    let mut post = pre.clone();
    post.apply(play(Space::MajorImprovement)).unwrap();
    let mut stale = post.clone();
    stale
        .public
        .space_occupants
        .insert(Space::GrainUtilization, 1);
    assert!(matches!(check_incremental(&stale, &pre), Verdict::Fail(_)));
    let mut extra = post.clone();
    extra.public.workers_placed[0] = 0;
    assert!(matches!(check_incremental(&extra, &pre), Verdict::Fail(_)));
    post.public.used.remove(&Space::ClayPit);
    assert!(matches!(check_incremental(&post, &pre), Verdict::Fail(_)));
}

#[test]
fn flail_defers_harvest_until_the_retrieved_worker_is_placed_again() {
    let mut game = round_two(0);
    for action in [
        plain(Space::Forest),
        plain(Space::ReedBank),
        plain(Space::ClayPit),
        plain(Space::Fishing),
        plain(Space::Forest),
        plain(Space::MeetingPlace),
        plain(Space::ClayPit),
        plain(Space::ReedBank),
    ] {
        game.apply(action).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (4, 1));
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();
    assert!(game.will_harvest_after_work());
    game.apply(play(Space::MajorImprovement)).unwrap();
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    let saved = game.save_json().unwrap();
    let mut game = Game::load_json(&saved).unwrap();
    assert_eq!(game.save_json().unwrap(), saved);
    game.apply(plain(Space::ClayPit)).unwrap();
    assert_eq!(game.public.round, 5);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

//! E098 snapshots owned improvements at the owner's first occupation.
use agricola_re_ai::cards::{
    card_set_for_game, improvement_count_in_front, play, verified_basic_card_set, CardKind,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Improvement, RoundCard, Space};
use agricola_re_ai::score::score_with_cards;
use agricola_re_ai::{Config, Game};

const PRODIGY: &str = "E098";

fn board_with_occupations(prior: bool, extra: &[&str]) -> Game {
    board_from_seed(prior, extra, 0)
}

fn board_from_seed(prior: bool, extra: &[&str], first_seed: u64) -> Game {
    let set = card_set_for_game(2, true);
    // Deal E098 alongside other occupations and the contrasting prior occupation.
    let mut occupations = vec![PRODIGY.to_owned()];
    if prior {
        occupations.push("D100".to_owned());
    }
    occupations.extend(extra.iter().map(|id| (*id).to_owned()));
    occupations.extend(
        set.definitions
            .iter()
            .filter(|c| {
                c.kind == CardKind::Occupation
                    && c.id.as_str() > PRODIGY
                    && !extra.contains(&c.id.as_str())
            })
            .map(|c| c.id.clone())
            .take(7 - occupations.len()),
    );
    let mut minors: Vec<_> = ["B062", "B003", "D066", "A033"].map(String::from).into();
    minors.extend(
        set.definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .filter(|c| !["B062", "B003", "D066", "A033"].contains(&c.id.as_str()))
            .map(|c| c.id.clone())
            .take(3),
    );
    let mut hands = vec![occupations.into_iter().chain(minors).collect::<Vec<_>>()];
    hands.push(
        [CardKind::Occupation, CardKind::MinorImprovement]
            .into_iter()
            .flat_map(|kind| {
                set.definitions
                    .iter()
                    .filter(move |c| c.kind == kind)
                    .filter(|c| !hands[0].contains(&c.id))
                    .map(|c| c.id.clone())
                    .take(7)
            })
            .collect(),
    );
    // Find a normal reveal that opens the market by round two, without
    // touching the round deck, supplies, previous moves or the score.
    (first_seed..first_seed + 32)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                ..Config::default()
            };
            let g =
                Game::with_cards_and_hands_with_start_player(config, set.clone(), hands.clone(), 0)
                    .unwrap();
            let mut probe = g.clone();
            for space in [
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
            ] {
                work(&mut probe, space, Detail::None);
            }
            probe
                .public
                .revealed
                .contains(&RoundCard::MajorImprovement)
                .then_some(g)
        })
        .expect("some fixed seed reveals the market by round two")
}

fn work(g: &mut Game, space: Space, detail: Detail) {
    g.apply(Action { space, detail }).unwrap();
}

fn lessons(id: &str) -> Detail {
    Detail::PlayOccupation { card_id: id.into() }
}

fn minor(id: &str) -> Detail {
    Detail::PlayMinor { card_id: id.into() }
}

fn board(prior: bool) -> Game {
    board_with_occupations(prior, &[])
}

fn already_has_two(prior: bool) -> Game {
    two_improvements(prior, &[])
}

fn two_improvements(prior: bool, extra: &[&str]) -> Game {
    two_improvements_from_seed(prior, extra, 0)
}

fn two_improvements_from_seed(prior: bool, extra: &[&str], seed: u64) -> Game {
    let mut g = board_from_seed(prior, extra, seed);
    work(&mut g, Space::Forest, Detail::None);
    work(&mut g, Space::ReedBank, Detail::None);
    work(&mut g, Space::MeetingPlace, minor("B062"));
    work(&mut g, Space::GrainSeeds, Detail::None);
    assert_eq!((g.public.round, g.public.active_player), (2, 0));
    work(&mut g, Space::ClayPit, Detail::None);
    work(&mut g, Space::Forest, Detail::None);
    work(
        &mut g,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    work(&mut g, Space::Fishing, Detail::None);
    assert_eq!((g.public.round, g.public.active_player), (3, 0));
    if prior {
        work(&mut g, Space::Lessons, lessons("D100"));
        work(&mut g, Space::Fishing, Detail::None);
    }
    assert_eq!(
        improvement_count_in_front(&g.card_set, &g.public.players[0]),
        2
    );
    g
}

fn check_reload_and_score(g: &Game, points: i32) {
    assert_eq!(g.public.players[0].bonus_points, points);
    assert_eq!(g.public.players[0].card_points, 0);
    assert_eq!(g.public.players[1].bonus_points, 0);
    let score = score_with_cards(&g.public.players[0], &g.card_set);
    assert_eq!(score.categories["bonus_points"], points);
    assert_eq!(score.categories["cards"], 0);
    assert_eq!(score.categories["improvements"], 1);
    g.validate().unwrap();
    let json = g.save_json().unwrap();
    let restored = Game::load_json(&json).unwrap();
    assert!(restored.save_json().unwrap() == json);
    assert_eq!(restored.public.players[0].bonus_points, points);
    assert_eq!(restored.log.events, g.log.events);
    assert_eq!(restored.state_hash(), g.state_hash());
}

#[test]
fn e098_lessons_snapshots_one_major_and_one_minor_not_hand_or_later_cards() {
    let mut g = already_has_two(false);
    let before = g.save_json().unwrap();
    let mut projected = g.public.players[0].clone();
    let mut own_hand = g.cards.hands[0].clone();
    play(
        &g.card_set,
        &mut own_hand,
        &mut projected,
        PRODIGY,
        CardKind::Occupation,
        3,
        0,
    )
    .unwrap();
    assert_eq!(projected.bonus_points, 2);
    assert!(g.save_json().unwrap() == before);
    work(&mut g, Space::Lessons, lessons(PRODIGY));
    assert!(g.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == PRODIGY));
    assert_eq!(g.public.card_uses.get("E098:CardPlayed"), Some(&1));
    check_reload_and_score(&g, 2);
    work(&mut g, Space::ReedBank, Detail::None);
    work(&mut g, Space::MeetingPlace, minor("D066"));
    assert_eq!(
        improvement_count_in_front(&g.card_set, &g.public.players[0]),
        3
    );
    check_reload_and_score(&g, 2);
}

#[test]
fn e098_moonshine_counts_no_traveling_card_and_no_bonus_as_second_occupation() {
    for prior in [false, true] {
        use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
        let g = (0..64)
            .find_map(|seed| {
                let mut g = two_improvements_from_seed(prior, &[], seed);
                let Transition::Paused(offer) = g
                    .apply_with_decisions(Action {
                        space: Space::MeetingPlace,
                        detail: minor("B003"),
                    })
                    .unwrap()
                else {
                    return None;
                };
                let PendingKind::Custom {
                    source_card,
                    payload,
                } = &offer.kind
                else {
                    return None;
                };
                if source_card != "B003" || payload["draw"]["card_id"] != PRODIGY {
                    return None;
                }
                g.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"pay": true}),
                })
                .unwrap();
                Some(g)
            })
            .expect("real deal whose Moonshine draw is E098");
        assert!(g.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PRODIGY));
        assert!(!g.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "B003"));
        assert!(g.cards.hands[1].iter().any(|id| id == "B003"));
        check_reload_and_score(&g, if prior { 0 } else { 2 });
    }
}

#[test]
fn e098_second_occupation_does_not_consume_a_trigger_even_with_an_improvement() {
    let mut g = board(true);
    work(&mut g, Space::Forest, Detail::None);
    work(&mut g, Space::Fishing, Detail::None);
    work(&mut g, Space::Lessons, lessons("D100"));
    work(&mut g, Space::ClayPit, Detail::None);
    assert_eq!(g.public.round, 2);
    work(&mut g, Space::MeetingPlace, minor("B062"));
    work(&mut g, Space::Fishing, Detail::None);
    assert_eq!(
        improvement_count_in_front(&g.card_set, &g.public.players[0]),
        1
    );
    work(&mut g, Space::Lessons, lessons(PRODIGY));
    assert_eq!(g.public.players[0].bonus_points, 0);
    assert!(!g.public.card_uses.contains_key("E098:CardPlayed"));
    assert_eq!(g.event_budget, agricola_re_ai::model::DEFAULT_EVENT_BUDGET);
    let saved = g.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn e098_first_occupation_with_zero_improvements_and_exact_pool_boundary() {
    let mut g = board(false);
    work(&mut g, Space::Lessons, lessons(PRODIGY));
    assert!(!g.public.card_uses.contains_key("E098:CardPlayed"));
    assert_eq!(g.event_budget, agricola_re_ai::model::DEFAULT_EVENT_BUDGET);
    assert_eq!(g.public.players[0].bonus_points, 0);
    assert_eq!(g.public.players[0].card_points, 0);
    let json = g.save_json().unwrap();
    assert!(Game::load_json(&json).unwrap().save_json().unwrap() == json);
    for players in 2..=4 {
        assert!(card_set_for_game(players, true)
            .definition(PRODIGY)
            .is_some());
        assert!(card_set_for_game(players, false)
            .definition(PRODIGY)
            .is_none());
    }
    assert_eq!(verified_basic_card_set(2).unwrap().definitions.len(), 59);
}

#[test]
fn e098_saved_totals_check_each_seat_including_before_play() {
    let mut g = already_has_two(false);
    let not_played = g.save_json().unwrap();
    assert!(Game::load_json(&not_played).unwrap().save_json().unwrap() == not_played);
    let mut modified = g.clone();
    modified.public.players[1].bonus_points = 1;
    assert!(Game::load_json(&modified.save_json().unwrap())
        .unwrap_err()
        .contains("saved bonus points differ from logged action replay"));

    work(&mut g, Space::Lessons, lessons(PRODIGY));
    // Keep the total across seats unchanged. The seat-by-seat comparison
    // must still reject a point moved from Prodigy's owner to the other seat.
    g.public.players[0].bonus_points -= 1;
    g.public.players[1].bonus_points += 1;
    assert!(Game::load_json(&g.save_json().unwrap())
        .unwrap_err()
        .contains("saved bonus points differ from logged action replay"));
}

#[test]
fn e098_saved_total_also_accepts_bonus_from_existing_big_country() {
    let mut g = board(false);
    let second_turn = [
        (Space::Farmland, Detail::Plow { cell: 10 }),
        (Space::DayLaborer, Detail::None),
        (Space::MeetingPlace, minor("D066")),
        (Space::Lessons, lessons(PRODIGY)),
        // Rooms occupy cells 0 and 5, and cell 10 was plowed in round one.
        // A 3×4 pasture finishes the farm and requires fourteen fences.
        (
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![1, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14]],
            },
        ),
    ];
    for (space, detail) in second_turn {
        work(&mut g, Space::Forest, Detail::None);
        work(&mut g, Space::ReedBank, Detail::None);
        work(&mut g, space, detail);
        work(&mut g, Space::Fishing, Detail::None);
    }
    assert_eq!((g.public.round, g.public.active_player), (6, 0));
    assert_eq!(
        g.public.players[0].bonus_points, 1,
        "Prodigy counted D066 only"
    );
    work(&mut g, Space::MeetingPlace, minor("A033"));
    let player = &g.public.players[0];
    assert_eq!(
        player.bonus_points,
        1 + 8,
        "Big Country adds eight remaining rounds"
    );
    assert_eq!(
        score_with_cards(player, &g.card_set).categories["bonus_points"],
        9
    );
    let json = g.save_json().unwrap();
    let loaded = Game::load_json(&json).unwrap();
    assert!(loaded.save_json().unwrap() == json);
    assert_eq!(loaded.log.events, g.log.events);
}

#[test]
fn e098_and_e101_accumulate_in_one_replayed_player_balance() {
    let mut g = two_improvements(false, &["E101"]);
    work(&mut g, Space::Lessons, lessons(PRODIGY));
    check_reload_and_score(&g, 2);

    for space in [Space::ReedBank, Space::Forest, Space::Fishing] {
        work(&mut g, space, Detail::None);
    }
    assert_eq!((g.public.round, g.public.active_player), (4, 0));
    work(&mut g, Space::Lessons, lessons("E101"));
    check_reload_and_score(&g, 7);
}

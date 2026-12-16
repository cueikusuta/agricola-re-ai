//! Real placements must see whether both woodland spaces were occupied before the action.
use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingResolution, Transition};
use Space::*;

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

/// Real experimental decks; owner at seat 0, Forest Plow at seat 1.
fn opened(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    for (kind, card, owner) in [
        (CardKind::Occupation, "C145", 0),
        (CardKind::MinorImprovement, "B017", 1),
    ] {
        let mut ids = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != card)
            .map(|c| c.id.clone());
        for (index, hand) in hands.iter_mut().enumerate() {
            if index == owner {
                hand.push(card.to_owned());
            }
            hand.extend(ids.by_ref().take(7 - usize::from(index == owner)));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C145".into(),
        },
    })
    .unwrap();
    game
}

#[test]
fn c145_is_three_plus_and_never_in_the_standard_deck() {
    assert!(agricola_re_ai::cards::verified_basic_card_set(2)
        .unwrap()
        .definition("C145")
        .is_none());
    for players in 2..=4 {
        assert!(card_set_for_game(players, false)
            .definition("C145")
            .is_none());
        assert_eq!(
            card_set_for_game(players, true)
                .definition("C145")
                .is_some(),
            players >= 3
        );
    }
}

#[test]
fn c145_first_space_does_not_pay_then_either_player_can_complete_the_pair() {
    for (first, second) in [(Grove, Forest), (Forest, Grove)] {
        for actor in [0, 2] {
            let mut game = opened(3);
            game.apply(collect(first)).unwrap();
            if actor == 0 {
                game.apply(collect(DayLaborer)).unwrap();
            }
            assert_eq!(game.public.players[0].supply.reed, 0);
            assert_eq!(game.public.active_player, actor);
            game.apply(collect(second)).unwrap();
            assert_eq!(game.public.players[0].supply.reed, 1);
            assert_eq!(game.public.players[2].supply.reed, 0);
            let saved = game.save_json().unwrap();
            assert!(Game::load_json(&saved).unwrap().save_json().unwrap() == saved);
        }
    }
}

#[test]
fn c145_and_e066_follow_their_own_forest_conditions_without_double_dispatch() {
    // A synthetic second owner isolates both production reactions without
    // letting the setup consume either of the tested placements.
    for (space, counterpart, e066_grain, actor) in [
        (Forest, Grove, 1, 1),
        (Forest, Grove, 0, 2),
        (Grove, Forest, 0, 1),
    ] {
        for reused in [false, true] {
            let mut g = opened(3);
            let p = &mut g.public;
            p.players[2].played_cards.push("E066".into());
            let mut occupied = std::collections::BTreeSet::from([counterpart]);
            if reused {
                occupied.insert(space);
            }
            dispatch_after_worker(
                &g.card_set,
                actor,
                space,
                None,
                &mut g.cards,
                &mut p.players,
                &mut p.improvement_market,
                &mut g.delayed_well,
                p.round,
                0,
                &occupied,
                &mut p.accumulations,
                &p.animal_accumulations,
                &mut g.event_budget,
                &mut p.card_uses,
                &mut p.card_uses_game,
                &g.card_use_limits,
                &mut g.pending,
                true,
                &mut p.well_food_schedule,
            )
            .unwrap();
            assert_eq!(p.players[0].supply.reed, u32::from(!reused));
            assert_eq!(p.players[2].supply.grain, e066_grain);
        }
    }
}

#[test]
fn c145_one_reed_even_when_forests_worker_pauses_for_an_optional_plow() {
    for n in 3..=4 {
        let mut g = opened(n);
        g.apply(collect(Forest)).unwrap();
        g.apply(collect(GrainSeeds)).unwrap();
        if n == 4 {
            g.apply(collect(ClayPit)).unwrap();
        }
        g.apply(collect(Fishing)).unwrap();
        g.apply(Action {
            space: MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B017".into(),
            },
        })
        .unwrap();
        g.apply(collect(ReedBank)).unwrap();
        if n == 4 {
            g.apply(collect(DayLaborer)).unwrap();
        }
        assert_eq!(g.public.active_player, 1);
        assert_eq!(g.public.round, 2);
        g.apply(Action {
            space: Farmland,
            detail: Detail::Plow { cell: 14 },
        })
        .unwrap();
        g.apply(collect(Grove)).unwrap();
        if n == 4 {
            g.apply(collect(ClayPit)).unwrap();
        }
        g.apply(collect(GrainSeeds)).unwrap();
        assert_eq!(g.public.players[0].supply.reed, 0);
        assert!(matches!(
            g.apply_with_decisions(collect(Forest)).unwrap(),
            Transition::Paused(_)
        ));
        assert_eq!(g.public.players[0].supply.reed, 1);
        let saved = g.save_json().unwrap();
        for confirmed in [false, true] {
            let mut live = Game::load_json(&saved).unwrap();
            assert!(live.save_json().unwrap() == saved);
            live.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":confirmed}),
            })
            .unwrap();
            assert_eq!(live.public.players[0].supply.reed, 1);
            assert_eq!(
                live.public.players[1].farm_fields(),
                1 + usize::from(confirmed)
            );
            let end = live.save_json().unwrap();
            assert!(Game::load_json(&end).unwrap().save_json().unwrap() == end);
        }
    }
}

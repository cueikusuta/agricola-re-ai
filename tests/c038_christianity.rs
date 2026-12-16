//! Christianity grants one food to every other seat after a valid play.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Good, Space};
use agricola_re_ai::{Config, Game};
use harness::Scenario;

const CARD: &str = "C038";

#[test]
fn c038_registered_only_in_experimental_pools() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let card = set.definition(CARD).unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 2);
        assert!(card.cost.is_empty());
        assert!(card_set_for_game(players, false).definition(CARD).is_none());
    }
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition(CARD)
        .is_none());
}

#[test]
fn c038_exactly_one_sheep_and_every_other_seat_once() {
    for seats in 2..=4 {
        for owner in 0..seats {
            for sheep in 0..=2 {
                let mut s = Scenario::new(seats);
                s.game.public.active_player = owner;
                s.give_hand_card(owner, CARD);
                for seat in 0..seats {
                    s.set_good(seat, Good::Food, seat as u32 + 1);
                }
                s.add_pasture(
                    owner,
                    1,
                    vec![1],
                    (sheep > 0).then_some(Animal::Sheep),
                    sheep,
                );
                let meeting_food = s
                    .game
                    .public
                    .accumulations
                    .get(&Space::MeetingPlace)
                    .copied()
                    .unwrap_or(0);
                let before = s.game.save_json().unwrap();
                assert_eq!(
                    s.play_minor(CARD).is_ok(),
                    sheep == 1,
                    "{seats}/{owner}/{sheep}"
                );
                if sheep == 1 {
                    for seat in 0..seats {
                        let gain = if seat == owner { meeting_food } else { 1 };
                        assert_eq!(s.good(seat, Good::Food), seat as u32 + 1 + gain);
                        assert_eq!(
                            s.player(seat).card_points,
                            if seat == owner { 2 } else { 0 }
                        );
                    }
                    assert_eq!(s.player(owner).animal_count(Animal::Sheep), 1);
                } else {
                    assert_eq!(s.game.save_json().unwrap(), before);
                }
            }
        }
    }
}

#[test]
fn c038_ordinary_sheep_market_then_meeting_place_replays() {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut available = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(available.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let wait = |g: &mut Game, target| {
        for _ in 0..24 {
            if g.public.active_player == 0 && g.legal_spaces().contains(&target) {
                return;
            }
            let space = [
                Space::Forest,
                Space::ClayPit,
                Space::Fishing,
                Space::ReedBank,
                Space::DayLaborer,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| g.legal_spaces().contains(space))
            .unwrap();
            g.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        panic!("owner could not reach {target:?}");
    };
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    wait(&mut game, Space::SheepMarket);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            pet: true,
            discard: sheep - 1,
            cook: 0,
            to_cards: vec![],
            to_pastures: vec![],
            to_stables: vec![],
        }),
    })
    .unwrap();
    wait(&mut game, Space::MeetingPlace);
    let food = game.public.players[0].supply.food;
    let opponent_food = game.public.players[1].supply.food;
    let public_food = game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food + public_food);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(game.public.players[1].supply.food, opponent_food + 1);
    let saved = game.save_json().unwrap();
    let replayed = Game::load_json(&saved).unwrap();
    assert_eq!(replayed.save_json().unwrap(), saved);
    assert_eq!(replayed.log.events, game.log.events);
}

#[test]
fn c038_charges_one_effect_use_and_budget_for_all_recipients() {
    use agricola_re_ai::card_events::dispatch_play;
    use std::collections::{BTreeMap, BTreeSet};

    for (max, limit, allowed) in [(2, 3, false), (3, 2, false), (3, 3, true)] {
        let mut s = Scenario::new(4);
        s.place_played_card(0, CARD)
            .add_pasture(0, 1, vec![1], Some(Animal::Sheep), 1);
        let before = s
            .game
            .public
            .players
            .iter()
            .map(|p| p.supply.food)
            .collect::<Vec<_>>();
        let mut budget = max;
        let mut uses = BTreeMap::new();
        let mut pending = None;
        let mut well = BTreeMap::new();
        let result = dispatch_play(
            &s.game.card_set,
            0,
            CARD,
            0,
            &mut s.game.cards,
            &mut s.game.public.players,
            &mut s.game.public.improvement_market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &BTreeMap::from([(CARD.to_owned(), limit)]),
            &mut pending,
            true,
        );
        assert_eq!(
            result.is_ok(),
            allowed,
            "{max} budget, {limit} uses: {result:?}"
        );
        for (seat, food) in before.into_iter().enumerate() {
            assert_eq!(
                s.good(seat, Good::Food),
                food + u32::from(allowed && seat != 0)
            );
        }
        if allowed {
            assert_eq!(budget, 0);
            assert_eq!(uses.values().copied().sum::<u32>(), 3);
        }
    }
}

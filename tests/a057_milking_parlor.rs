//! Milking Parlor resolves the best tier independently for sheep and cattle.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Good, Space};
use agricola_re_ai::{Config, Game};
use harness::Scenario;

const A057: &str = "A057";

#[test]
fn a057_maximum_tier_per_species_at_every_boundary() {
    for (sheep, sheep_food) in [(0, 0), (1, 2), (2, 2), (3, 3), (4, 4), (5, 4)] {
        for (cattle, cattle_food) in [(0, 0), (1, 2), (2, 3), (3, 4), (4, 4)] {
            let mut s = Scenario::new(2);
            s.give_hand_card(0, A057)
                .set_good(0, Good::Wood, 2)
                .set_good(0, Good::Food, 8)
                .add_pasture(
                    0,
                    1,
                    vec![1, 2, 3],
                    (sheep > 0).then_some(Animal::Sheep),
                    sheep,
                )
                .add_pasture(
                    0,
                    2,
                    vec![6, 7, 8],
                    (cattle > 0).then_some(Animal::Cattle),
                    cattle,
                );
            let mut projection = s.player(0).clone();
            let mut hand = s.game.cards.hands[0].clone();
            agricola_re_ai::cards::play(
                &s.game.card_set,
                &mut hand,
                &mut projection,
                A057,
                CardKind::MinorImprovement,
                1,
                0,
            )
            .unwrap();
            let event_food = s
                .game
                .public
                .accumulations
                .get(&Space::MeetingPlace)
                .copied()
                .unwrap_or(0);
            s.play_minor(A057).unwrap();
            let expected = 8 + sheep_food + cattle_food;
            assert_eq!(
                s.good(0, Good::Food),
                expected + event_food,
                "{sheep} sheep / {cattle} cattle"
            );
            assert_eq!(projection.supply.food, expected);
            assert_eq!(s.good(0, Good::Wood), 0);
            assert_eq!(s.player(0).card_points, 1);
        }
    }
}

#[test]
fn a057_requires_four_physically_unused_cells_and_two_wood() {
    for (stable, wood, allowed) in [(false, 2, true), (true, 2, false), (false, 1, false)] {
        let mut s = Scenario::new(2);
        s.give_hand_card(0, A057)
            .set_good(0, Good::Wood, wood)
            .set_rooms(0, 11);
        s.game.public.players[0].farm[11].stable = stable;
        let before = s.game.save_json().unwrap();
        assert_eq!(s.play_minor(A057).is_ok(), allowed);
        if !allowed {
            assert_eq!(s.game.save_json().unwrap(), before);
        }
    }
    for players in 2..=4 {
        assert!(card_set_for_game(players, true).definition(A057).is_some());
        assert!(card_set_for_game(players, false).definition(A057).is_none());
    }
    let standard = verified_basic_card_set(2).unwrap();
    assert_eq!(standard.definitions.len(), 59);
    assert!(standard.definition(A057).is_none());
}

#[test]
fn a057_ordinary_sheep_market_then_meeting_place_replays() {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec![A057.to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut available = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != A057);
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
    let public_food = game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: A057.into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food + public_food + 2);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    let saved = game.save_json().unwrap();
    let replayed = Game::load_json(&saved).unwrap();
    assert_eq!(replayed.save_json().unwrap(), saved);
    assert_eq!(replayed.log.events, game.log.events);
}

//! Printed space names and owner rules on real worker placements.
use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardKind, CardSet};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Good, Space};
use agricola_re_ai::{Config, Game};

fn play(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail }).unwrap();
}

fn new_game(id: &str, set: CardSet) -> Game {
    let mut hands = vec![vec![id.to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut rest = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != id);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(rest.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn simple(game: &mut Game, withheld: Space) {
    let legal = game.legal_spaces();
    let space = [
        Space::Forest,
        Space::ClayPit,
        Space::Copse,
        Space::Grove,
        Space::ReedBank,
        Space::Hollow,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::VegetableSeeds,
        Space::TravelingPlayers,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
    .into_iter()
    .find(|space| *space != withheld && legal.contains(space))
    .expect("an ordinary collection or seed space");
    play(game, space, Detail::None);
}

fn until(game: &mut Game, owner: usize, target: Space) {
    for _ in 0..76 {
        if game.public.active_player == owner && game.legal_spaces().contains(&target) {
            return;
        }
        simple(game, target);
    }
    panic!("could not reach {target:?} for seat {owner}");
}

fn minor(game: &mut Game, id: &str) {
    until(game, 0, Space::MeetingPlace);
    play(
        game,
        Space::MeetingPlace,
        Detail::PlayMinor { card_id: id.into() },
    );
}

fn assert_replays(game: &Game) {
    let saved = game.save_json().unwrap();
    let replayed = Game::load_json(&saved).unwrap();
    assert_eq!(replayed.log.events, game.log.events);
    assert_eq!(replayed.save_json().unwrap(), saved);
}

#[test]
fn a042_rewards_fishing_and_forest_but_not_similarly_named_wood_spaces() {
    check_a042(card_set_for_game(4, true), 0);
}

fn check_a042(set: CardSet, other_woods: u32) {
    let mut game = new_game("A042", set);
    until(&mut game, 0, Space::ClayPit);
    play(&mut game, Space::ClayPit, Detail::None);
    until(&mut game, 0, Space::ClayPit);
    play(&mut game, Space::ClayPit, Detail::None);
    minor(&mut game, "A042");
    for (space, food_delta) in [
        (Space::Copse, other_woods),
        (Space::Grove, other_woods),
        (Space::Forest, 1),
    ] {
        until(&mut game, 0, space);
        let before = game.public.players[0].supply.food;
        play(&mut game, space, Detail::None);
        assert_eq!(game.public.players[0].supply.food, before + food_delta);
    }
    until(&mut game, 0, Space::Fishing);
    let before = game.public.players[0].supply.wood;
    play(&mut game, Space::Fishing, Detail::None);
    assert_eq!(game.public.players[0].supply.wood, before + 1);
    assert_replays(&game);
}

#[test]
fn a077_gives_clay_only_to_its_owner_for_own_and_other_pig_market_placements() {
    check_a077(card_set_for_game(4, true), 2);
}

fn check_a077(set: CardSet, pig_market_clay: u32) {
    let mut game = new_game("A077", set);
    play(&mut game, Space::Forest, Detail::None);
    minor(&mut game, "A077");
    assert_eq!(game.public.players[0].supply.clay, 1);
    for actor in [1, 0] {
        until(&mut game, actor, Space::PigMarket);
        let balances: Vec<_> = game.public.players.iter().map(|p| p.supply.clay).collect();
        let count = game.public.animal_accumulations[&Space::PigMarket];
        assert!(count > 0);
        play(
            &mut game,
            Space::PigMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: count - 1,
                to_cards: vec![],
            }),
        );
        assert_eq!(
            game.public.players[0].supply.clay,
            balances[0] + pig_market_clay
        );
        for (p, old) in game.public.players.iter().zip(balances).skip(1) {
            assert_eq!(p.supply.clay, old);
        }
        assert_replays(&game);
    }
    until(&mut game, 2, Space::Forest);
    let before = game.public.players[0].supply.clay;
    play(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.players[0].supply.clay, before);
}

#[test]
fn v5_replays_the_historical_definitions_embedded_in_the_save() {
    let mut old = card_set_for_game(4, true);
    let hut = old.definitions.iter_mut().find(|c| c.id == "A042").unwrap();
    for space in [Space::Copse, Space::Grove] {
        hut.effects.push(CardEffect::AfterWorkerGain {
            space,
            good: Good::Food,
            amount: 1,
        });
    }
    let hod = old.definitions.iter_mut().find(|c| c.id == "A077").unwrap();
    hod.effects
        .retain(|e| !matches!(e, CardEffect::AfterAnyWorkerGain { .. }));
    check_a042(old.clone(), 1);
    check_a077(old, 0);
}

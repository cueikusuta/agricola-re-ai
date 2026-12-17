//! #833: Sheep Walker pays only with already housed farm sheep.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::action_timing_ops::{
    apply_farm_animal_exchange, has_animal_on_farm, FarmAnimalExchangeChoice,
    FarmAnimalExchangeRule,
};
use agricola_re_ai::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{
    Action, AnimalLocation, AnimalPlan, AnytimePayload, Detail, FreeAction,
};
use agricola_re_ai::model::{Animal, Config, Game, Space};
use harness::Scenario;
use AnimalLocation::{Card, Pasture, Pet, Stable};

const ID: &str = "B104";
fn exchange(source: AnimalLocation, option: u8, destination: Option<AnimalLocation>) -> FreeAction {
    FreeAction::CardAnytime {
        card_id: ID.into(),
        effect_index: 0,
        payload: AnytimePayload::FarmAnimalExchange(FarmAnimalExchangeChoice {
            source,
            option,
            destination,
        }),
    }
}
fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

// The same real R4 position used by the browser. The owner plays the
// occupation, builds an unfenced stable and brings home a sheep from market.
fn owner_turn() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec![ID.into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != ID);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 104,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    assert!(!game
        .legal_anytime_actions(0)
        .contains(&exchange(Pet, 2, None)));
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: ID.into() },
    })
    .unwrap();
    for space in [Space::Fishing, Space::Forest, Space::DayLaborer] {
        game.apply(work(space)).unwrap();
    }
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![2],
        },
    })
    .unwrap();
    for space in [
        Space::Fishing,
        Space::DayLaborer,
        Space::ClayPit,
        Space::Forest,
        Space::Fishing,
        Space::DayLaborer,
        Space::ClayPit,
    ] {
        game.apply(work(space)).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert!(game.legal_anytime_actions(0).is_empty());
    let n = game.public.animal_accumulations[&Space::SheepMarket];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            pet: true,
            ..AnimalPlan::discard_all(Animal::Sheep, n - 1)
        }),
    })
    .unwrap();
    assert_eq!(game.public.active_player, 1);
    let before = game.save_json().unwrap();
    for actor in [0, 1] {
        assert!(game.legal_anytime_actions(actor).is_empty());
        assert!(game.apply_free(actor, exchange(Pet, 2, None)).is_err());
        assert_eq!(game.save_json().unwrap(), before);
    }
    game.apply(work(Space::Fishing)).unwrap();
    assert_eq!(game.public.active_player, 0);
    game
}

#[test]
fn b104_housed_sheep_real_choices_keep_the_worker_and_replay() {
    let start = owner_turn();
    let actions = start.legal_anytime_actions(0);
    assert_eq!(
        actions,
        vec![
            exchange(Pet, 0, Some(Pet)),
            exchange(Pet, 0, Some(Stable(2))),
            exchange(Pet, 1, None),
            exchange(Pet, 2, None)
        ]
    );
    for (i, action) in actions.into_iter().enumerate() {
        let mut g = start.clone();
        let before = g.save_json().unwrap();
        g.validate_free(0, &action).unwrap();
        assert_eq!(g.save_json().unwrap(), before);
        g.apply_free(0, action.clone()).unwrap();
        let p = &g.public.players[0];
        assert_eq!(p.animal_count(Animal::Sheep), 0);
        assert_eq!(p.animal_count(Animal::Boar), u32::from(i < 2));
        assert_eq!(p.pet, (i == 0).then_some(Animal::Boar));
        assert_eq!(p.farm[2].stable_animal, (i == 1).then_some(Animal::Boar));
        assert_eq!(p.supply.vegetable, u32::from(i == 2));
        assert_eq!(p.supply.stone, u32::from(i == 3));
        assert_eq!(g.public.active_player, start.public.active_player);
        assert_eq!(g.public.workers_placed, start.public.workers_placed);
        assert_eq!(g.public.players[1], start.public.players[1]);
        assert!(g.legal_anytime_actions(0).is_empty());
        let saved = g.save_json().unwrap();
        assert!(g.apply_free(0, action).is_err());
        assert_eq!(g.save_json().unwrap(), saved);
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
        let replay = Game::replay_with_setup_and_start_player(
            g.config.clone(),
            g.card_set.as_ref().clone(),
            g.log.initial_hands.clone(),
            g.log.initial_start_player_override,
            &g.log.events,
        )
        .unwrap();
        assert_eq!(replay.state_hash(), g.state_hash());
        g.apply(work(Space::DayLaborer)).unwrap();
    }
}

#[test]
fn b104_wrong_source_option_or_housing_rejected_before_payment() {
    let mut g = owner_turn();
    let before = g.save_json().unwrap();
    for action in [
        exchange(Pet, 0, None),
        exchange(Pet, 0, Some(Stable(9))),
        exchange(Pet, 0, Some(Pasture(0))),
        exchange(Pet, 0, Some(Card("B104".into()))),
        exchange(Pet, 1, Some(Pet)),
        exchange(Pet, 255, None),
        exchange(Stable(2), 2, None),
        exchange(Pasture(0), 1, None),
        FreeAction::CardAnytime {
            card_id: ID.into(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        },
    ] {
        assert!(g.validate_free(0, &action).is_err());
        assert!(g.apply_free(0, action).is_err());
        assert_eq!(g.save_json().unwrap(), before);
    }
}

#[test]
fn b104_paid_location_must_be_on_the_farm_not_on_a_card() {
    let mut s = Scenario::new(4);
    s.place_played_card(0, ID).place_played_card(0, "B148");
    let mut holding = CardAnimalHolding::new(
        "B148",
        SlotKind::Specific(Animal::Sheep),
        SlotCapacity::PerOccupation,
    );
    holding.animals.push(Animal::Sheep);
    let p = &mut s.game.public.players[0];
    p.card_animal_holdings.push(holding);
    let before = p.clone();
    let rule = FarmAnimalExchangeRule::b104_sheep_exchange();
    assert_eq!(p.animal_count(Animal::Sheep), 1);
    assert!(!has_animal_on_farm(p, Animal::Sheep));
    assert!(apply_farm_animal_exchange(p, &rule, 2, None).is_err());
    assert_eq!(*p, before);
    assert!(s.game.legal_anytime_actions(0).is_empty());
    s.game.public.players[0].pet = Some(Animal::Sheep);
    let pre = s.game.save_json().unwrap();
    assert!(s
        .game
        .apply_free(0, exchange(Card("B148".into()), 2, None))
        .is_err());
    assert_eq!(s.game.save_json().unwrap(), pre);
    s.game.apply_free(0, exchange(Pet, 2, None)).unwrap();
    let p = s.player(0);
    assert_eq!(p.supply.stone, 1);
    assert_eq!(p.card_animal_holdings[0].animals, vec![Animal::Sheep]);
    assert!(s.game.legal_anytime_actions(0).is_empty());
}

#[test]
fn b104_chosen_source_is_rechecked_after_animal_rearrangement() {
    let mut g = owner_turn();
    let stale = exchange(Pet, 0, Some(Stable(2)));
    assert!(g.legal_anytime_actions(0).contains(&stale));
    g.apply_free(
        0,
        FreeAction::RearrangeAnimals {
            pasture: vec![],
            stables: vec![(2, Animal::Sheep)],
            pet: None,
            stable_extras: vec![],
            cards: vec![],
        },
    )
    .unwrap();
    let before = g.save_json().unwrap();
    assert!(g.apply_free(0, stale).is_err());
    assert_eq!(g.save_json().unwrap(), before);
    let next = exchange(Stable(2), 0, Some(Stable(2)));
    assert!(g.legal_anytime_actions(0).contains(&next));
    g.apply_free(0, next).unwrap();
    assert_eq!(
        g.public.players[0].farm[2].stable_animal,
        Some(Animal::Boar)
    );
    let saved = g.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn b104_repeatable_no_mixed_pasture_and_all_player_counts() {
    for seats in 2..=4 {
        assert!(card_set_for_game(seats, false).definition(ID).is_none());
        assert!(card_set_for_game(seats, true).definition(ID).is_some());
        let mut s = Scenario::new(seats);
        s.add_pasture(0, 1, vec![2], Some(Animal::Sheep), 2);
        assert!(s.game.apply_free(0, exchange(Pasture(1), 2, None)).is_err());
        s.place_played_card(0, ID);
        s.game.public.players[0].pet = Some(Animal::Cattle);
        let into_pen = exchange(Pasture(1), 0, Some(Pasture(1)));
        assert_eq!(
            s.game.legal_anytime_actions(0),
            vec![exchange(Pasture(1), 1, None), exchange(Pasture(1), 2, None)]
        );
        let before = s.game.save_json().unwrap();
        assert!(s.game.apply_free(0, into_pen.clone()).is_err());
        assert_eq!(s.game.save_json().unwrap(), before);
        s.game.apply_free(0, exchange(Pasture(1), 2, None)).unwrap();
        assert!(s.game.legal_anytime_actions(0).contains(&into_pen));
        s.game.apply_free(0, into_pen).unwrap();
        let p = &s.game.public.players[0];
        assert_eq!(p.supply.stone, 1);
        assert_eq!(p.pet, Some(Animal::Cattle));
        assert_eq!(p.pastures[0].animal, Some(Animal::Boar));
        assert_eq!(p.pastures[0].quantity, 1);
    }
}

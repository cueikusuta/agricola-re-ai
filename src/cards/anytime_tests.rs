use super::*;
use crate::engine::{AnytimePayload, FreeAction};
use crate::model::{Config, Game};

fn setup(id: &str) -> Game {
    let card = all_per_card_definitions()
        .into_iter()
        .find(|card| card.id == id)
        .unwrap();
    let projected = default_registry()
        .get_by_external(id)
        .unwrap()
        .to_card_definition_for_players(4);
    assert_eq!(projected.points, card.points);
    let card = projected;
    let mut definitions = vec![card.clone()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for i in 0..28 {
            definitions.push(CardDefinition {
                id: format!("PAD_{kind:?}_{i}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                use_limit: None,
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    let config = Config {
        players: 4,
        seed: 631,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, CardSet { definitions }).unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|c| c != id);
    }
    game.cards.undealt.retain(|c| c != id);
    game.public.active_player = 0;
    let p = &mut game.public.players[0];
    p.played_cards.push(id.into());
    p.card_points = card.points;
    p.supply.food = 0;
    game
}

fn first(game: &Game) -> FreeAction {
    game.legal_anytime_actions(0).into_iter().next().unwrap()
}

fn reject(game: &mut Game, action: FreeAction) {
    let hash = game.state_hash();
    assert!(game.apply_free(0, action).is_err());
    assert_eq!(hash, game.state_hash());
}

#[test]
fn supply_rates_require_full_payment_and_obey_round_limits() {
    use Good::*;
    for (id, pay, cost, gain, amount, limited) in [
        ("B032", Grain, 1, Food, 3, false),
        ("B080", Clay, 2, Stone, 1, false),
        ("C101", Grain, 2, Food, 1, true),
        ("C139", Reed, 1, Food, 2, false),
        ("C143", Food, 2, Stone, 1, true),
        ("D060", Clay, 1, Food, 2, false),
        ("D122", Food, 2, Clay, 2, true),
        ("D162", Clay, 2, Stone, 1, false),
    ] {
        let mut game = setup(id);
        if id == "C143" {
            game.public.players[0]
                .played_card_rounds
                .insert(id.into(), 1);
            game.public.players[0].supply.food = 4;
            assert!(game.legal_anytime_actions(0).is_empty());
            game.start_round().unwrap();
            game.public.active_player = 0;
        }
        game.public.players[0].supply.set(pay, cost * 2);
        let action = first(&game);
        game.public.players[0].supply.set(pay, cost - 1);
        reject(&mut game, action.clone());
        game.public.players[0].supply.set(pay, cost * 2);
        game.apply_free(0, action.clone()).unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(pay), cost, "{id}");
        assert_eq!(p.supply.get(gain), amount, "{id}");
        assert_eq!(p.bonus_points, i32::from(id == "C101"));
        if limited {
            reject(&mut game, action);
        } else {
            game.apply_free(0, action).unwrap();
        }
    }
}

#[test]
fn farm_animals_are_paid_before_housing_the_reward() {
    for (id, reward) in [("B104", Animal::Boar), ("C050", Animal::Cattle)] {
        let mut game = setup(id);
        let p = &mut game.public.players[0];
        p.pet = Some(Animal::Sheep);
        if id == "C050" {
            assert!(game.legal_anytime_actions(0).is_empty());
            game.public.players[0].farm[2].stable = true;
            game.public.players[0].farm[2].stable_animal = Some(Animal::Boar);
        }
        let action = first(&game);
        game.apply_free(0, action.clone()).unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.animal_count(reward), 1);
        assert_eq!(p.animal_count(Animal::Sheep), 0);
        if id == "C050" {
            assert_eq!(p.animal_count(Animal::Boar), 0);
        }
        reject(&mut game, action);
    }
}

#[test]
fn crudite_leaves_the_last_vegetable() {
    let mut game = setup("C057");
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    let action = first(&game);
    game.apply_free(0, action.clone()).unwrap();
    assert_eq!(game.public.players[0].supply.food, 4);
    reject(&mut game, action);
}

#[test]
fn reservation_cost_and_delivery_rounds() {
    for (animal, count) in [(Animal::Sheep, 3), (Animal::Boar, 5), (Animal::Cattle, 7)] {
        let mut game = setup("B157");
        game.public.players[0].pet = Some(animal);
        let action = first(&game);
        game.apply_free(0, action.clone()).unwrap();
        let p = &game.public.players[0];
        assert!(p.pet.is_none());
        assert_eq!(p.round_space_deliveries.len(), count);
        reject(&mut game, action);
    }
    for id in ["B069", "D106"] {
        let mut game = setup(id);
        let p = &mut game.public.players[0];
        p.supply.clay = 3;
        p.supply.food = 2;
        p.supply.grain = 1;
        let action = first(&game);
        game.apply_free(0, action.clone()).unwrap();
        let p = &game.public.players[0];
        let deliveries = &p.round_space_deliveries;
        assert_eq!(deliveries.contains_key(&2), id == "B069");
        let (good, amount) = if id == "B069" {
            (Good::Vegetable, 1)
        } else {
            (Good::Food, 4)
        };
        assert_eq!(
            deliveries[&3][0].payload,
            RoundSpacePayload::Good { good, amount }
        );
        reject(&mut game, action);
    }
}

#[test]
fn workerless_building_and_renovation_require_the_printed_conditions() {
    for id in ["C087", "D087", "E014", "D013", "E013", "C094"] {
        let mut game = setup(id);
        assert!(game.legal_anytime_actions(0).is_empty(), "{id}");
        let p = &mut game.public.players[0];
        match id {
            "C087" | "D087" => {
                p.house = House::Stone;
                p.farm[1].tile = Tile::Room;
                p.farm[2].tile = Tile::Room;
                if id == "D087" {
                    p.farm[3].tile = Tile::Room;
                }
            }
            "E014" => {
                p.supply.wood = 5;
                p.supply.reed = 2;
                assert!(game.legal_anytime_actions(0).is_empty());
                for other in &mut game.public.players[1..] {
                    other.family = 3;
                    other.farm[1].tile = Tile::Room;
                }
                game.public.work_quota[1..].fill(3);
            }
            "C094" => {
                p.supply.wood = 1;
                p.supply.food = 1;
            }
            _ => {
                p.house = House::Clay;
                p.supply.stone = 2;
                p.supply.reed = u32::from(id == "E013");
            }
        }
        let action = first(&game);
        if id == "E014" {
            let mut two = game.clone();
            two.public.players[0].supply.wood = 10;
            two.public.players[0].supply.reed = 4;
            let bundle = two.legal_anytime_actions(0).pop().unwrap();
            two.apply_free(0, bundle).unwrap();
            assert_eq!(two.public.players[0].rooms(), 4);
            assert_eq!(two.public.players[0].supply.wood, 0);
        }
        let mut forged = action.clone();
        if let FreeAction::CardAnytime { payload, .. } = &mut forged {
            *payload = AnytimePayload::Quantity(0);
        }
        reject(&mut game, forged);
        game.apply_free(0, action).unwrap();
        assert_eq!(game.public.workers_placed[0], 0);
        assert!(game.legal_anytime_actions(0).is_empty(), "{id}");
    }
}

#[test]
fn on_play_purchases_allow_declining_or_paying_exactly_once() {
    use crate::engine::{Action, Detail};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    let offers = [("C057", 3, Good::Vegetable, 1), ("C143", 1, Good::Stone, 2)];
    for (id, price, good, amount) in offers {
        let mut game = setup(id);
        game.public.players[0].played_cards.clear();
        game.cards.hands[0].push(id.into());
        game.public.players[0].supply.food = price;
        let card_id = id.into();
        let (space, detail) = if id == "C057" {
            (Space::MeetingPlace, Detail::PlayMinor { card_id })
        } else {
            (Space::Lessons, Detail::PlayOccupation { card_id })
        };
        let result = game.apply_with_decisions(Action { space, detail }).unwrap();
        let Transition::Paused(offer) = result else {
            panic!("missing purchase offer for {id}");
        };
        assert!(matches!(
            offer.kind,
            PendingKind::SpendResource { optional: true, .. }
        ));
        for option_index in [None, Some(0)] {
            let mut resolved = game.clone();
            resolved
                .resolve_pending_and_resume(PendingResolution::SpendResource { option_index })
                .unwrap();
            let owner = &resolved.public.players[0];
            let expected = if option_index.is_some() {
                (0, amount)
            } else {
                (price, 0)
            };
            assert_eq!((owner.supply.food, owner.supply.get(good)), expected);
        }
    }
}

#[test]
fn large_pottery_is_dealt_as_a_minor_and_returns_the_physical_major() {
    use crate::engine::{Action, Detail};
    let mut game = setup("D060");
    let set = card_set_for_game(4, true);
    let card = set.definition("D060").unwrap();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(
        crate::card_events::building_resources_converted_to_food_by_card(card),
        vec![Good::Clay]
    );
    let p = &mut game.public.players[0];
    p.played_cards.clear();
    p.card_points = 0;
    p.supply.clay = 1;
    p.supply.stone = 1;
    game.cards.hands[0].push("D060".into());
    let play = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D060".into(),
        },
    };
    assert!(game.apply(play.clone()).is_err());
    game.public
        .improvement_market
        .retain(|&major| major != Improvement::Pottery);
    let owner = &mut game.public.players[0];
    owner.improvements.push(Improvement::Pottery);
    game.apply(play).unwrap();
    let p = &game.public.players[0];
    assert_eq!((p.supply.clay, p.supply.stone, p.card_points), (0, 0, 3));
    assert!(p.improvements.is_empty());
    let market = &game.public.improvement_market;
    assert!(market.contains(&Improvement::Pottery));
}

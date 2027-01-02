//! Real B012 rearrangement via the same Session::free endpoint as Web.
//! No direct mutation of cards, animals, resources, round, or occupancy.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, CardAnimalState, Detail, FreeAction};
use agricola_re_ai::model::{Animal, Config, Game, Space, Tile};
use agricola_re_ai::web::Session;
use serde_json::json;

fn stockyard_with_two_species() -> (Game, usize) {
    let deck = card_set_for_game(4, true);
    assert!(deck.definition("B012").is_some());
    let mut hands = vec![vec!["B012".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = deck
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B012");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 4,
        seed: 22,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, deck, hands, 0).unwrap();

    for _ in 0..100 {
        let active = game.public.active_player;
        let player = &game.public.players[0];
        let legal = game.legal_spaces();
        let played = player.played_cards.iter().any(|id| id == "B012");
        let stable = player.farm.iter().position(|cell| cell.stable);
        if active == 0 && played && player.pet == Some(Animal::Sheep) {
            if let Some(cell) = stable {
                if player.farm[cell].stable_animal == Some(Animal::Boar) {
                    game.validate().unwrap();
                    return (game, cell);
                }
            }
        }
        let planned = if active != 0 {
            None
        } else if !played && player.supply.wood >= 1 && player.supply.stone >= 1
            && legal.contains(&Space::MeetingPlace)
        {
            Some((
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B012".into(),
                },
            ))
        } else if (!played || stable.is_none()) && player.supply.wood < 3
            && legal.contains(&Space::Forest)
        {
            Some((Space::Forest, Detail::None))
        } else if !played && player.supply.stone == 0
            && legal.contains(&Space::ResourceMarket)
        {
            Some((Space::ResourceMarket, Detail::None))
        } else if played && stable.is_none() && player.supply.wood >= 2
            && legal.contains(&Space::FarmExpansion)
        {
            let cell = player
                .farm
                .iter()
                .position(|cell| matches!(cell.tile, Tile::Empty))
                .unwrap();
            Some((
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![cell],
                },
            ))
        } else if played && stable.is_some() && player.pet.is_none()
            && legal.contains(&Space::SheepMarket)
        {
            let count = game.public.animal_accumulations[&Space::SheepMarket];
            if count > 0 {
                Some((
                    Space::SheepMarket,
                    Detail::Animals(AnimalPlan {
                        animal: Animal::Sheep,
                        to_pastures: vec![],
                        to_stables: vec![],
                        pet: true,
                        cook: 0,
                        discard: count - 1,
                        to_cards: vec![],
                    }),
                ))
            } else {
                None
            }
        } else if let Some(cell) = stable.filter(|_| {
            played && player.pet == Some(Animal::Sheep) && legal.contains(&Space::PigMarket)
        }) {
            let count = game.public.animal_accumulations[&Space::PigMarket];
            if count > 0 {
                Some((
                    Space::PigMarket,
                    Detail::Animals(AnimalPlan {
                        animal: Animal::Boar,
                        to_pastures: vec![],
                        to_stables: vec![cell],
                        pet: false,
                        cook: 0,
                        discard: count - 1,
                        to_cards: vec![],
                    }),
                ))
            } else {
                None
            }
        } else {
            None
        };
        let (space, detail) = planned.unwrap_or_else(|| {
            (
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Grove,
                    Space::Copse,
                    Space::TravelingPlayers,
                    Space::Hollow,
                    Space::GrainSeeds,
                ]
                .into_iter()
                .find(|space| legal.contains(space))
                .expect("an ordinary non-market work space"),
                Detail::None,
            )
        });
        game.apply(Action { space, detail })
            .unwrap_or_else(|error| panic!("R{} seat {active} {space:?}: {error}", game.public.round));
    }
    panic!("real B012 fixture must reach a sheep pet and a boar stable");
}

fn rearrange(card: Vec<Animal>, pet: Option<Animal>, stable: Vec<(usize, Animal)>) -> serde_json::Value {
    json!({
        "action": FreeAction::RearrangeAnimals {
            pasture: vec![],
            stables: stable,
            stable_extras: vec![],
            pet,
            cards: vec![CardAnimalState {
                card_id: "B012".to_owned(),
                animals: card,
            }],
        }
    })
}

fn assert_stockyard(session: &Session, animals: &[Animal]) {
    let saved = session.export_save().unwrap();
    let replayed = Game::load_json(&saved["game"].to_string()).unwrap();
    let owner = &replayed.public.players[0];
    assert_eq!(owner.animal_count(Animal::Sheep), 1);
    assert_eq!(owner.animal_count(Animal::Boar), 1);
    assert_eq!(owner.animal_count(Animal::Cattle), 0);
    let holding = owner
        .card_animal_holdings
        .iter()
        .find(|card| card.card_id == "B012")
        .unwrap();
    assert_eq!(holding.animals, animals);
    assert_eq!(
        session.view()["public"],
        serde_json::to_value(&replayed.public).unwrap(),
    );
    let mut restored = Session::new(replayed.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    let after = restored.export_save().unwrap();
    assert_eq!(restored.view()["public"], session.view()["public"]);
    assert_eq!(
        Game::load_json(&after["game"].to_string())
            .unwrap()
            .state_hash(),
        replayed.state_hash(),
    );
}

#[test]
fn b012_web_rejects_mixed_final_stockyard_and_allows_atomic_species_swap() {
    let (game, stable) = stockyard_with_two_species();
    let mut session = Session::new(game.config.clone()).unwrap();
    let mut save = session.export_save().unwrap();
    save["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    session.import_save(&save).unwrap();
    assert_stockyard(&session, &[]);
    let original = session.export_save().unwrap()["game"].clone();

    let mixed = rearrange(vec![Animal::Sheep, Animal::Boar], None, vec![]);
    assert!(session.free(&mixed).is_err());
    assert_eq!(session.export_save().unwrap()["game"], original);
    assert_stockyard(&session, &[]);

    session
        .free(&rearrange(vec![Animal::Sheep], None, vec![(stable, Animal::Boar)]))
        .unwrap();
    assert_stockyard(&session, &[Animal::Sheep]);

    // A full-list replacement changes the slot's single species atomically.
    session
        .free(&rearrange(vec![Animal::Boar], Some(Animal::Sheep), vec![]))
        .unwrap();
    assert_stockyard(&session, &[Animal::Boar]);
    let old = session.export_save().unwrap()["game"].clone();
    assert!(session.free(&mixed).is_err());
    assert_eq!(session.export_save().unwrap()["game"], old);

    session
        .free(&rearrange(vec![], Some(Animal::Sheep), vec![(stable, Animal::Boar)]))
        .unwrap();
    assert_stockyard(&session, &[]);
}

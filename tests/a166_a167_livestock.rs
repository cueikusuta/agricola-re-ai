use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Game, House, Observation, Pasture, Space, Tile,
};

fn game_with_occupation(card_id: &str) -> Game {
    let config = Config {
        players: 4,
        seed: 16,
        additional_action_space_enabled: false,
    };
    let cards = card_set_for_game(4, true);
    let occupations: Vec<String> = std::iter::once(card_id.to_owned())
        .chain(
            cards
                .definitions
                .iter()
                .filter(|card| card.kind == CardKind::Occupation && card.id != card_id)
                .map(|card| card.id.clone()),
        )
        .take(28)
        .collect();
    let improvements: Vec<String> = std::iter::once("A021".to_owned())
        .chain(
            cards
                .definitions
                .iter()
                .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "A021")
                .map(|card| card.id.clone()),
        )
        .take(28)
        .collect();
    let hands = occupations
        .as_chunks::<7>()
        .0
        .iter()
        .zip(improvements.as_chunks::<7>().0)
        .map(|(occupations, improvements)| {
            occupations.iter().chain(improvements).cloned().collect()
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(config, cards, hands, 0).unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.into(),
        },
    })
    .unwrap();
    game
}

fn filler(game: &Game) -> Action {
    let available = game.available_spaces();
    let space = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::MeetingPlace,
        Space::ResourceMarket,
        Space::Grove,
        Space::Hollow,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .find(|space| available.contains(space))
    .expect("legal filler");
    Action {
        space,
        detail: Detail::None,
    }
}

struct Purchase(FeedingPlan);

impl HarvestDetailPolicy for Purchase {
    fn plan_feeding(&self, observation: &Observation) -> FeedingPlan {
        if observation.player_id == 0 {
            self.0.clone()
        } else {
            FeedingPlan::default()
        }
    }
}

fn purchase(animal: Animal) -> FeedingPlan {
    FeedingPlan {
        before_harvest_animal_purchases: [(
            "A166".into(),
            AnimalPlan {
                animal,
                pet: true,
                ..AnimalPlan::discard_all(animal, 0)
            },
        )]
        .into(),
        ..FeedingPlan::default()
    }
}

#[test]
fn a166_purchase_price_and_invalid_plans_match_preview_and_commit() {
    for (pastures, price) in [(0, 4), (2, 2), (5, 0)] {
        let mut game = game_with_occupation("A166");
        while game.public.round < 4 || !game.will_harvest_after_work() {
            game.apply(filler(&game)).unwrap();
        }
        let player = &mut game.public.players[0];
        for (id, cell) in [4, 8, 9, 13, 14].into_iter().take(pastures).enumerate() {
            let id = id as u8;
            player.farm[cell].tile = Tile::Pasture { id };
            player.fences.extend(pasture_border(&[cell]));
            player.pastures.push(Pasture {
                id,
                cells: vec![cell],
                animal: None,
                quantity: 0,
            });
        }
        if pastures == 2 {
            player.pastures[0].animal = Some(Animal::Cattle);
            player.pastures[0].quantity = 1;
        }
        player.supply.food = 4 + price;
        let action = filler(&game);
        let plan = purchase(Animal::Cattle);
        let mut plans = vec![FeedingPlan::default(); 4];
        plans[0] = plan.clone();
        let preview = game.preview_harvest(&action, Some(&plans)).unwrap();
        assert_eq!(preview.players[0].pet, Some(Animal::Cattle));
        assert_eq!(preview.players[0].supply.food, 0);

        let mut wrong_animal = game.clone();
        let hash = wrong_animal.state_hash();
        assert!(wrong_animal
            .apply_with_harvest_policy(action.clone(), &Purchase(purchase(Animal::Sheep)))
            .is_err());
        assert_eq!(wrong_animal.state_hash(), hash);

        let mut invalid_quantity = plan.clone();
        invalid_quantity
            .before_harvest_animal_purchases
            .get_mut("A166")
            .unwrap()
            .to_pastures = vec![(0, u32::MAX), (1, u32::MAX)];
        let mut invalid = game.clone();
        let hash = invalid.state_hash();
        assert!(invalid
            .apply_with_harvest_policy(action.clone(), &Purchase(invalid_quantity))
            .is_err());
        assert_eq!(invalid.state_hash(), hash);
        let mut skipped = game.clone();
        skipped.public.players[0].harvest_skip_pending = true;
        assert!(skipped.preview_harvest(&action, Some(&plans)).is_err());
        let hash = skipped.state_hash();
        assert!(skipped
            .apply_with_harvest_policy(action.clone(), &Purchase(plan.clone()))
            .is_err());
        assert_eq!(skipped.state_hash(), hash);

        if price > 0 {
            let mut cannot_pay = game.clone();
            cannot_pay.public.players[0].supply.food = price - 1;
            let hash = cannot_pay.state_hash();
            assert!(cannot_pay
                .apply_with_harvest_policy(action.clone(), &Purchase(plan.clone()))
                .is_err());
            assert_eq!(cannot_pay.state_hash(), hash);
        }
        game.apply_with_harvest_policy(action, &Purchase(plan))
            .unwrap();
        assert_eq!(game.public.players[0].pet, Some(Animal::Cattle));
        assert_eq!(game.public.players[0].supply.food, 0);
        if pastures == 2 {
            assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 3);
        }
    }
}

#[test]
fn a167_requires_room_and_stable_in_one_turn_and_uses_the_room_material() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    for (house, animal) in [
        (House::Wood, Animal::Sheep),
        (House::Clay, Animal::Boar),
        (House::Stone, Animal::Cattle),
    ] {
        let mut game = game_with_occupation("A167");
        while game.public.active_player != 0 {
            game.apply(filler(&game)).unwrap();
        }
        let player = &mut game.public.players[0];
        player.house = house;
        player.farm[13].stable = true;
        player.supply.wood = 12;
        player.supply.clay = 10;
        player.supply.stone = 10;
        player.supply.reed = 4;
        for (rooms, stables, expected) in [
            (vec![1, 2], vec![14], 1),
            (vec![1], vec![], 0),
            (vec![], vec![14], 0),
        ] {
            let mut case = game.clone();
            let transition = case
                .apply_with_plans(
                    Action {
                        space: Space::FarmExpansion,
                        detail: Detail::Build { rooms, stables },
                    },
                    None,
                    None,
                    &SimpleHarvestDetails,
                )
                .unwrap();
            match (transition, expected) {
                (Transition::Paused(pending), 1) => {
                    assert!(matches!(pending.kind, PendingKind::ChooseAnimalPlacement {
                        ref source_card, animal: offered, amount: 1,
                    } if source_card == "A167" && offered == animal));
                    for invalid in [
                        AnimalPlan::discard_all(
                            if animal == Animal::Sheep {
                                Animal::Boar
                            } else {
                                Animal::Sheep
                            },
                            1,
                        ),
                        AnimalPlan::discard_all(animal, 2),
                    ] {
                        let hash = case.state_hash();
                        assert!(case
                            .resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
                                plan: invalid
                            })
                            .is_err());
                        assert_eq!(case.state_hash(), hash);
                    }
                    case.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
                        plan: AnimalPlan {
                            to_stables: vec![14],
                            ..AnimalPlan::discard_all(animal, 0)
                        },
                    })
                    .unwrap();
                }
                (Transition::Completed, 0) => {}
                (other, _) => panic!("unexpected construction transition: {other:?}"),
            }
            assert_eq!(case.public.players[0].animal_count(animal), expected);
        }
    }
}

#[test]
fn a167_and_a021_resolve_once_in_the_chosen_order() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    let mut game = game_with_occupation("A167");
    while game.public.active_player != 0 {
        game.apply(filler(&game)).unwrap();
    }
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A021".into(),
        },
    })
    .unwrap();
    while game.public.active_player != 0 {
        game.apply(filler(&game)).unwrap();
    }
    game.public.players[0].supply.wood = 7;
    game.public.players[0].supply.reed = 2;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![14],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    let Transition::Paused(pending) = transition else {
        panic!("expected a trigger-order choice")
    };
    assert!(matches!(
        pending.kind,
        PendingKind::ChooseTriggerOrder { .. }
    ));
    for order in [vec![0, 1], vec![1, 0]] {
        let mut case = game.clone();
        let result = case
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: order,
            })
            .unwrap();
        assert_eq!(result, Transition::Completed);
        assert_eq!(case.public.players[0].family, 3);
        assert_eq!(case.public.players[0].animal_count(Animal::Sheep), 1);
    }
}

#[test]
fn livestock_cards_enter_only_the_four_player_experimental_pool() {
    for id in ["A166", "A167"] {
        assert!(card_set_for_game(4, true).definition(id).is_some());
        for players in [2, 3] {
            assert!(card_set_for_game(players, true).definition(id).is_none());
        }
        assert!(card_set_for_game(4, false).definition(id).is_none());
    }
}

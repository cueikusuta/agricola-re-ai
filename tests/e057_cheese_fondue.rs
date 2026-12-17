use agricola_re_ai::action_timing_ops::{
    apply_granted_action, GrantedActionOutcome, GrantedTimingAction,
};
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, BakeAllocation, Detail, Plant};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, RoundCard, Space, Tile,
};

const ID: &str = "E057";

fn round_card(game: &mut Game, target: RoundCard) {
    if !game.public.revealed.contains(&target) {
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == target)
            .unwrap();
        std::mem::swap(
            &mut game.public.revealed[0],
            &mut game.hidden_round_deck[index],
        );
    }
}

fn rig(with_card: bool, target: RoundCard) -> (Game, usize) {
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .unwrap();
    let owner = game.public.active_player;
    round_card(&mut game, target);
    if with_card {
        if !game.cards.hands[owner].iter().any(|id| id == ID) {
            if let Some(hand) = game
                .cards
                .hands
                .iter_mut()
                .find(|hand| hand.iter().any(|id| id == ID))
            {
                hand.retain(|id| id != ID);
            } else {
                let index = game.cards.undealt.iter().position(|id| id == ID).unwrap();
                game.cards.undealt.swap_remove(index);
            }
            game.cards.hands[owner].push(ID.into());
        }
        game.public.players[owner].supply.clay = 1;
        let points_before = game.public.players[owner].card_points;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor { card_id: ID.into() },
        })
        .unwrap();
        let player = &game.public.players[owner];
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.card_points, points_before + 1);
        assert!(player.played_cards.iter().any(|id| id == ID));
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, owner);
    }
    (game, owner)
}

fn add_major(game: &mut Game, owner: usize, improvement: Improvement) {
    let index = game
        .public
        .improvement_market
        .iter()
        .position(|&item| item == improvement)
        .unwrap();
    game.public.improvement_market.remove(index);
    game.public.players[owner].improvements.push(improvement);
}

#[test]
fn e057_is_a_paid_one_point_minor_in_each_standard_pool() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let card = set
            .definition(ID)
            .expect("E057 must be in the actual standard pool");
        assert_eq!(
            (card.kind, &card.cost[..], card.points),
            (CardKind::MinorImprovement, &[(Good::Clay, 1)][..], 1)
        );
    }
}

#[test]
fn e057_pays_once_per_multi_oven_bake_for_each_owned_species() {
    let cases = [
        (true, None, None, 0),
        (true, Some(Animal::Boar), None, 0),
        (true, Some(Animal::Sheep), None, 1),
        (true, Some(Animal::Cattle), None, 1),
        (true, Some(Animal::Sheep), Some(Animal::Sheep), 1),
        (true, Some(Animal::Sheep), Some(Animal::Cattle), 2),
        (false, Some(Animal::Sheep), Some(Animal::Cattle), 0),
    ];
    for (with_card, pet, stabled, bonus) in cases {
        let (mut game, owner) = rig(with_card, RoundCard::GrainUtilization);
        add_major(&mut game, owner, Improvement::ClayOven);
        add_major(&mut game, owner, Improvement::Hearth4);
        // An opponent's sheep is never taken into account.
        game.public.players[1 - owner].pet = Some(Animal::Sheep);
        let player = &mut game.public.players[owner];
        player.pet = pet;
        if let Some(animal) = stabled {
            let empty = player
                .farm
                .iter_mut()
                .find(|cell| cell.tile == Tile::Empty)
                .unwrap();
            empty.stable = true;
            empty.stable_animal = Some(animal);
        }
        player.supply.grain = 3;
        let before = player.supply.food;
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::SowDetailed {
                plantings: vec![],
                baking: vec![
                    BakeAllocation {
                        improvement: Improvement::ClayOven,
                        grain: 1,
                    },
                    BakeAllocation {
                        improvement: Improvement::Hearth4,
                        grain: 2,
                    },
                ],
            },
        })
        .unwrap();
        let player = &game.public.players[owner];
        assert_eq!(
            player.supply.food,
            before + 5 + 2 * 3 + bonus,
            "{with_card:?} {pet:?} {stabled:?}"
        );
        assert_eq!(player.supply.grain, 0);
        game.validate().unwrap();
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(restored.state_hash(), game.state_hash());
    }
}

#[test]
fn e057_ignores_sow_only_and_rejects_food_overflow_before_spending_grain() {
    let (mut game, owner) = rig(true, RoundCard::GrainUtilization);
    add_major(&mut game, owner, Improvement::Fireplace2);
    let player = &mut game.public.players[owner];
    player.pet = Some(Animal::Sheep);
    player.supply.grain = 2;
    player.supply.food = u32::MAX - 2;
    let before = game.state_hash();
    let bake = Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    };
    assert!(
        game.apply(bake).is_err(),
        "the extra food must be included in the checked amount"
    );
    assert_eq!(game.state_hash(), before);
    let player = &mut game.public.players[owner];
    let cell = player
        .farm
        .iter()
        .position(|cell| cell.tile == Tile::Empty)
        .unwrap();
    player.farm[cell].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, u32::MAX - 2);
    assert_eq!(game.public.players[owner].supply.grain, 1);
}

#[test]
fn e057_applies_to_real_oven_purchase_and_card_granted_baking() {
    let (mut buying, owner) = rig(true, RoundCard::MajorImprovement);
    let player = &mut buying.public.players[owner];
    player.supply.set(Good::Clay, 3);
    player.supply.set(Good::Stone, 1);
    player.supply.grain = 2;
    player.pet = Some(Animal::Cattle);
    let initial = player.supply.food;
    buying
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::BuyDetailed {
                improvement: Improvement::ClayOven,
                instant_baking: vec![BakeAllocation {
                    improvement: Improvement::ClayOven,
                    grain: 1,
                }],
            },
        })
        .unwrap();
    assert_eq!(buying.public.players[owner].supply.food, initial + 6);
    assert_eq!(buying.public.players[owner].supply.grain, 1);
    assert_eq!(
        apply_granted_action(&mut buying, owner, GrantedTimingAction::BakeBread, None).unwrap(),
        GrantedActionOutcome::BakedBread {
            grain_baked: 1,
            food_gained: 6
        },
    );
    assert_eq!(buying.public.players[owner].supply.food, initial + 12);
    assert_eq!(buying.public.players[owner].supply.grain, 0);
}

#[test]
fn e057_counts_card_housed_animals_that_remain_after_payment() {
    use agricola_re_ai::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};

    for (grain_before, expected_bonus) in [(1, 0), (2, 1)] {
        let (mut game, owner) = rig(true, RoundCard::GrainUtilization);
        add_major(&mut game, owner, Improvement::Fireplace2);
        let card = "C086";
        if let Some(hand) = game
            .cards
            .hands
            .iter_mut()
            .find(|hand| hand.iter().any(|id| id == card))
        {
            hand.retain(|id| id != card);
        } else {
            let index = game.cards.undealt.iter().position(|id| id == card).unwrap();
            game.cards.undealt.swap_remove(index);
        }
        let player = &mut game.public.players[owner];
        player.played_cards.push(card.into());
        let mut holding =
            CardAnimalHolding::new(card, SlotKind::Mixed, SlotCapacity::PerGrainInSupply);
        holding.animals.push(Animal::Sheep);
        player.card_animal_holdings.push(holding);
        player.supply.grain = grain_before;
        let food_before = player.supply.food;
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .unwrap();
        let player = &game.public.players[owner];
        assert_eq!(player.supply.food, food_before + 2 + expected_bonus);
        assert_eq!(player.animal_count(Animal::Sheep), expected_bonus);
        game.validate().unwrap();
    }
}

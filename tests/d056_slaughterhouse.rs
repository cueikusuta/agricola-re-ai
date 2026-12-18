//! D056 屠畜場 (Fatstock Stretcher): whenever the owner converts a sheep or
//! wild boar into food using a cooking improvement (the bowl-icon fireplace /
//! cooking hearth set), gain 1 additional food per converted animal.
//!
//! The engine's cooking conversion routes are the anytime cook
//! (`FreeAction::CookAnimal`), cooking while accommodating market animals
//! (`place_animals` with `plan.cook`), and the harvest feeding slaughter
//! (`feed_animals`). Contract: data/bga-card-tests/D056.json.
use agricola_re_ai::cards::{
    card_set_for_game, play, update_card_points_on_play, verified_band_d_cards, CardKind, CardSet,
};
use agricola_re_ai::d_round_and_cooking_ops::{
    apply_slaughterhouse_bonus, slaughterhouse_bonus_per_animal,
};
use agricola_re_ai::engine::{Action, AnimalLocation, AnimalPlan, Detail, FreeAction};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Game, Good, Improvement, Pasture, Player, RoundCard, Space,
    Tile,
};

fn carded_game() -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed: 5,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("carded game setup")
}

/// Reveal a round card in the current round without touching the rest of the
/// deck (same setup idiom as tests/m8_detail_api_audit.rs).
fn reveal(game: &mut Game, target: RoundCard) {
    if game.public.revealed.contains(&target) {
        return;
    }
    let index = game
        .hidden_round_deck
        .iter()
        .position(|&card| card == target)
        .expect("card is still hidden");
    let swap = game.public.revealed.len() - 1;
    let displaced = game.public.revealed[swap];
    game.public.revealed[swap] = target;
    game.hidden_round_deck[index] = displaced;
}

/// Move a major improvement from the market to a player, keeping the
/// "exactly one physical copy" invariant of `Game::validate`.
fn give_improvement(game: &mut Game, player: usize, item: Improvement) {
    let index = game
        .public
        .improvement_market
        .iter()
        .position(|&entry| entry == item)
        .expect("improvement starts in the market");
    game.public.improvement_market.remove(index);
    game.public.players[player].improvements.push(item);
}

/// Place `card_id` directly into `player`'s played area, removing it from
/// whichever zone holds it so the one-zone-per-card invariant stays intact.
fn give_played_card(game: &mut Game, player: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            break;
        }
    }
    if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
        game.cards.undealt.remove(pos);
    }
    for (seat, other) in game.public.players.iter_mut().enumerate() {
        if seat != player {
            if let Some(pos) = other.played_cards.iter().position(|id| id == card_id) {
                other.played_cards.remove(pos);
            }
        }
    }
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    let p = &mut game.public.players[player];
    p.played_cards.push(card_id.to_string());
    update_card_points_on_play(p, points).expect("card points update");
}

/// One fenced two-cell pasture on the given farmyard cells.
fn add_pasture(
    game: &mut Game,
    player: usize,
    id: u8,
    cells: &[usize],
    animal: Option<Animal>,
    quantity: u32,
) {
    let p = &mut game.public.players[player];
    for &cell in cells {
        p.farm[cell].tile = Tile::Pasture { id };
    }
    p.fences.extend(pasture_border(cells));
    p.pastures.push(Pasture {
        id,
        cells: cells.to_vec(),
        animal,
        quantity,
    });
}

/* ------------------------------------------------------- definition / play */

#[test]
fn d056_is_registered_in_the_default_pool_as_a_one_wood_minor() {
    let set = card_set_for_game(2, true);
    let card = set.definition("D056").expect("D056 joins the default pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(
        card.effects.is_empty(),
        "the grant is applied at the engine cooking-conversion sites"
    );
}

/// Contract D056-cost-prereq: printed cost 1 wood, no prerequisite; the card
/// stays in the owner's played area (Issue #715: not a traveling card).
#[test]
fn d056_plays_for_one_wood_and_stays_in_the_played_area() {
    let set = CardSet {
        definitions: verified_band_d_cards(),
    };
    let mut hand = vec!["D056".to_string()];
    let mut owner = Player::new(0, 0);
    owner.supply.wood = 1;
    play(
        &set,
        &mut hand,
        &mut owner,
        "D056",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("D056 plays with 1 wood and no prerequisite");
    assert!(!hand.iter().any(|id| id == "D056"));
    assert!(owner.played_cards.iter().any(|id| id == "D056"));
    assert_eq!(owner.supply.wood, 0, "the printed 1 wood cost is paid");

    let mut poor = Player::new(0, 0);
    let mut poor_hand = vec!["D056".to_string()];
    assert!(
        play(
            &set,
            &mut poor_hand,
            &mut poor,
            "D056",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "without the wood the play is illegal"
    );
    assert_eq!(poor.played_cards.len(), 0);
}

/* ------------------------------------------------------------ bonus helper */

#[test]
fn d056_bonus_helpers_only_pay_sheep_and_boar_owners() {
    let mut owner = Player::new(0, 0);
    assert_eq!(
        slaughterhouse_bonus_per_animal(&owner, Animal::Sheep),
        0,
        "no played card, no bonus"
    );
    owner.played_cards.push("D056".into());
    assert_eq!(slaughterhouse_bonus_per_animal(&owner, Animal::Sheep), 1);
    assert_eq!(slaughterhouse_bonus_per_animal(&owner, Animal::Boar), 1);
    assert_eq!(
        slaughterhouse_bonus_per_animal(&owner, Animal::Cattle),
        0,
        "cattle conversions never qualify"
    );
    assert_eq!(
        apply_slaughterhouse_bonus(&mut owner, Animal::Sheep, 3),
        3,
        "one bonus food per converted sheep or boar"
    );
    assert_eq!(owner.supply.food, 3);
    assert_eq!(apply_slaughterhouse_bonus(&mut owner, Animal::Cattle, 3), 0);
    assert_eq!(owner.supply.food, 3, "the cattle conversion grants nothing");
}

/* ------------------------------------------------------- anytime free cook */

/// Contract D056-sheep-conversion-food: converting a sheep (or wild boar) to
/// food with a cooking improvement grants 1 additional food.
#[test]
fn d056_anytime_cook_grants_one_extra_food_per_sheep_or_boar_not_cattle() {
    fn setup(with_d056: bool) -> (Game, usize) {
        let mut game = carded_game();
        let owner = game.public.active_player;
        if with_d056 {
            give_played_card(&mut game, owner, "D056");
        }
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        {
            let p = &mut game.public.players[owner];
            p.supply.food = 0;
        }
        add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);
        (game, owner)
    }

    let (mut game, owner) = setup(true);
    game.apply_free(
        owner,
        FreeAction::CookAnimal {
            animal: Animal::Sheep,
            source: AnimalLocation::Pasture(0),
            quantity: 1,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 3,
        "fireplace cooks a sheep into 2 food, D056 adds 1"
    );
    game.apply_free(
        owner,
        FreeAction::CookAnimal {
            animal: Animal::Sheep,
            source: AnimalLocation::Pasture(0),
            quantity: 1,
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, 6);

    // Boar conversions qualify too (fireplace: 2 + 1).
    add_pasture(&mut game, owner, 1, &[6, 7], Some(Animal::Boar), 1);
    game.apply_free(
        owner,
        FreeAction::CookAnimal {
            animal: Animal::Boar,
            source: AnimalLocation::Pasture(1),
            quantity: 1,
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, 9);

    // Cattle conversions never qualify (fireplace: 3 + 0).
    add_pasture(&mut game, owner, 2, &[8, 9], Some(Animal::Cattle), 1);
    game.apply_free(
        owner,
        FreeAction::CookAnimal {
            animal: Animal::Cattle,
            source: AnimalLocation::Pasture(2),
            quantity: 1,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 12,
        "cattle conversion gains no D056 bonus"
    );
    game.validate().unwrap();

    // Without D056 the same cook yields the plain fireplace rate only.
    let (mut control, owner) = setup(false);
    control
        .apply_free(
            owner,
            FreeAction::CookAnimal {
                animal: Animal::Sheep,
                source: AnimalLocation::Pasture(0),
                quantity: 1,
            },
        )
        .unwrap();
    assert_eq!(
        control.public.players[owner].supply.food, 2,
        "no D056, no extra food"
    );
}

/* ------------------------------------------------ market take with cooking */

#[test]
fn d056_cooking_market_animals_pays_one_bonus_per_sheep() {
    fn setup(with_d056: bool) -> (Game, usize) {
        let mut game = carded_game();
        let owner = game.public.active_player;
        if with_d056 {
            give_played_card(&mut game, owner, "D056");
        }
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        {
            let p = &mut game.public.players[owner];
            p.supply.food = 0;
            p.farm[12].stable = true;
        }
        add_pasture(&mut game, owner, 0, &[2, 3], None, 0);
        reveal(&mut game, RoundCard::SheepMarket);
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 4);
        (game, owner)
    }

    let plan = AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![(0, 1)],
        to_stables: vec![12],
        pet: false,
        cook: 2,
        discard: 0,
        to_cards: vec![],
    };

    let (mut game, owner) = setup(true);
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(plan.clone()),
    })
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 6,
        "2 cooked sheep: fireplace 2 x 2 + D056 2 x 1"
    );
    game.validate().unwrap();

    let (mut control, owner) = setup(false);
    control
        .apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(plan),
        })
        .unwrap();
    assert_eq!(
        control.public.players[owner].supply.food, 4,
        "without D056 only the fireplace yield"
    );
}

/* -------------------------------------------------------- harvest feeding */

#[test]
fn d056_feeding_slaughter_yields_one_extra_food_per_sheep() {
    fn setup(with_d056: bool) -> (Game, usize) {
        let mut game = carded_game();
        while game.public.revealed.len() < 4 {
            let next = game.hidden_round_deck.remove(0);
            game.public.revealed.push(next);
        }
        game.public.round = 4;
        game.public.used = [Space::DayLaborer, Space::Fishing, Space::Forest]
            .into_iter()
            .collect();
        game.public.workers_placed = vec![1, 2];
        game.public.active_player = 0;
        let owner = game.public.active_player;
        if with_d056 {
            give_played_card(&mut game, owner, "D056");
        }
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        {
            let p = &mut game.public.players[owner];
            p.supply.food = 0;
            p.supply.grain = 0;
            p.supply.vegetable = 0;
        }
        add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);
        assert!(game.will_harvest_after_work());
        (game, owner)
    }

    // Round-4 harvest: the family owes 4 food and only the two sheep can pay.
    // With D056 each slaughtered sheep yields 2 + 1 food, so 6 food covers the
    // meals and 1 food per sheep stays in supply.
    let (mut game, owner) = setup(true);
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    let p = &game.public.players[owner];
    assert_eq!(p.supply.food, 2, "6 created food minus the 4 owed meals");
    assert_eq!(p.begging, 0);
    assert_eq!(p.animal_count(Animal::Sheep), 0);
    game.validate().unwrap();

    let (mut control, owner) = setup(false);
    control
        .apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
    let p = &control.public.players[owner];
    assert_eq!(
        p.supply.food, 0,
        "without D056 the 4 created food exactly covers the meals"
    );
    assert_eq!(p.begging, 0);
}

/* ------------------------------------------------ animal play cost cook */

/// Cooking an animal to pay a play cost (D082 狩りの記念品: return or cook
/// 1 wild boar) is a cooking conversion too.
#[test]
fn d056_cooking_an_animal_play_cost_gains_the_bonus() {
    fn setup(with_d056: bool) -> (CardSet, Vec<String>, Player) {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let mut owner = Player::new(0, 0);
        if with_d056 {
            owner.played_cards.push("D056".into());
        }
        owner.improvements.push(Improvement::Fireplace2);
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![1],
            animal: Some(Animal::Boar),
            quantity: 1,
        });
        (set, vec!["D082".to_string()], owner)
    }

    let (set, mut hand, mut owner) = setup(true);
    play(
        &set,
        &mut hand,
        &mut owner,
        "D082",
        CardKind::MinorImprovement,
        2,
        0,
    )
    .expect("D082 pays its boar cost by cooking");
    assert!(owner.played_cards.iter().any(|id| id == "D082"));
    assert_eq!(owner.animal_count(Animal::Boar), 0);
    assert_eq!(
        owner.supply.food, 3,
        "fireplace cooks the boar into 2 food, D056 adds 1"
    );

    let (set, mut hand, mut owner) = setup(false);
    play(
        &set,
        &mut hand,
        &mut owner,
        "D082",
        CardKind::MinorImprovement,
        2,
        0,
    )
    .expect("D082 pays its boar cost by cooking");
    assert_eq!(
        owner.supply.food, 2,
        "without D056 only the fireplace yield"
    );
}

/* ------------------------------------------------------------- negatives */

#[test]
fn d056_discarding_an_animal_without_a_cooking_improvement_grants_nothing() {
    let mut game = carded_game();
    let owner = game.public.active_player;
    give_played_card(&mut game, owner, "D056");
    {
        let p = &mut game.public.players[owner];
        p.supply.food = 0;
    }
    add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 1);
    game.apply_free(
        owner,
        FreeAction::DiscardAnimal {
            animal: Animal::Sheep,
            source: AnimalLocation::Pasture(0),
            quantity: 1,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 0,
        "discarding an animal is not a cooking conversion"
    );
    // And cooking without any cooking improvement stays illegal.
    assert!(game
        .apply_free(
            owner,
            FreeAction::CookAnimal {
                animal: Animal::Sheep,
                source: AnimalLocation::Pasture(0),
                quantity: 1,
            },
        )
        .is_err());
    game.validate().unwrap();
}

#![allow(dead_code, unused_imports)]
//! C053 三つ足やかん (Gypsy's Crock): whenever the owner uses a cooking
//! improvement (pot-icon improvement: fireplace / cooking hearth) to
//! simultaneously convert 2 goods into food, gain 1 additional food — one
//! per pair converted in that single use (floor(n / 2)). Goods includes
//! animals, and grain baked on a cooking improvement counts as a converted
//! good; grain baked on an oven does not.
//!
//! The engine's cooking-conversion routes are the anytime cook
//! (`FreeAction::CookAnimal`), the anytime fireplace-rate crop conversion
//! (`FreeAction::ConvertCrop`), cooking while accommodating market animals
//! (`place_animals` with `plan.cook`), paying an animal play cost by cooking
//! (`pay_animal_play_cost`), bread baking (`bake_allocated`), and the
//! harvest feeding slaughter/conversion (`feed` in src/harvest.rs, settled
//! as one batch). Contract: data/bga-card-tests/C053.json.
use agricola_re_ai::cards::{
    card_set_for_game, play, update_card_points_on_play, verified_band_d_cards, CardKind, CardSet,
};
use agricola_re_ai::d_round_and_cooking_ops::{apply_gypsy_crock_bonus, gypsy_crock_bonus_food};
use agricola_re_ai::engine::{
    Action, AnimalLocation, AnimalPlan, BakeAllocation, Detail, FreeAction,
};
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
/// deck (same setup idiom as tests/d056_slaughterhouse.rs).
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
fn c053_is_registered_in_the_default_pool_as_a_two_clay_minor() {
    let set = card_set_for_game(2, true);
    let card = set.definition("C053").expect("C053 joins the default pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Clay, 2)]);
    assert_eq!(card.points, 1);
    assert!(
        card.effects.is_empty(),
        "the grant is applied at the engine cooking-conversion sites"
    );
}

/* ------------------------------------------------------------ bonus helper */

#[test]
fn c053_bonus_helpers_pay_one_food_per_converted_pair_to_the_owner() {
    let mut owner = Player::new(0, 0);
    assert_eq!(gypsy_crock_bonus_food(&owner, 4), 0, "no played card, no bonus");
    owner.played_cards.push("C053".into());
    assert_eq!(gypsy_crock_bonus_food(&owner, 1), 0);
    assert_eq!(gypsy_crock_bonus_food(&owner, 2), 1);
    assert_eq!(gypsy_crock_bonus_food(&owner, 3), 1);
    assert_eq!(gypsy_crock_bonus_food(&owner, 4), 2);
    assert_eq!(
        apply_gypsy_crock_bonus(&mut owner, 5),
        2,
        "one bonus food per pair converted at the same time"
    );
    assert_eq!(owner.supply.food, 2);
}

/// Contract C053-cost-prereq (spec: 2 clay, no prerequisite): the card plays
/// for its printed cost and stays in the owner's played area.
#[test]
fn c053_plays_for_two_clay_and_stays_in_the_played_area() {
    let set = CardSet {
        definitions: vec![
            card_set_for_game(2, true)
                .definition("C053")
                .expect("C053 in pool")
                .clone(),
        ],
    };
    let mut hand = vec!["C053".to_string()];
    let mut owner = Player::new(0, 0);
    owner.supply.clay = 2;
    play(
        &set,
        &mut hand,
        &mut owner,
        "C053",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("C053 plays with 2 clay and no prerequisite");
    assert!(!hand.iter().any(|id| id == "C053"));
    assert!(owner.played_cards.iter().any(|id| id == "C053"));
    assert_eq!(owner.supply.clay, 0, "the printed 2 clay cost is paid");

    let mut poor = Player::new(0, 0);
    let mut poor_hand = vec!["C053".to_string()];
    assert!(
        play(
            &set,
            &mut poor_hand,
            &mut poor,
            "C053",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "without the clay the play is illegal"
    );
    assert!(poor.played_cards.is_empty());
}

//! harvest feeding slaughter/conversion (`feed` in src/harvest.rs, settled
//! as one batch). Contract: data/bga-card-tests/C053.json.
use agricola_re_ai::cards::{
    card_set_for_game, play, update_card_points_on_play, verified_band_d_cards, CardKind, CardSet,
};
use agricola_re_ai::d_round_and_cooking_ops::{apply_gypsy_crock_bonus, gypsy_crock_bonus_food};
use agricola_re_ai::engine::{
    Action, AnimalLocation, AnimalPlan, BakeAllocation, Detail, FreeAction,
};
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
/// deck (same setup idiom as tests/d056_slaughterhouse.rs).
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
fn c053_is_registered_in_the_default_pool_as_a_two_clay_minor() {
    let set = card_set_for_game(2, true);
    let card = set.definition("C053").expect("C053 joins the default pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Clay, 2)]);
    assert_eq!(card.points, 1);
    assert!(
        card.effects.is_empty(),
        "the grant is applied at the engine cooking-conversion sites"
    );
}

/* ------------------------------------------------------------ bonus helper */

#[test]
fn c053_bonus_helpers_pay_one_food_per_converted_pair_to_the_owner() {
    let mut owner = Player::new(0, 0);
    assert_eq!(gypsy_crock_bonus_food(&owner, 4), 0, "no played card, no bonus");
    owner.played_cards.push("C053".into());
    assert_eq!(gypsy_crock_bonus_food(&owner, 1), 0);
    assert_eq!(gypsy_crock_bonus_food(&owner, 2), 1);
    assert_eq!(gypsy_crock_bonus_food(&owner, 3), 1);
    assert_eq!(gypsy_crock_bonus_food(&owner, 4), 2);
    assert_eq!(
        apply_gypsy_crock_bonus(&mut owner, 5),
        2,
        "one bonus food per pair converted at the same time"
    );
    assert_eq!(owner.supply.food, 2);
}

/// Contract C053-cost-prereq (spec: 2 clay, no prerequisite): the card plays
/// for its printed cost and stays in the owner's played area.
#[test]
fn c053_plays_for_two_clay_and_stays_in_the_played_area() {
    let set = CardSet {
        definitions: vec![
            card_set_for_game(2, true)
                .definition("C053")
                .expect("C053 in pool")
                .clone(),
        ],
    };
    let mut hand = vec!["C053".to_string()];
    let mut owner = Player::new(0, 0);
    owner.supply.clay = 2;
    play(
        &set,
        &mut hand,
        &mut owner,
        "C053",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("C053 plays with 2 clay and no prerequisite");
    assert!(!hand.iter().any(|id| id == "C053"));
    assert!(owner.played_cards.iter().any(|id| id == "C053"));
    assert_eq!(owner.supply.clay, 0, "the printed 2 clay cost is paid");

    let mut poor = Player::new(0, 0);
    let mut poor_hand = vec!["C053".to_string()];
    assert!(
        play(
            &set,
            &mut poor_hand,
            &mut poor,
            "C053",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "without the clay the play is illegal"
    );
    assert!(poor.played_cards.is_empty());
}

/* ------------------------------------------------------- anytime free cook */

/// Contract C053-normal: cooking 2 sheep in one anytime action (one use of
/// the fireplace) grants 1 additional food; cooking 1 sheep in a separate
/// action grants none (contract C053-one-good).
#[test]
fn c053_anytime_cook_batch_grants_one_extra_food_per_pair() {
    fn setup(with_c053: bool, sheep: u32) -> (Game, usize) {
        let mut game = carded_game();
        let owner = game.public.active_player;
        if with_c053 {
            give_played_card(&mut game, owner, "C053");
        }
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        game.public.players[owner].supply.food = 0;
        add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), sheep);
        (game, owner)
    }

    let (mut game, owner) = setup(true, 3);
    game.apply_free(
        owner,
        FreeAction::CookAnimal {
            animal: Animal::Sheep,
            source: AnimalLocation::Pasture(0),
            quantity: 2,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 5,
        "2 cooked sheep: fireplace 2 x 2 + C053 pair bonus 1"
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
    assert_eq!(
        game.public.players[owner].supply.food, 7,
        "a separate single-sheep cook forms a 1-good batch: no pair bonus"
    );
    game.validate().unwrap();

    // Four goods at once grant 2 additional food (per-pair reading).
    let (mut game, owner) = setup(true, 4);
    game.apply_free(
        owner,
        FreeAction::CookAnimal {
            animal: Animal::Sheep,
            source: AnimalLocation::Pasture(0),
            quantity: 4,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 10,
        "4 cooked sheep: fireplace 4 x 2 + C053 pair bonus 2"
    );

    // Without C053 the same batch yields the plain fireplace rate only.
    let (mut control, owner) = setup(false, 2);
    control
        .apply_free(
            owner,
            FreeAction::CookAnimal {
                animal: Animal::Sheep,
                source: AnimalLocation::Pasture(0),
                quantity: 2,
            },
        )
        .unwrap();
    assert_eq!(
        control.public.players[owner].supply.food, 4,
        "no C053, no extra food"
    );
}

/* --------------------------------------------- anytime crop conversion */

/// Converting 2 vegetables through the fireplace in one anytime action
/// grants 1 additional food; raw 1:1 vegetable conversions (no cooking
/// improvement) never count.
#[test]
fn c053_converting_fireplace_vegetables_grants_one_extra_food_per_pair() {
    fn setup(with_c053: bool, with_fireplace: bool) -> (Game, usize) {
        let mut game = carded_game();
        let owner = game.public.active_player;
        if with_c053 {
            give_played_card(&mut game, owner, "C053");
        }
        if with_fireplace {
            give_improvement(&mut game, owner, Improvement::Fireplace2);
        }
        let p = &mut game.public.players[owner];
        p.supply.food = 0;
        p.supply.vegetable = 2;
        (game, owner)
    }

    let (mut game, owner) = setup(true, true);
    game.apply_free(
        owner,
        FreeAction::ConvertCrop {
            good: Good::Vegetable,
            quantity: 2,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 5,
        "fireplace turns 2 vegetables into 2 x 2 food, C053 adds 1"
    );
    game.validate().unwrap();

    let (mut raw, owner) = setup(true, false);
    raw.apply_free(
        owner,
        FreeAction::ConvertCrop {
            good: Good::Vegetable,
            quantity: 2,
        },
    )
    .unwrap();
    assert_eq!(
        raw.public.players[owner].supply.food, 2,
        "raw vegetables convert 1:1 without a cooking improvement: no bonus"
    );
}

/* ------------------------------------------------ market take with cooking */

#[test]
fn c053_cooking_market_animals_pays_one_bonus_per_pair() {
    fn setup(with_c053: bool) -> (Game, usize) {
        let mut game = carded_game();
        let owner = game.public.active_player;
        if with_c053 {
            give_played_card(&mut game, owner, "C053");
        }
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        let p = &mut game.public.players[owner];
        p.supply.food = 0;
        p.farm[12].stable = true;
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
        game.public.players[owner].supply.food, 5,
        "2 cooked sheep: fireplace 2 x 2 + C053 pair bonus 1"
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
        "without C053 only the fireplace yield"
    );
}

/* ------------------------------------------------------------ bread baking */

/// Contract C053-bake-plus-cook: grain baked on a cooking improvement counts
/// as goods converted to food (2 grain on the fireplace grants the pair
/// bonus); grain baked on an oven does not, because the printed card
/// requires a cooking (pot-icon) improvement.
#[test]
fn c053_baking_on_a_cooking_improvement_counts_grain_conversions() {
    fn setup(with_c053: bool, improvement: Improvement, grain: u32) -> (Game, usize) {
        let mut game = carded_game();
        let owner = game.public.active_player;
        if with_c053 {
            give_played_card(&mut game, owner, "C053");
        }
        give_improvement(&mut game, owner, improvement);
        let p = &mut game.public.players[owner];
        p.supply.food = 0;
        p.supply.grain = grain;
        reveal(&mut game, RoundCard::GrainUtilization);
        (game, owner)
    }

    fn bake(game: &mut Game, owner: usize, improvement: Improvement, grain: u32) {
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::SowDetailed {
                plantings: vec![],
                baking: vec![BakeAllocation { improvement, grain }],
            },
        })
        .unwrap();
    }

    // 2 grain on the fireplace: 2 x 2 food + 1 pair bonus.
    let (mut game, owner) = setup(true, Improvement::Fireplace2, 2);
    bake(&mut game, owner, Improvement::Fireplace2, 2);
    assert_eq!(
        game.public.players[owner].supply.food, 5,
        "baking 2 grain on the fireplace converts 2 goods at once"
    );
    game.validate().unwrap();

    // 1 grain on the fireplace: a 1-good batch, no bonus.
    let (mut game, owner) = setup(true, Improvement::Fireplace2, 1);
    bake(&mut game, owner, Improvement::Fireplace2, 1);
    assert_eq!(
        game.public.players[owner].supply.food, 2,
        "a single baked grain grants no pair bonus"
    );

    // 2 grain on the stone oven: an oven is not a cooking improvement.
    let (mut game, owner) = setup(true, Improvement::StoneOven, 2);
    bake(&mut game, owner, Improvement::StoneOven, 2);
    assert_eq!(
        game.public.players[owner].supply.food, 8,
        "oven baking (2 x 4) never triggers the cooking-improvement card"
    );

    // Without C053 the fireplace bake yields the plain rate only.
    let (mut control, owner) = setup(false, Improvement::Fireplace2, 2);
    bake(&mut control, owner, Improvement::Fireplace2, 2);
    assert_eq!(
        control.public.players[owner].supply.food, 4,
        "no C053, no extra food"
    );
}

/* -------------------------------------------------------- harvest feeding */

fn feeding_setup(with_c053: bool) -> (Game, usize) {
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
    if with_c053 {
        give_played_card(&mut game, owner, "C053");
    }
    give_improvement(&mut game, owner, Improvement::Fireplace2);
    let p = &mut game.public.players[owner];
    p.supply.food = 0;
    p.supply.grain = 0;
    p.supply.vegetable = 0;
    assert!(game.will_harvest_after_work());
    (game, owner)
}

/// Round-4 harvest: the family owes 4 food. Slaughtering 2 sheep through the
/// fireplace creates 4 food, and the C053 pair bonus joins the feeding
/// yield, leaving 1 food in supply.
#[test]
fn c053_feeding_slaughter_batch_yields_one_extra_food() {
    let (mut game, owner) = feeding_setup(true);
    add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    let p = &game.public.players[owner];
    assert_eq!(p.supply.food, 1, "4 created food + 1 pair bonus - 4 owed meals");
    assert_eq!(p.begging, 0);
    assert_eq!(p.animal_count(Animal::Sheep), 0);
    game.validate().unwrap();

    let (mut control, owner) = feeding_setup(false);
    add_pasture(&mut control, owner, 0, &[2, 3], Some(Animal::Sheep), 2);
    control
        .apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
    let p = &control.public.players[owner];
    assert_eq!(
        p.supply.food, 0,
        "without C053 the 4 created food exactly covers the meals"
    );
    assert_eq!(p.begging, 0);
}

/// Feeding conversions form one batch across sources: 1 fireplace vegetable
/// plus 1 slaughtered sheep convert 2 goods at the same time.
#[test]
fn c053_feeding_vegetables_and_animals_form_one_batch() {
    let (mut game, owner) = feeding_setup(true);
    game.public.players[owner].supply.vegetable = 1;
    add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 1);
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    let p = &game.public.players[owner];
    assert_eq!(
        p.supply.food, 1,
        "vegetable 2 + sheep 2 cover the meals, the pair bonus stays in supply"
    );
    assert_eq!(p.begging, 0);
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.animal_count(Animal::Sheep), 0);
    game.validate().unwrap();
}

/// Two fireplace vegetables in the feeding phase likewise form one batch.
#[test]
fn c053_feeding_two_vegetables_form_one_batch() {
    let (mut game, owner) = feeding_setup(true);
    game.public.players[owner].supply.vegetable = 2;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    let p = &game.public.players[owner];
    assert_eq!(p.supply.food, 1, "2 x 2 created food + 1 pair bonus - 4 owed");
    assert_eq!(p.begging, 0);
    game.validate().unwrap();
}

/* ------------------------------------------------ animal play cost cook */

/// Cooking a single animal to pay a play cost (D082 狩りの記念品: cook 1 wild
/// boar) is a 1-good batch: C053 grants nothing, unlike the per-animal D056.
#[test]
fn c053_cooking_one_animal_for_a_play_cost_grants_no_pair_bonus() {
    let set = CardSet {
        definitions: verified_band_d_cards(),
    };
    let mut hand = vec!["D082".to_string()];
    let mut owner = Player::new(0, 0);
    owner.played_cards.push("C053".into());
    owner.improvements.push(Improvement::Fireplace2);
    owner.pastures.push(Pasture {
        id: 0,
        cells: vec![1],
        animal: Some(Animal::Boar),
        quantity: 1,
    });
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
        owner.supply.food, 2,
        "fireplace cooks the boar into 2 food; a 1-good batch grants no C053 bonus"
    );
}

/* ------------------------------------------------------------- negatives */

#[test]
fn c053_discarding_animals_without_cooking_grants_nothing() {
    let mut game = carded_game();
    let owner = game.public.active_player;
    give_played_card(&mut game, owner, "C053");
    game.public.players[owner].supply.food = 0;
    add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);
    game.apply_free(
        owner,
        FreeAction::DiscardAnimal {
            animal: Animal::Sheep,
            source: AnimalLocation::Pasture(0),
            quantity: 2,
        },
    )
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food, 0,
        "discarding animals is not a cooking conversion"
    );
    game.validate().unwrap();
}

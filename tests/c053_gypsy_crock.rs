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

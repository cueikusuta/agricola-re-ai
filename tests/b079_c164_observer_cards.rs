//! B079 荷揚げかご / C164 黒羊飼い (Issue #2252): cards that watch every
//! seat's worker placement. Scenarios are rebuilt from the closed PR #812
//! and driven through `Game::apply`, so the pre-placement pile snapshot and
//! the cross-seat scan are both exercised.

use agricola_re_ai::cards::{
    card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundCard, Space, Tile};

const OWNER: usize = 0;

/// A four-player game where seat 0 already has `card` in play and the listed
/// round cards are face up.
fn game_with(card: &str, round_cards: &[RoundCard]) -> Game {
    let cards = card_set_for_game(4, true);
    let mut hands = vec![Vec::new(); 4];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut options = cards
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B079" && c.id != "C164");
        for hand in &mut hands {
            hand.extend(options.by_ref().take(7).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2252,
            ..Config::default()
        },
        cards,
        hands,
        OWNER,
    )
    .unwrap();
    // Rebuild the reveal order; all 14 round cards must stay accounted for.
    let mut deck: Vec<RoundCard> = game.hidden_round_deck.clone();
    deck.append(&mut game.public.revealed);
    for card in round_cards {
        deck.retain(|c| c != card);
        game.public.revealed.push(*card);
    }
    game.hidden_round_deck = deck;
    game.public.round = game.public.revealed.len() as u8;
    // A card lives in exactly one zone: take it out of the undealt pile.
    game.cards.undealt.retain(|id| id != card);
    game.public.players[OWNER].played_cards.push(card.into());
    game
}

fn work(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

/// Take a whole animal market pile: one animal as the pet, the rest released.
fn take_animals(game: &mut Game, space: Space, animal: Animal, pile: u32) {
    game.public.animal_accumulations.insert(space, pile);
    game.apply(Action {
        space,
        detail: Detail::Animals(AnimalPlan {
            animal,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: pile - 1,
            to_cards: vec![],
        }),
    })
    .unwrap();
}

fn quarry_game(pile: u32) -> Game {
    let mut game = game_with(
        "B079",
        &[RoundCard::WesternQuarry, RoundCard::EasternQuarry],
    );
    game.public.accumulations.insert(Space::WesternQuarry, pile);
    game.public.accumulations.insert(Space::EasternQuarry, pile);
    game
}

fn stone(game: &Game, player: usize) -> u32 {
    game.public.players[player].supply.get(Good::Stone)
}

#[test]
fn b079_and_c164_definitions_match_the_specs() {
    let set = card_set_for_game(4, true);

    let b079 = set.definition("B079").expect("B079 defined");
    assert_eq!(b079.kind, CardKind::MinorImprovement);
    assert_eq!(b079.cost, vec![(Good::Reed, 1)]);
    assert_eq!(b079.points, 0);
    assert_eq!(b079.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        b079.effects,
        vec![CardEffect::AfterAnyWorkerQuarryGain {
            min_taken: 3,
            good: Good::Stone,
            amount: 1,
        }]
    );

    let c164 = set.definition("C164").expect("C164 defined");
    assert_eq!(c164.kind, CardKind::Occupation);
    assert!(c164.cost.is_empty());
    assert_eq!(c164.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        c164.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterAnyWorkerPigMarketGainAnimal {
                animal: Animal::Sheep,
                amount: 1,
            },
        ]
    );
}

#[test]
fn b079_triggers_when_any_player_takes_3_stone() {
    let mut game = quarry_game(3);
    work(&mut game, Space::DayLaborer);
    work(&mut game, Space::WesternQuarry); // seat 1
    assert_eq!(stone(&game, OWNER), 1);
    assert_eq!(stone(&game, 1), 3);
}

#[test]
fn b079_silent_when_taken_stone_is_2() {
    let mut game = quarry_game(2);
    work(&mut game, Space::WesternQuarry); // the owner
    work(&mut game, Space::EasternQuarry); // seat 1
    assert_eq!(stone(&game, OWNER), 2, "only the pile the owner took");
    assert_eq!(stone(&game, 1), 2);
}

#[test]
fn b079_gain_comes_from_common_stock_not_supply() {
    let mut game = quarry_game(4);
    game.public.players[2].supply.set(Good::Stone, 5);
    work(&mut game, Space::DayLaborer);
    work(&mut game, Space::WesternQuarry); // seat 1
    assert_eq!(stone(&game, OWNER), 1);
    // Nobody pays for the reward: the actor keeps the whole pile and a
    // bystander's supply is untouched.
    assert_eq!(stone(&game, 1), 4);
    assert_eq!(stone(&game, 2), 5);
    assert_eq!(stone(&game, 3), 0);
}

#[test]
fn b079_fires_exactly_once_per_qualifying_use_including_own() {
    let mut game = quarry_game(3);
    work(&mut game, Space::WesternQuarry); // the owner: 3 taken + 1 reward
    assert_eq!(stone(&game, OWNER), 4);
    work(&mut game, Space::EasternQuarry); // seat 1: one more reward
    assert_eq!(stone(&game, OWNER), 5);
    assert_eq!(stone(&game, 1), 3);
}

#[test]
fn c164_triggers_on_opponents_pig_market_use() {
    let mut game = game_with("C164", &[RoundCard::PigMarket]);
    work(&mut game, Space::DayLaborer);
    take_animals(&mut game, Space::PigMarket, Animal::Boar, 2); // seat 1
    let owner = &game.public.players[OWNER];
    assert_eq!(owner.animal_count(Animal::Sheep), 1);
    assert_eq!(owner.sheep_gained_excluding_breeding, 1);
    assert_eq!(game.public.players[1].animal_count(Animal::Sheep), 0);
}

#[test]
fn c164_fires_exactly_once_on_the_owners_own_use() {
    let mut game = game_with("C164", &[RoundCard::PigMarket]);
    // The boar takes the pet slot, so give the sheep an unfenced stable.
    // Two stables leave room to observe an accidental second grant.
    let mut stables = 0;
    for cell in &mut game.public.players[OWNER].farm {
        if stables < 2 && matches!(cell.tile, Tile::Empty) {
            cell.stable = true;
            stables += 1;
        }
    }
    take_animals(&mut game, Space::PigMarket, Animal::Boar, 1);
    let owner = &game.public.players[OWNER];
    assert_eq!(owner.animal_count(Animal::Boar), 1);
    assert_eq!(owner.animal_count(Animal::Sheep), 1);
    assert_eq!(owner.sheep_gained_excluding_breeding, 1);
}

#[test]
fn c164_no_trigger_on_wood_space() {
    let mut game = game_with("C164", &[RoundCard::PigMarket]);
    work(&mut game, Space::DayLaborer);
    work(&mut game, Space::Forest); // seat 1
    assert_eq!(
        game.public.players[OWNER].sheep_gained_excluding_breeding,
        0
    );
    assert_eq!(game.public.players[OWNER].animal_count(Animal::Sheep), 0);
}

#[test]
fn c164_no_trigger_on_sheep_market() {
    let mut game = game_with("C164", &[RoundCard::SheepMarket]);
    work(&mut game, Space::DayLaborer);
    take_animals(&mut game, Space::SheepMarket, Animal::Sheep, 1); // seat 1
    assert_eq!(
        game.public.players[OWNER].sheep_gained_excluding_breeding,
        0
    );
    assert_eq!(game.public.players[OWNER].animal_count(Animal::Sheep), 0);
}

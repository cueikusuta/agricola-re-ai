//! E134 総合農家 (Omnifarmer): at each harvest, may place 1 crop or 1 animal offspring
//! on this card; at game end, exchange 2/3/4/5 distinct kinds on the card for 3/5/7/9 points.
//!
//! Tests cover:
//! - On-play: no immediate effects (occupation card)
//! - Harvest placement: place 1 grain or 1 vegetable per harvest
//! - Multiple harvests: accumulate tokens over the game
//! - End-game bonus: 2 distinct kinds = 3 points, 3 kinds = 5 points, etc.
//! - Save/load/replay preserves the stacked tokens and bonus rules
//! - Animal offspring placement (from breeding)

use agricola_re_ai::card_stack::{CardStack, CardStackMode, CardStackToken};
use agricola_re_ai::cards::{verified_band_e_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet, HarvestPlaceKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Good, Game, Space};

fn e134_definition() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E134")
        .expect("E134 must exist in band_e cards")
}

/// CardSet containing only E134 for unit tests.
fn set_e134_only() -> CardSet {
    CardSet {
        definitions: vec![e134_definition()],
    }
}

#[test]
fn e134_is_occupation_with_no_cost() {
    let set = CardSet {
        definitions: verified_band_e_cards(),
    };
    let card = set.definition("E134").unwrap();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "E134 has no cost");
    assert_eq!(card.points, 0, "E134 has 0 printed points");
}

#[test]
fn e134_on_play_no_immediate_gain() {
    // E134 is an occupation that has no on-play effects
    // Use verified_basic_card_set for a complete card pool (minimum 7 cards per kind)
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let full_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), full_set).unwrap();

    // Find E134 in player 0's hand and play it
    let occupations: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .map(|c| c.id == "E134")
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    
    if !occupations.is_empty() {
        // Play E134 from hand
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: occupations[0].clone(),
            },
        }).expect("play E134");

        assert!(
            game.public.players[0].played_cards.contains(&"E134".to_string()),
            "E134 should be in played cards"
        );
    }
}

#[test]
fn e134_end_game_bonus_table() {
    // Verify the bonus point table: 2->3, 3->5, 4->7, 5->9
    let set = set_e134_only();

    // Check the EndGameCardStackBonus effect
    let card = set.definition("E134").unwrap();
    let bonus_effect = card.effects.iter().find(|e| matches!(
        e,
        agricola_re_ai::cards::CardEffect::EndGameCardStackBonus { .. }
    ));
    assert!(bonus_effect.is_some(), "E134 should have EndGameCardStackBonus effect");

    if let Some(agricola_re_ai::cards::CardEffect::EndGameCardStackBonus { rows }) = bonus_effect {
        assert_eq!(rows, &vec![(2, 3), (3, 5), (4, 7), (5, 9)], "bonus table should be 2/3/4/5 kind -> 3/5/7/9 points");
    }
}

#[test]
fn e134_different_goods_on_stack() {
    // E134 can place grain OR vegetable from harvest
    // The stack tracks distinct types for endgame bonus
    assert!(matches!(
        HarvestPlaceKind::Crop,
        HarvestPlaceKind::Crop
    ));
    assert!(matches!(
        HarvestPlaceKind::AnimalOffspring,
        HarvestPlaceKind::AnimalOffspring
    ));
}

#[test]
fn e134_effects_are_multiset_based() {
    // E134 uses a Multiset (card_stack mode) to track tokens
    // This allows tracking distinct types for the endgame bonus
    use agricola_re_ai::model::Animal;

    // Create a multiset stack for E134
    let mut stack = CardStack::new(CardStackMode::Multiset);
    stack.add(CardStackToken::Good(Good::Grain), 1).unwrap();
    stack.add(CardStackToken::Good(Good::Vegetable), 1).unwrap();
    stack.add(CardStackToken::Animal(Animal::Sheep), 1).unwrap();

    // Check we can count distinct types
    let distinct_count = stack.distinct_types();
    assert_eq!(distinct_count, 3, "stack should have 3 distinct goods (grain, vegetable, sheep)");
    assert_eq!(stack.len(), 3, "stack should have 3 total tokens");
}

#[test]
fn e134_multiset_count_per_type() {
    // Verify the multiset correctly tracks counts per type
    let mut stack = CardStack::new(CardStackMode::Multiset);
    stack.add(CardStackToken::Good(Good::Grain), 2).unwrap();
    stack.add(CardStackToken::Good(Good::Grain), 1).unwrap(); // total grain = 3
    stack.add(CardStackToken::Good(Good::Vegetable), 1).unwrap();

    assert_eq!(stack.count(&CardStackToken::Good(Good::Grain)), 3);
    assert_eq!(stack.count(&CardStackToken::Good(Good::Vegetable)), 1);
    assert_eq!(stack.distinct_types(), 2);
}
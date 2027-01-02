//! Tests for ch06 第1章 round-start gain cards and A152 (A090/A151/A152/B097/B106/B135/C064).
//!
//! These tests verify:
//! - Registry/construction path reachability (Step 1)
//! - Handler integration path for all 7 cards (Step 2)
//! - Full game integration with round-start triggers (Step 3)
//! - Effect application behaviour (Step 4): B106 applies for real; the
//!   optional round-start effects stay dormant (no pending decision, no
//!   state change, no bricked round boundary)

use agricola_re_ai::card_events::PhaseTriggerData;
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::cards::{
    verified_round_start_cards, CardDefinition, CardEffect, CardKind, CardRequirement,
};
use agricola_re_ai::model::{Config, Game, Good, House, Space};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

/// Build a CardSet containing exactly the 7 ch06 cards for targeted testing.
fn ch06_round_start_card_set() -> Vec<CardDefinition> {
    verified_round_start_cards()
}

/// Check if a card definition is eligible for the given player count (no MinimumPlayers > players).
fn card_eligible_for_players(card: &CardDefinition, players: usize) -> bool {
    for effect in &card.effects {
        if let CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(min),
        } = effect
        {
            if *min > 0 && *min as usize > players {
                return false;
            }
        }
    }
    true
}

#[test]
fn round_start_cards_construct_and_are_eligible() {
    let cards = ch06_round_start_card_set();
    assert_eq!(cards.len(), 7, "Expected exactly 7 ch06 cards");

    // Verify all cards have the expected IDs
    let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["A090", "A151", "A152", "B097", "B106", "B135", "C064"]
    );

    // Check eligibility for different player counts
    for players in [2, 3, 4] {
        let eligible: Vec<&str> = cards
            .iter()
            .filter(|c| card_eligible_for_players(c, players))
            .map(|c| c.id.as_str())
            .collect();

        match players {
            2 => {
                // A151, A152 require 4 players; B135 requires 3+ players
                assert_eq!(eligible, vec!["A090", "B097", "B106", "C064"]);
            }
            3 => {
                // A151, A152 require 4 players
                assert_eq!(eligible, vec!["A090", "B097", "B106", "B135", "C064"]);
            }
            4 => {
                // All 7 cards eligible
                assert_eq!(
                    eligible,
                    vec!["A090", "A151", "A152", "B097", "B106", "B135", "C064"]
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn round_start_cards_in_default_registry() {
    let registry = build_default_registry().expect("registry build failed");

    // All 7 cards should be present in the default registry
    for id in ["A090", "A151", "A152", "B097", "B106", "B135", "C064"] {
        let found = registry.iter().any(|c| c.external_id == id);
        assert!(found, "Card {id} not found in default registry");
    }
}

#[test]
fn chapter_cards_use_their_actual_phase_vocabulary() {
    let cards = ch06_round_start_card_set();

    for card in &cards {
        for effect in &card.effects {
            if card.id == "A152" {
                assert!(matches!(
                    effect,
                    CardEffect::Prerequisite { .. }
                        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
                ));
                continue;
            }
            if card.id == "A151" {
                // A151 combines the round-start copy of the unused round
                // space with the returning-home phase copy vocabulary.
                assert!(matches!(
                    effect,
                    CardEffect::Prerequisite { .. }
                        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | CardEffect::ReturningHomeCopyEffect { .. }
                ));
                continue;
            }
            // Each card should have at least one StartRound* effect variant
            let is_start_round = matches!(
                effect,
                CardEffect::StartRoundPlowFieldIfHouse { .. }
                    | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                    | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                    | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                    | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                    | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. }
                    | CardEffect::StartRoundCollectOwnRoundSpace
            );
            assert!(
                is_start_round || matches!(effect, CardEffect::Prerequisite { .. }),
                "Card {} has non-StartRound effect: {:?}",
                card.id,
                effect
            );
        }
    }
}

#[test]
fn a090_plow_driver_handler_integration() {
    // Test A090: Stone house -> optional pay 1 food to plow 1 field
    let cards = ch06_round_start_card_set();
    let a090 = cards.iter().find(|c| c.id == "A090").unwrap();

    let effect = &a090.effects[0];
    assert!(matches!(
        effect,
        CardEffect::StartRoundPlowFieldIfHouse {
            house: House::Stone,
            food_cost: 1,
            fields: 1,
        }
    ));
}

#[test]
fn a151_minstrel_handler_integration() {
    // Test A151: Rounds 1-4, if round space unused, copy effect (4 players only)
    let cards = ch06_round_start_card_set();
    let a151 = cards.iter().find(|c| c.id == "A151").unwrap();

    assert_eq!(a151.effects.len(), 3); // Prerequisite + StartRoundCopyUnusedRoundSpace + ReturningHomeCopyEffect
    assert!(matches!(
        &a151.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        }
    ));
    assert!(matches!(
        &a151.effects[1],
        CardEffect::StartRoundCopyUnusedRoundSpace { max_round: 4 }
    ));
    assert!(matches!(
        &a151.effects[2],
        CardEffect::ReturningHomeCopyEffect { max_round: 4 }
    ));
}

#[test]
fn a152_night_school_student_handler_integration() {
    // A152: when neither Lessons space was used, optional occupation for 1 food at return.
    let cards = ch06_round_start_card_set();
    let a152 = cards.iter().find(|c| c.id == "A152").unwrap();

    assert_eq!(a152.effects.len(), 2); // Prerequisite + Returning Home offer
    assert!(matches!(
        &a152.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        }
    ));
    assert!(matches!(
        &a152.effects[1],
        CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { food_cost: 1 }
    ));
}

#[test]
fn b097_scholar_handler_integration() {
    // Test B097: Stone house -> optional pay 1 food for occupation OR pay cost for minor (all players)
    let cards = ch06_round_start_card_set();
    let b097 = cards.iter().find(|c| c.id == "B097").unwrap();

    let effect = &b097.effects[0];
    assert!(matches!(
        effect,
        CardEffect::StartRoundPlayCardIfStoneHouse {
            occupation_food_cost: 1
        }
    ));
}

#[test]
fn b106_moral_crusader_handler_integration() {
    // Test B106: If goods on round spaces, gain 1 food (all players)
    let cards = ch06_round_start_card_set();
    let b106 = cards.iter().find(|c| c.id == "B106").unwrap();

    let effect = &b106.effects[0];
    assert!(matches!(
        effect,
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces {
            good: Good::Food,
            amount: 1
        }
    ));
}

#[test]
fn b135_nutrition_expert_handler_integration() {
    // Test B135: Optional exchange 1 animal + 1 grain + 1 veg for 5 food + 2 points (3+ players)
    let cards = ch06_round_start_card_set();
    let b135 = cards.iter().find(|c| c.id == "B135").unwrap();

    assert_eq!(b135.effects.len(), 2); // Prerequisite + StartRoundExchangeForFoodAndPoints
    assert!(matches!(
        &b135.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3)
        }
    ));
    assert!(matches!(
        &b135.effects[1],
        CardEffect::StartRoundExchangeForFoodAndPoints {
            give_animal: true,
            give_grain: 1,
            give_vegetable: 1,
            receive_food: 5,
            receive_points: 2,
        }
    ));
}

#[test]
fn c064_corn_schnapps_distillery_handler_integration() {
    // Test C064: Cost 1 wood + 2 clay, 1 point. Optional pay 1 grain to place 1 food on next 4 round spaces (all players)
    let cards = ch06_round_start_card_set();
    let c064 = cards.iter().find(|c| c.id == "C064").unwrap();

    assert_eq!(c064.kind, CardKind::MinorImprovement);
    assert_eq!(c064.points, 1);
    assert_eq!(c064.cost, vec![(Good::Wood, 1), (Good::Clay, 2)]);

    let effect = &c064.effects[0];
    assert!(matches!(
        effect,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
            grain_cost: 1,
            food_per_space: 1,
            num_spaces: 4,
        }
    ));
}

#[test]
fn round_start_live_pool_keeps_b106_and_excludes_dormant_cards() {
    let registry = build_default_registry().expect("registry build failed");
    for players in 2..=4 {
        let pool = CardPool::new(&registry, players);
        let cards = card_set_from_pool(&registry, &pool);
        assert!(
            cards.definition("B097").is_some(),
            "B097 offer wired in Issue #2742"
        );
        assert!(cards.definition("B106").is_some());
        assert_eq!(cards.definition("A152").is_some(), players == 4);
        for id in ["A090", "A151", "B135", "C064"] {
            assert!(registry.get_by_external(id).is_some());
            assert!(cards.definition(id).is_none());
        }
    }
}

#[test]
fn round_start_trigger_data_structure() {
    // Verify PhaseTriggerData has the fields needed for round-start handlers
    let trigger_data = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: agricola_re_ai::registry::EventKind::RoundStart,
        event_kind: agricola_re_ai::registry::EventKind::RoundStart,
        revealed_round_cards: vec![],
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };

    // These fields are used by the handlers:
    // - revealed_round_cards: used by A151 (Minstrel)
    // - accumulations: used by B106 (Moral Crusader) - passed separately in dispatch_start_round
    assert!(trigger_data.revealed_round_cards.is_empty());
    assert!(trigger_data.used_spaces.is_empty());
    assert_eq!(
        trigger_data.site,
        agricola_re_ai::registry::EventKind::RoundStart
    );
}

/// Build a 2-player game with the registry card set (round 1 is opened during
/// construction, so the first `start_round` below advances to round 2).
fn ch06_game_2p(seed: u64) -> Game {
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, card_set_for_game(2, true)).expect("ch06 game setup")
}

/// B106 清廉潔白な人: gains 1 food when goods sit on a round action space.
/// The engine's `accumulations` map also covers the base action spaces
/// (Forest, ClayPit, ...); those are NOT round spaces, so base-space goods
/// must not satisfy the condition. Goods on a revealed round card's space
/// must trigger the gain, for the owner only, at every round start.
#[test]
fn b106_applies_food_gain_from_round_space_goods_only() {
    let mut game = ch06_game_2p(42);
    game.public.players[0].played_cards.push("B106".to_string());

    // Round 2: revealed round spaces (SheepMarket with seed 42) carry no
    // goods even though the base spaces do — B106 must not fire.
    let food_before = game.public.players[0].supply.food;
    let other_food_before = game.public.players[1].supply.food;
    game.start_round().expect("advance to round 2");
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "base action space goods must not trigger B106"
    );

    // Round 3: goods placed on a revealed round space trigger the gain.
    let round_space = Space::from(game.public.revealed[0]);
    game.public.accumulations.insert(round_space, 1);
    game.start_round().expect("advance to round 3");
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "goods on a round action space must grant B106's 1 food"
    );
    assert_eq!(
        game.public.players[1].supply.food, other_food_before,
        "players without B106 must not gain food"
    );

    // The goods persist, so the gain repeats at the next round start.
    game.start_round().expect("advance to round 4");
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
    assert!(game.pending.is_none(), "B106 applies inline, no pause");
}

/// The remaining dormant optional round-start card B135 (A090 is now wired
/// through the D091-shaped round-space offer; B097 was wired in Issue #2742)
/// needs a player-decision channel (which animal to give) that the round-start
/// dispatcher cannot represent: `GameState::start_round` discards the
/// dispatch Transition, so a pause created there has no resolution window
/// and the next round boundary would hard-error on a carried pending (the
/// PR #385 finding (c) brick pattern). It must stay dormant: no pending,
/// no resource change, and the next round opens fine.
#[test]
fn optional_round_start_effects_stay_dormant_no_pending_brick() {
    let mut game = ch06_game_2p(42);
    // The dormant handler is tested with an explicit definition, not a live
    // deal or a weakened eligibility rule.
    let defs = verified_round_start_cards();
    let mut set = game.card_set.card_set().clone();
    set.definitions
        .extend(defs.into_iter().filter(|card| card.id.as_str() == "B135"));
    game.replace_card_set(set);
    game.public.players[0].played_cards.push("B135".to_string());
    // Afford every condition so only the (missing) decision channel stands
    // between the effect and its application.
    game.public.players[0].house = House::Stone;
    game.public.players[0].supply.food = 10;
    game.public.players[0].supply.grain = 5;
    game.public.players[0].supply.vegetable = 5;

    for round in 2..=4 {
        let supply_before = game.public.players[0].supply.clone();
        game.start_round()
            .unwrap_or_else(|e| panic!("advance to round {round} must succeed: {e}"));
        assert!(
            game.pending.is_none(),
            "round {round}: optional round-start effects must not create a pending decision"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            supply_before.get(Good::Food),
            "round {round}: dormant effects must not spend or grant food"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain),
            supply_before.get(Good::Grain),
            "round {round}: dormant effects must not spend grain"
        );
    }
}

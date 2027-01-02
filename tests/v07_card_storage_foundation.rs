//! Verification contract for `docs/vocab-design/card-storage-and-stacks.md` (V07):
//! - §4.2: `CardStorageState` typed storage + `PublicState::card_storage` + pruning
//! - §4.3: LIFO stack (`bottom_to_top`, `peek_top`, `pop_top`, atomic payment rollback)
//! - §4.4: Irretrievable bank (owner supply enforcement, discard-only), repeatable
//!   threshold flush (`D158` 3 -> 0 -> 3 -> 0), one-shot empty trigger (`B021`)
//! - §4.5: Strict exclusion from `Player::supply` and standard end-game crop/farm scoring
//! - §4.6: `LOG_VERSION=5` `state_hash` preservation, `integrity_hash` tamper detection,
//!   and `Game::validate` enforcement
//! - §6 P0: F4 (`D158` multi-cycle flush) and F9 (`E056` 3p/4p `LastInTurnOrder`) regressions

use agricola_re_ai::card_events::{
    dispatch_after_worker_with_accumulations, dispatch_work_phase_start_with_accumulations,
};
use agricola_re_ai::card_storage::{CardStorageItem, CardStorageState, CardTokenKind, FlushMode};
use agricola_re_ai::cards::{card_set_for_game, CardState};
use agricola_re_ai::model::{Animal, Config, Game, Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn bag_restock_owner_deposit_and_scoring_exclusion() {
    let mut player = Player::new(0, 0);
    let mut storage = CardStorageState::default();

    // D156 pattern: place 3 grain + 3 food from general supply onto card.
    storage.add_bag(Good::Grain, 3).unwrap();
    storage.add_bag(Good::Food, 3).unwrap();
    assert_eq!(storage.bag_count(Good::Grain), 3);
    assert_eq!(storage.bag_count(Good::Food), 3);

    // §4.5 exclusion: card grain/food is NOT in Player::supply and NOT counted in grain score.
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.food, 0);
    let scored = agricola_re_ai::score::score(&player);
    assert_eq!(scored.categories["grain"], -1);

    // B055 pattern: restock up to 4 food adds 1.
    assert_eq!(storage.restock_bag(Good::Food, 4), 1);
    assert_eq!(storage.restock_bag(Good::Food, 4), 0);
    assert_eq!(storage.bag_count(Good::Food), 4);

    // Take 2 grain to owner supply -> supply gains 2, bag drops to 1.
    assert_eq!(storage.take_bag_to_owner(&mut player, Good::Grain, 2), 2);
    assert_eq!(player.supply.grain, 2);
    assert_eq!(storage.bag_count(Good::Grain), 1);

    // Deposit from owner fails closed when owner lacks resource.
    assert!(storage
        .add_bag_from_owner(&mut player, Good::Wood, 1)
        .is_err());
    assert_eq!(storage.bag_count(Good::Wood), 0);
}

#[test]
fn lifo_stack_order_peek_pop_and_atomic_payment_rollback() {
    let mut storage = CardStorageState::default();
    // E123 bottom-to-top: [stone, clay, stone, reed, wood, clay] -> top is clay.
    storage.init_stack_bottom_to_top([
        CardStorageItem::Good(Good::Stone),
        CardStorageItem::Good(Good::Clay),
        CardStorageItem::Good(Good::Stone),
        CardStorageItem::Good(Good::Reed),
        CardStorageItem::Good(Good::Wood),
        CardStorageItem::Good(Good::Clay),
    ]);
    assert_eq!(storage.peek_top(), Some(CardStorageItem::Good(Good::Clay)));
    assert!(storage.top_matches(CardStorageItem::Good(Good::Clay)));
    assert!(!storage.top_matches(CardStorageItem::Good(Good::Wood)));

    // Atomic rollback: cost requires 2 clay + 1 wood + 2 reed, owner has 0 reed.
    // Even though top 3 stack items match (clay, wood, reed), shortage of 1 reed
    // must leave BOTH stack and owner.supply completely unchanged (§4.3).
    let mut owner = Player::new(0, 0);
    owner.supply.clay = 1;
    let stack_before = storage.stack.clone();
    let supply_before = owner.supply.clone();
    let cost = BTreeMap::from([(Good::Clay, 2), (Good::Wood, 1), (Good::Reed, 2)]);
    assert!(storage
        .apply_stack_payment_with_supply(&mut owner, &cost, usize::MAX)
        .is_err());
    assert_eq!(storage.stack, stack_before);
    assert_eq!(owner.supply, supply_before);

    // With 1 reed in supply, payment succeeds: pops clay, wood, reed from stack
    // and pays remaining 1 clay + 1 reed from owner.supply.
    owner.supply.reed = 1;
    let popped = storage
        .apply_stack_payment_with_supply(&mut owner, &cost, usize::MAX)
        .unwrap();
    assert_eq!(popped, vec![Good::Clay, Good::Wood, Good::Reed]);
    assert_eq!(owner.supply.clay, 0);
    assert_eq!(owner.supply.reed, 0);
    assert_eq!(storage.peek_top(), Some(CardStorageItem::Good(Good::Stone)));
    assert_eq!(storage.stack.len(), 3);

    // Single-pop cap (U1 option b: max_pops = 1).
    let stone_cost = BTreeMap::from([(Good::Stone, 2)]);
    owner.supply.stone = 1;
    let popped_one = storage
        .apply_stack_payment_with_supply(&mut owner, &stone_cost, 1)
        .unwrap();
    assert_eq!(popped_one, vec![Good::Stone]);
    assert_eq!(owner.supply.stone, 0);
    assert_eq!(storage.stack.len(), 2);
}

#[test]
fn irretrievable_bank_enforces_owner_supply_and_discard_only() {
    let mut owner = Player::new(0, 0);
    let mut storage = CardStorageState::default();

    // F3 invariant: depositing from owner with 0 food must fail closed.
    assert!(storage
        .deposit_to_bank_from_owner(&mut owner, Good::Food, 1)
        .is_err());
    assert_eq!(storage.bank_count(Good::Food), 0);

    // With 6 food, deposit 6 food onto E027 bank -> owner supply drops to 0.
    owner.supply.food = 6;
    assert_eq!(
        storage
            .deposit_to_bank_from_owner(&mut owner, Good::Food, 6)
            .unwrap(),
        6
    );
    assert_eq!(owner.supply.food, 0);
    assert_eq!(storage.bank_count(Good::Food), 6);

    // Discard 6 food to general supply (E027 free major improvement) -> bank empties, owner gets 0 food.
    assert_eq!(storage.discard_from_bank(Good::Food, 6).unwrap(), 0);
    assert_eq!(owner.supply.food, 0);
    assert_eq!(storage.bank_count(Good::Food), 0);
    assert!(storage.discard_from_bank(Good::Food, 1).is_err());
}

#[test]
fn unique_set_pairs_tokens_and_personal_fence_reserve() {
    let mut owner = Player::new(0, 0);
    owner.supply.wood = 1;
    owner.supply.grain = 1;

    // D124 / E134 unique set.
    let mut storage = CardStorageState::default();
    storage
        .insert_unique_from_owner(&mut owner, Good::Wood)
        .unwrap();
    assert_eq!(owner.supply.wood, 0);
    // Duplicate good rejected even if owner has more wood.
    owner.supply.wood = 2;
    assert!(storage
        .insert_unique_from_owner(&mut owner, Good::Wood)
        .is_err());
    assert_eq!(owner.supply.wood, 2);
    // Mixed good + animal distinct count (E134).
    assert!(storage.insert_unique(CardStorageItem::Animal(Animal::Sheep)));
    assert!(!storage.insert_unique(CardStorageItem::Animal(Animal::Sheep)));
    assert_eq!(storage.distinct_type_count(), 2);

    // C146 pairs.
    storage.push_pair(Good::Wood, Good::Clay);
    storage.push_pair(Good::Reed, Good::Stone);
    assert_eq!(storage.pair_count(), 2);
    assert_eq!(storage.pop_pair(), Some((Good::Reed, Good::Stone)));
    assert_eq!(storage.pair_count(), 1);

    // E074 / F2 non-resource fence tokens drawn from remaining 15-fence reserve.
    owner.fences = BTreeSet::from([
        (0, 1),
        (0, 2),
        (1, 3),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 8),
        (8, 9),
        (9, 10),
        (10, 11),
    ]); // 12 built fences -> 3 remaining in personal reserve.
    let placed = storage.place_fences_from_personal_reserve(&owner, 0, 5);
    assert_eq!(placed, 3);
    assert_eq!(storage.token_count(CardTokenKind::Fence), 3);
    // Built board fences are untouched.
    assert_eq!(owner.fences.len(), 12);
    assert_eq!(storage.take_tokens(CardTokenKind::Fence, 2).unwrap(), 1);
    assert!(storage.take_tokens(CardTokenKind::Fence, 2).is_err());
}

#[test]
fn repeatable_threshold_flush_and_one_shot_empty_trigger() {
    let mut storage = CardStorageState::default();

    // D158 repeatable 3 -> 0 -> 3 -> 0 flush.
    for cycle in 1..=3 {
        storage.add_bag(Good::Food, 3).unwrap();
        let (flushes, removed) = storage.flush_bag_threshold(Good::Food, 3, FlushMode::All);
        assert_eq!(flushes, 1, "cycle {cycle} must flush");
        assert_eq!(removed, 3, "cycle {cycle} must remove 3 food");
        assert_eq!(storage.bag_count(Good::Food), 0);
    }

    // ExactThreshold mode fires multiple times when balance >= 2*threshold.
    storage.add_bag(Good::Food, 7).unwrap();
    let (flushes, removed) = storage.flush_bag_threshold(Good::Food, 3, FlushMode::ExactThreshold);
    assert_eq!(flushes, 2);
    assert_eq!(removed, 6);
    assert_eq!(storage.bag_count(Good::Food), 1);

    // B021 one-shot empty trigger latch (separated from resource map; F8).
    let before = storage.bag_count(Good::Food);
    let _ = storage.take_bag(Good::Food, 1);
    let after = storage.bag_count(Good::Food);
    assert!(storage.check_and_fire_empty_trigger(before, after));
    assert!(storage.empty_trigger_fired);
    // Does not prune while empty_trigger_fired is latched.
    assert!(!storage.is_empty_for_pruning());
    // Refilling and emptying again must NOT re-fire.
    storage.add_bag(Good::Food, 1).unwrap();
    let _ = storage.take_bag(Good::Food, 1);
    assert!(!storage.check_and_fire_empty_trigger(1, 0));
}

#[test]
fn v5_state_hash_preserved_and_integrity_hash_detects_card_storage_tampering() {
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .unwrap();
    let hash_before = game.state_hash();
    let integrity_before = game.integrity_hash();
    let saved = game.save_json().unwrap();
    assert!(
        !saved.contains("card_storage"),
        "empty card_storage must be omitted from save JSON"
    );

    // Move a real dealt card from seat 0's hand into played_cards so partition validation passes.
    let card_id = game.cards.hands[0].remove(0);
    game.public.players[0].played_cards.push(card_id.clone());
    let hash_after_play = game.state_hash();
    game.public
        .card_storage_mut(0, &card_id)
        .add_bag(Good::Grain, 3)
        .unwrap();
    assert_eq!(game.state_hash(), hash_after_play);
    assert_ne!(game.integrity_hash(), integrity_before);
    assert!(game.validate().is_ok());

    // Storage on an unplayed card fails validation.
    game.public
        .card_storage_mut(0, "UNPLAYED_CARD")
        .add_bag(Good::Food, 1)
        .unwrap();
    assert!(game.validate().is_err());

    // Clearing and pruning restores clean state.
    let _ = game
        .public
        .card_storage_mut(0, "UNPLAYED_CARD")
        .take_all_bag(Good::Food);
    game.public.prune_empty_card_storage(0, "UNPLAYED_CARD");
    assert!(game.public.card_storage(0, "UNPLAYED_CARD").is_none());
    assert!(game.validate().is_ok());
    let _ = hash_before;
}

#[test]
fn regression_f4_d158_flushes_on_second_and_third_cycles() {
    let card_set = card_set_for_game(4, true);
    let mut cards = CardState::deal(&card_set, 1, 4);
    let mut players: Vec<Player> = (0..4).map(|i| Player::new(i, 0)).collect();
    players[0].played_cards.push("D158".into());
    let mut card_accumulations = BTreeMap::new();
    let mut market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 100;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();

    // 6 worker placements in rounds 1..=6 -> two full cycles of 3 food -> 6 food gained.
    for r in 1..=6u8 {
        dispatch_after_worker_with_accumulations(
            &card_set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut card_accumulations,
            &mut market,
            &mut delayed_well,
            r,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut card_uses,
            &mut card_uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_food_schedule,
        )
        .unwrap();
    }
    assert_eq!(
        players[0].supply.food, 6,
        "D158 must flush on BOTH the 1st and 2nd 3-food thresholds (F4 fix)"
    );
}

#[test]
fn regression_f9_e056_last_in_turn_order_works_for_four_players() {
    let card_set = card_set_for_game(4, true);
    let mut cards = CardState::deal(&card_set, 1, 4);
    let mut players: Vec<Player> = (0..4).map(|i| Player::new(i, 0)).collect();
    // Seat 3 is last in turn order when start_player = 0 in a 4-player game.
    players[3].played_cards.push("E056".into());
    let mut card_accumulations = BTreeMap::new();
    card_accumulations
        .entry(3)
        .or_insert_with(BTreeMap::new)
        .entry("E056".to_owned())
        .or_insert_with(BTreeMap::new)
        .insert(Good::Food, 2);
    let mut market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let mut space_extra_goods = BTreeMap::new();
    let mut budget = 100;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;

    // E056's printed timing is the start of each work phase (spec trigger
    // `work_phase_start`), so the regression drives the WorkPhaseStart site
    // with the round's real start player.
    dispatch_work_phase_start_with_accumulations(
        &card_set,
        &mut players,
        &mut card_accumulations,
        &mut cards,
        &mut market,
        &mut delayed_well,
        2,
        0,
        &used,
        &mut accumulations,
        &mut space_extra_goods,
        &mut budget,
        &mut card_uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        players[3].supply.food, 1,
        "E056 must fire for seat 3 (last in 4-player turn order, F9 fix)"
    );
}

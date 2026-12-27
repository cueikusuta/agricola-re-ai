//! Tests for the card stacking mechanism (card_stacks field in PublicState).
//!
//! This test verifies that the new `card_stacks` field in `PublicState`
//! functions correctly: save/load round-trip, integrity_hash inclusion,
//! state_hash exclusion (v5 compatibility), and validation.

use agricola_re_ai::card_stack::{
    get_or_create_stack, CardStack, CardStackMode, CardStackRegistry, CardStackToken,
};
use agricola_re_ai::cards::verified_basic_card_set;
use agricola_re_ai::cards::CardKind;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::Animal;
use agricola_re_ai::model::{Config, Game, Good, PublicState, Space};
use agricola_re_ai::other_player_reactions::ReactionExecutionGuard;

/// The new `card_stacks` field must exist in `PublicState` and be
/// serializable with `serde(default)` for backward compatibility.
#[test]
fn card_stacks_field_exists_and_serializes() {
    let state = PublicState {
        round: 1,
        active_player: 0,
        start_player: 0,
        used: std::collections::BTreeSet::new(),
        used_by_player: vec![
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
        ],
        revealed: vec![],
        accumulations: std::collections::BTreeMap::new(),
        animal_accumulations: std::collections::BTreeMap::new(),
        space_occupants: std::collections::BTreeMap::new(),
        first_non_accum_space_used: None,
        space_occupant_owner: std::collections::BTreeMap::new(),
        c129_urgent_wish_first_worker: None,
        players: vec![],
        improvement_market: vec![],
        work_quota: vec![2, 2],
        workers_placed: vec![0, 0],
        consecutive_bonus_remaining: vec![],
        a094_followup_stage: vec![],
        additional_action_space_enabled: false,
        draft_variant_enabled: false,
        finished: false,
        well_food_schedule: std::collections::BTreeMap::new(),
        card_uses: std::collections::BTreeMap::new(),
        card_uses_game: std::collections::BTreeMap::new(),
        card_accumulations: std::collections::BTreeMap::new(),
        card_storage: std::collections::BTreeMap::new(),
        card_stacks: CardStackRegistry::new(),
        returning_home: Default::default(),
        space_extra_goods: std::collections::BTreeMap::new(),
        round_placement_history: Default::default(),
        space_occupancy_ledger: Default::default(),
        reaction_execution_guard: ReactionExecutionGuard::default(),
        card_action_spaces: Default::default(),
        temporary_workers: Default::default(),
    };

    // Test serde round-trip
    let json = serde_json::to_string(&state).unwrap();
    let back: PublicState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.card_stacks, state.card_stacks);

    // Test legacy JSON (without the field) loads with default empty map
    let legacy_json = r#"{"round":1,"active_player":0,"start_player":0,"used":[],"revealed":[],"accumulations":{},"animal_accumulations":{},"players":[],"improvement_market":[],"work_quota":[2,2],"workers_placed":[0,0],"additional_action_space_enabled":false,"finished":false,"well_food_schedule":{},"card_uses":{},"card_uses_game":{},"card_accumulations":{}}"#;
    let legacy: PublicState = serde_json::from_str(legacy_json).unwrap();
    assert!(legacy.card_stacks.is_empty());
}

fn play_occupation_via_lessons(game: &mut Game) -> (usize, String) {
    let active = game.public.active_player;
    let occupation_id = game.cards.hands[active]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .map(|c| c.kind == CardKind::Occupation)
                .unwrap_or(false)
        })
        .cloned()
        .expect("active player must have an occupation");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: occupation_id.clone(),
        },
    })
    .unwrap();
    (active, occupation_id)
}

/// Card stacks survive save/load round-trip with state_hash integrity.
/// Note: replay does not yet preserve card_stacks because no events
/// modify it (no card effects use it yet). This is expected behavior.
#[test]
fn card_stacks_survive_save_load_replay() {
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    // Play a card via Lessons for the active player.
    let (player_idx, occupation_id) = play_occupation_via_lessons(&mut game);

    // Add a stack to the played card (Stack mode - LIFO)
    {
        let stack = get_or_create_stack(
            &mut game.public.card_stacks,
            player_idx,
            &occupation_id,
            CardStackMode::Stack,
        );
        stack
            .push_batch(vec![
                CardStackToken::Good(Good::Wood),
                CardStackToken::Good(Good::Clay),
                CardStackToken::Good(Good::Reed),
            ])
            .unwrap();
    }

    let original_hash = game.state_hash();
    let original_integrity = game.integrity_hash();
    let original_public = game.public.clone();

    // Save and load
    let json = game.save_json().unwrap();
    let loaded = Game::load_json(&json).unwrap();

    // state_hash must be unchanged (v5 compatibility - card_stacks NOT in hash tuple)
    assert_eq!(loaded.state_hash(), original_hash);
    assert_eq!(loaded.public, original_public);

    // integrity_hash must match after load (data integrity preserved)
    assert_eq!(loaded.integrity_hash(), original_integrity);

    // The loaded game (before replay) must have the same card_stacks
    assert_eq!(loaded.public.card_stacks, original_public.card_stacks);

    // Replay from loaded game - note: replayed game will have empty card_stacks
    // because no events modify it yet. This is expected until card effects are added.
    let replayed = match (
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
    ) {
        (Some(hands), Some(starter)) => Game::replay_with_setup_and_start_player(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            Some(hands),
            Some(starter),
            &loaded.log.events,
        ),
        (Some(hands), None) => Game::replay_with_setup(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            Some(hands),
            &loaded.log.events,
        ),
        (None, None) => Game::replay_with_cards(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            &loaded.log.events,
        ),
        (None, Some(_)) => panic!("start player override requires draft hands"),
    }
    .unwrap();

    // state_hash matches (replay reconstructs the game state correctly)
    assert_eq!(replayed.state_hash(), original_hash);
    // replayed game has empty card_stacks (no events to reconstruct it)
    // This is expected until card effects that modify it are implemented.
    assert!(replayed.public.card_stacks.is_empty());
}

/// state_hash excludes card_stacks (v5 pin), integrity_hash includes it.
#[test]
fn state_hash_excludes_card_stacks_integrity_includes() {
    let config = Config {
        players: 2,
        seed: 123,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    // Play a card via Lessons for the active player.
    let (player_idx, occupation_id) = play_occupation_via_lessons(&mut game);

    let base_state_hash = game.state_hash();
    let base_integrity = game.integrity_hash();

    // Add card stacks (Stack mode)
    {
        let stack = get_or_create_stack(
            &mut game.public.card_stacks,
            player_idx,
            &occupation_id,
            CardStackMode::Stack,
        );
        stack
            .push_batch(vec![
                CardStackToken::Good(Good::Wood),
                CardStackToken::Good(Good::Clay),
                CardStackToken::Good(Good::Reed),
            ])
            .unwrap();
    }

    // state_hash must NOT change (v5 compatibility)
    assert_eq!(
        game.state_hash(),
        base_state_hash,
        "card_stacks must not affect state_hash (v5 pin)"
    );

    // integrity_hash MUST change
    assert_ne!(
        game.integrity_hash(),
        base_integrity,
        "integrity_hash must include card_stacks"
    );
}

/// Test Multiset mode stacks
#[test]
fn card_stacks_multiset_mode() {
    let config = Config {
        players: 2,
        seed: 456,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    let (player_idx, occupation_id) = play_occupation_via_lessons(&mut game);

    // Add a multiset stack (Multiset mode)
    {
        let stack = get_or_create_stack(
            &mut game.public.card_stacks,
            player_idx,
            &occupation_id,
            CardStackMode::Multiset,
        );
        stack.add(CardStackToken::Good(Good::Wood), 3).unwrap();
        stack.add(CardStackToken::Good(Good::Clay), 2).unwrap();
        stack.add(CardStackToken::Animal(Animal::Sheep), 1).unwrap();
    }

    let original_hash = game.state_hash();
    let original_integrity = game.integrity_hash();
    let original_public = game.public.clone();

    // Save and load
    let json = game.save_json().unwrap();
    let loaded = Game::load_json(&json).unwrap();

    // state_hash must be unchanged (v5 compatibility)
    assert_eq!(loaded.state_hash(), original_hash);
    assert_eq!(loaded.public, original_public);

    // integrity_hash must match after load
    assert_eq!(loaded.integrity_hash(), original_integrity);

    // Loaded game must have the same card_stacks
    assert_eq!(loaded.public.card_stacks, original_public.card_stacks);

    // Verify multiset contents
    let key = agricola_re_ai::card_stack::CardStackKey {
        player: player_idx,
        card_id: occupation_id.clone(),
    };
    let stack = loaded.public.card_stacks.get(&key).unwrap();
    assert_eq!(stack.mode(), CardStackMode::Multiset);
    assert_eq!(stack.count(&CardStackToken::Good(Good::Wood)), 3);
    assert_eq!(stack.count(&CardStackToken::Good(Good::Clay)), 2);
    assert_eq!(stack.count(&CardStackToken::Animal(Animal::Sheep)), 1);
    assert_eq!(stack.distinct_types(), 3);
    assert_eq!(stack.len(), 6);
}

/// Test removing tokens from multiset
#[test]
fn card_stacks_multiset_remove() {
    let mut stack = CardStack::new_multiset(std::collections::BTreeMap::new());
    stack.add(CardStackToken::Good(Good::Wood), 3).unwrap();
    stack.add(CardStackToken::Good(Good::Clay), 2).unwrap();

    // Remove some
    let removed = stack.remove(&CardStackToken::Good(Good::Wood), 2).unwrap();
    assert_eq!(removed, 2);
    assert_eq!(stack.count(&CardStackToken::Good(Good::Wood)), 1);
    assert_eq!(stack.len(), 3);

    // Remove more than available
    let removed = stack.remove(&CardStackToken::Good(Good::Wood), 5).unwrap();
    assert_eq!(removed, 1);
    assert_eq!(stack.count(&CardStackToken::Good(Good::Wood)), 0);
    assert!(!stack.contains(&CardStackToken::Good(Good::Wood)));
}

/// Test Stack mode pop_multiple
#[test]
fn card_stacks_stack_pop_multiple() {
    let mut stack = CardStack::new_stack(vec![
        CardStackToken::Good(Good::Wood),
        CardStackToken::Good(Good::Clay),
        CardStackToken::Good(Good::Reed),
        CardStackToken::Good(Good::Stone),
    ]);

    let popped = stack.pop_multiple(2).unwrap();
    assert_eq!(popped.len(), 2);
    // Returns in top-to-bottom order
    assert_eq!(popped[0], CardStackToken::Good(Good::Stone));
    assert_eq!(popped[1], CardStackToken::Good(Good::Reed));
    assert_eq!(stack.len(), 2);
    assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Clay));
}

/// Test validation rejects empty stacks
#[test]
fn card_stacks_validation_rejects_empty() {
    let config = Config {
        players: 2,
        seed: 789,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    let (player_idx, occupation_id) = play_occupation_via_lessons(&mut game);

    // Create an empty stack (should be rejected by validation)
    let _ = get_or_create_stack(
        &mut game.public.card_stacks,
        player_idx,
        &occupation_id,
        CardStackMode::Stack,
    );
    // Don't push anything - stack is empty

    let err = game.validate().unwrap_err();
    assert!(err.contains("empty stack"));
}

/// Test validation rejects stack on unplayed card
#[test]
fn card_stacks_validation_rejects_unplayed_card() {
    let config = Config {
        players: 2,
        seed: 999,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    let player_idx = game.public.active_player;
    // Add stack for a card that's not in play
    let _ = get_or_create_stack(
        &mut game.public.card_stacks,
        player_idx,
        "NONEXISTENT",
        CardStackMode::Stack,
    );
    // Actually push to make it non-empty
    let stack = get_or_create_stack(
        &mut game.public.card_stacks,
        player_idx,
        "NONEXISTENT",
        CardStackMode::Stack,
    );
    stack.push(CardStackToken::Good(Good::Wood)).unwrap();

    let err = game.validate().unwrap_err();
    assert!(err.contains("unplayed card"));
}

/// Test validation rejects invalid player index
#[test]
fn card_stacks_validation_rejects_invalid_player() {
    let config = Config {
        players: 2,
        seed: 111,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    // Manually insert a stack with invalid player index
    let key = agricola_re_ai::card_stack::CardStackKey {
        player: 99, // Invalid player
        card_id: "SOME_CARD".to_string(),
    };
    let mut stack = CardStack::new_stack(vec![]);
    stack.push(CardStackToken::Good(Good::Wood)).unwrap();
    game.public.card_stacks.insert(key, stack);

    let err = game.validate().unwrap_err();
    assert!(err.contains("invalid player index"));
}

/// Test multiset validation rejects count mismatch
#[test]
fn card_stacks_validation_rejects_multiset_count_mismatch() {
    let config = Config {
        players: 2,
        seed: 222,
        additional_action_space_enabled: false,
    };
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config.clone(), card_set).unwrap();

    let (player_idx, occupation_id) = play_occupation_via_lessons(&mut game);

    // Create a multiset with mismatched counts
    let key = agricola_re_ai::card_stack::CardStackKey {
        player: player_idx,
        card_id: occupation_id.clone(),
    };
    let mut stack = CardStack::new_multiset(std::collections::BTreeMap::new());
    stack.add(CardStackToken::Good(Good::Wood), 3).unwrap();
    // Manually corrupt the counts
    stack.counts.insert(CardStackToken::Good(Good::Wood), 5); // 5 in counts, 3 in items

    game.public.card_stacks.insert(key, stack);

    let err = game.validate().unwrap_err();
    assert!(err.contains("counts mismatch"));
}

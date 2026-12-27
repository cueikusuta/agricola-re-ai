//! Diagnostic only: a scenario-specific held Reader definition, not a normal deal promotion.
use super::*;
use crate::cards::{all_per_card_definitions, card_set_for_game};
use crate::draft::{Direction, DraftMode, DraftRuleset, DraftSetup};
use crate::draft_ai::{run_draft, DraftAiKind};
use crate::draft_game::{card_catalog, pool_from_card_set, start_game_from_draft};

#[test]
fn explicit_held_reader_seed_778_random_policy_draft_replay() {
    let mut cards = card_set_for_game(2, true);
    assert!(cards.definitions.iter().all(|card| card.id != "D085"));
    cards.definitions.push(
        all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == "D085")
            .expect("held Reader definition"),
    );
    // Registry deal pools are sorted by canonical external ID. The explicit
    // test-only pool has the same ordering without changing the default registry.
    cards.definitions.sort_by(|a, b| a.id.cmp(&b.id));
    let mut ruleset = DraftRuleset::explicit(
        "paired-2p-10-7-right-v1",
        Direction::Right,
        Direction::Right,
        true,
    );
    ruleset.decision_time_limit_ms = Some(10_000);
    let setup = DraftSetup {
        mode: DraftMode::Draft10_7Simultaneous,
        ruleset,
        pool: pool_from_card_set(&cards),
        player_count: 2,
        seed: 778,
        deck_version: cards.content_hash(),
    };
    let draft = run_draft(
        &setup,
        &[DraftAiKind::CardValue; 2],
        778,
        &card_catalog(&cards),
    )
    .unwrap();
    let mut game = start_game_from_draft(
        &draft,
        cards,
        Config {
            players: 2,
            seed: 778,
            additional_action_space_enabled: false,
        },
    )
    .unwrap();
    let _ = crate::engine::take_missing_headless_default();
    if let Err(error) = play_to_end_with_budget(
        &mut game,
        &RandomPolicy,
        &CardChoiceDetails,
        &SimpleHarvestDetails,
        None,
        |_| {},
    ) {
        panic!(
            "held Reader current-pool seed 778: {error}; missing default: {:?}",
            crate::engine::take_missing_headless_default()
        );
    }
    assert!(game.public.finished);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    assert!(card_set_for_game(2, true)
        .definitions
        .iter()
        .all(|card| card.id != "D085"));
}

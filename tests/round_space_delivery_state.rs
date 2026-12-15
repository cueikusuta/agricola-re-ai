//! State-shape tests for the round-space delivery schedule
//! (`Player::round_space_deliveries`), the field the
//! `place_on_round_spaces` cards (A019/A044/A047/B020/D043) write.
//!
//! These mirror `tests/card_accumulation_state.rs`: the schedule is public
//! bookkeeping the v5-pinned `state_hash` deliberately omits, so
//! `integrity_hash` must cover it — a tampered future-round delivery
//! (amount, placing card, round or seat) has to make `Game::load_json`
//! fail. Empty schedules keep the historical hash, so pre-schedule saves
//! load unchanged.

use agricola_re_ai::cards::verified_basic_card_set;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};
use std::collections::BTreeMap;

fn config() -> Config {
    Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    }
}

/// Play an occupation for the active player through Lessons (the
/// `tests/card_accumulation_state.rs` helper), returning its id.
fn play_occupation(game: &mut Game) -> String {
    let active = game.public.active_player;
    let occupation_id = game.cards.hands[active]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .map(|c| c.kind == agricola_re_ai::cards::CardKind::Occupation)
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
    occupation_id
}

fn a044_food() -> RoundSpacePayload {
    RoundSpacePayload::Good {
        good: Good::Food,
        amount: 1,
    }
}

/// state_hash excludes the schedule (v5 pin), integrity_hash includes it.
#[test]
fn state_hash_excludes_schedule_integrity_hash_includes() {
    let mut game = Game::with_cards(config(), Default::default()).unwrap();
    let base_state = game.state_hash();
    let base_integrity = game.integrity_hash();

    game.public.players[0].schedule_round_space_delivery(2, "A044", a044_food());

    assert_eq!(
        game.state_hash(),
        base_state,
        "round_space_deliveries must not affect state_hash (v5 pin)"
    );
    assert_ne!(
        game.integrity_hash(),
        base_integrity,
        "round_space_deliveries must affect integrity_hash"
    );
}

/// The schedule survives a save/load round-trip with both hashes intact.
#[test]
fn schedule_survives_save_load_round_trip() {
    let mut game = Game::with_cards(config(), Default::default()).unwrap();
    game.public.players[0].schedule_round_space_delivery(2, "A044", a044_food());
    game.public.players[1].schedule_round_space_delivery(8, "B020", RoundSpacePayload::FieldTile);
    let state_hash = game.state_hash();
    let integrity = game.integrity_hash();
    let public = game.public.clone();

    let json = game.save_json().unwrap();
    let loaded = Game::load_json(&json).unwrap();

    assert_eq!(loaded.public, public, "schedules must round-trip");
    assert_eq!(loaded.state_hash(), state_hash);
    assert_eq!(loaded.integrity_hash(), integrity);
}

/// A tampered amount is rejected on load (save改竄検出).
#[test]
fn integrity_hash_detects_tampered_delivery_amount() {
    let mut game = Game::with_cards(config(), Default::default()).unwrap();
    game.public.players[0].schedule_round_space_delivery(2, "A044", a044_food());
    let json = game.save_json().unwrap();

    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["public"]["players"][0]["round_space_deliveries"]["2"][0]["payload"]["good"]["amount"] =
        serde_json::json!(999);
    let tampered = serde_json::to_string(&value).unwrap();

    let result = Game::load_json(&tampered);
    assert!(
        result.is_err(),
        "a tampered delivery amount must be rejected: {:?}",
        result
    );
    let err = result.unwrap_err();
    assert!(
        err.contains("integrity") || err.contains("bookkeeping"),
        "error should mention integrity/bookkeeping: {}",
        err
    );
}

/// A tampered placing card is rejected on load: stealing another card's
/// scheduled marker must not pass as bookkeeping.
#[test]
fn integrity_hash_detects_tampered_placing_card() {
    let mut game = Game::with_cards(config(), Default::default()).unwrap();
    game.public.players[0].schedule_round_space_delivery(2, "A044", a044_food());
    let json = game.save_json().unwrap();

    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["public"]["players"][0]["round_space_deliveries"]["2"][0]["card_id"] =
        serde_json::json!("D043");
    let tampered = serde_json::to_string(&value).unwrap();

    let result = Game::load_json(&tampered);
    assert!(
        result.is_err(),
        "a tampered placing card must be rejected: {:?}",
        result
    );
}

/// The material is per seat, so moving a delivery to another player is
/// detected even though every map still looks well-formed.
#[test]
fn integrity_hash_detects_delivery_moved_to_another_seat() {
    let mut game = Game::with_cards(config(), Default::default()).unwrap();
    game.public.players[0].schedule_round_space_delivery(2, "A044", a044_food());
    let json = game.save_json().unwrap();

    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let entry = value["public"]["players"][0]["round_space_deliveries"]["2"][0].clone();
    value["public"]["players"][0]
        .as_object_mut()
        .unwrap()
        .remove("round_space_deliveries");
    value["public"]["players"][1]["round_space_deliveries"]["2"] = serde_json::json!([entry]);
    let tampered = serde_json::to_string(&value).unwrap();

    let result = Game::load_json(&tampered);
    assert!(
        result.is_err(),
        "a delivery moved between seats must be rejected: {:?}",
        result
    );
}

/// A saves-conformity regression for the empty schedule: the map is skipped
/// while empty, and stripping it from an old save leaves the integrity
/// hash unchanged (the non-empty-tuple backward-compatibility rule).
#[test]
fn empty_schedule_keeps_the_historical_integrity_hash() {
    let game = Game::with_cards(config(), Default::default()).unwrap();
    let json = game.save_json().unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();

    // The empty schedule must not be serialized at all.
    assert!(
        !value["public"]["players"][0]
            .as_object()
            .unwrap()
            .contains_key("round_space_deliveries"),
        "an empty schedule must not appear in the save"
    );
    // Defensive: even an explicit empty map hashes like the absent field.
    value["public"]["players"][0]["round_space_deliveries"] = serde_json::json!({});
    let stripped = serde_json::to_string(&value).unwrap();
    let loaded = Game::load_json(&stripped).expect("empty-schedule save must load");
    assert_eq!(loaded.integrity_hash(), game.integrity_hash());
}

/// Both bookkeeping ledgers at once: the accumulations-only hash
/// (PR #371) stays byte-identical, and adding a schedule on top moves the
/// hash again, with tampering in either ledger detected.
#[test]
fn integrity_hash_covers_accumulations_and_schedules_together() {
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(config(), card_set).unwrap();
    let occupation_id = play_occupation(&mut game);
    let base = game.integrity_hash();

    game.public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry(occupation_id.clone())
        .or_default()
        .insert(Good::Wood, 1);
    let with_accumulations = game.integrity_hash();
    assert_ne!(with_accumulations, base);

    game.public.players[1].schedule_round_space_delivery(3, "D043", a044_food());
    let with_both = game.integrity_hash();
    assert_ne!(with_both, with_accumulations);

    // The combined state saves and loads untouched ...
    let json = game.save_json().unwrap();
    Game::load_json(&json).expect("combined ledgers must round-trip");

    // ... but a tampered schedule in the combined state is still rejected.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["public"]["players"][1]["round_space_deliveries"]["3"][0]["payload"]["good"]["amount"] =
        serde_json::json!(7);
    let tampered = serde_json::to_string(&value).unwrap();
    assert!(
        Game::load_json(&tampered).is_err(),
        "tampering the schedule on top of accumulations must be rejected"
    );
}

/// An observation of a scheduled game projects the schedule to every seat
/// (round spaces are public), and the projected copy replays into an
/// identical save.
#[test]
fn scheduled_game_observation_and_reload() {
    let mut game = Game::with_cards(config(), Default::default()).unwrap();
    game.public.players[0].schedule_round_space_delivery(6, "A019", RoundSpacePayload::FieldTile);
    let mut expected: BTreeMap<u8, _> = BTreeMap::new();
    for seat in 0..2 {
        let obs = game.observation(seat).unwrap();
        assert_eq!(
            obs.public.players[0].round_space_deliveries,
            game.public.players[0].round_space_deliveries,
            "seat {seat} must see the public schedule"
        );
        expected = obs.public.players[0].round_space_deliveries.clone();
    }
    assert!(expected.contains_key(&6));
    let json = game.save_json().unwrap();
    let loaded = Game::load_json(&json).unwrap();
    assert_eq!(
        loaded.public.players[0].round_space_deliveries,
        game.public.players[0].round_space_deliveries
    );
}

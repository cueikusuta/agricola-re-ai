//! C018 回転鋤 (Roll-Over Plow): the anytime free action (V10) — with at
//! least 3 planted fields, discard the whole crop stack of one planted field
//! and plow one adjacent empty farm space.
//!
//! Contract cases (data/bga-card-tests/C018.json):
//! - C018-normal: 3 planted fields, one holding grain 2 -> discard the whole
//!   stack (grain_removed 2) and plow 1 field (fields_plowed 1).
//! - C018-boundary: with 2 planted fields the effect may not be used.
//!
//! The definition is `CardEffect::Anytime(AnytimeSpec { action:
//! AnytimeActionKind::ClearFieldAndPlow { .. } })` and the executable route is
//! the engine's V10 free action (`legal_anytime_actions` / `apply_free`), which
//! validates the choices atomically and records them for replay.

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{
    card_set_for_game, AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind, CardEffect,
    CardKind, CommitBoundary,
};
use agricola_re_ai::engine::{AnytimePayload, Detail, FreeAction};
use agricola_re_ai::model::{Crop, Game, Good, Space, Tile};
use harness::Scenario;

fn clear_and_plow(clear_field: usize, plow_cell: usize) -> FreeAction {
    FreeAction::CardAnytime {
        card_id: "C018".into(),
        effect_index: 0,
        payload: AnytimePayload::FieldClearAndPlow {
            clear_field,
            plow_cell,
        },
    }
}

fn cultivated_scenario() -> Scenario {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "C018");
    s.set_good(0, Good::Wood, 2);
    // Rooms stay at cells 0 and 5; cells 1-4 are free farmyard.
    s.set_field(0, 1, Some((Crop::Grain, 2)));
    s.set_field(0, 2, Some((Crop::Vegetable, 1)));
    s.set_field(0, 3, Some((Crop::Grain, 1)));
    s
}

/// Play C018 through the production MeetingPlace path, then let the opponent
/// take one worker action so the owner is active again.
fn play_and_return_turn(s: &mut Scenario) {
    s.play_minor("C018").expect("play C018");
    s.apply(Space::Forest, Detail::None)
        .expect("opponent work action");
}

#[test]
fn c018_definition_matches_spec_snapshot() {
    assert!(card_set_for_game(2, false).definition("C018").is_none());
    let s = Scenario::new(2);
    let def = s
        .game
        .card_set
        .definition("C018")
        .expect("C018 must be in the experimental pool");
    assert_eq!(def.kind, CardKind::MinorImprovement);
    assert_eq!(def.cost, vec![(Good::Wood, 2)]);
    assert_eq!(def.points, 0);
    assert_eq!(def.effects.len(), 1);
    match &def.effects[0] {
        CardEffect::Anytime(spec) => {
            assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
            assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
            assert!(spec
                .allowed_windows
                .contains(&AnytimeWindowKind::OwnTurnBeforeWork));
            assert_eq!(
                spec.action,
                AnytimeActionKind::ClearFieldAndPlow {
                    requires_cultivated_fields: 3,
                    fields_to_clear: 1,
                    plow_amount: 1,
                }
            );
        }
        other => panic!("C018 effect must be Anytime, got {other:?}"),
    }
}

#[test]
fn c018_normal_discards_the_whole_stack_and_plows_one_field() {
    let mut s = cultivated_scenario();
    play_and_return_turn(&mut s);
    assert_eq!(s.good(0, Good::Wood), 0, "C018 costs 2 wood");
    assert_eq!(s.game.public.active_player, 0);
    let legal = s.game.legal_anytime_actions(0);
    assert!(legal.contains(&clear_and_plow(1, 4)));
    assert!(legal.contains(&clear_and_plow(2, 4)));
    assert!(legal.contains(&clear_and_plow(3, 4)));
    assert!(s.game.legal_anytime_actions(1).is_empty());
    let before = s.game.save_json().unwrap();
    let active_before = s.game.public.active_player;
    let workers_before = s.game.public.workers_placed.clone();
    s.game.apply_free(0, clear_and_plow(1, 4)).unwrap();
    let p = &s.game.public.players[0];
    assert_eq!(
        p.farm[1].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        },
        "the cleared field stays plowed"
    );
    assert_eq!(
        p.farm[4].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        },
        "the empty farm space is plowed"
    );
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1
        }
    );
    assert_eq!(
        p.farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        }
    );
    assert_eq!(p.farm_fields(), 4);
    assert_eq!(p.supply.grain, 0, "discards never enter the supply");
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(s.game.public.active_player, active_before);
    assert_eq!(s.game.public.workers_placed, workers_before);
    let saved = s.game.save_json().unwrap();
    assert_ne!(saved, before);
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    let replay = Game::replay_with_setup_and_start_player(
        s.game.config.clone(),
        s.game.card_set.as_ref().clone(),
        s.game.log.initial_hands.clone(),
        s.game.log.initial_start_player_override,
        &s.game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), s.game.state_hash());
}

#[test]
fn c018_boundary_two_planted_fields_rejected_atomically() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "C018");
    s.set_good(0, Good::Wood, 2);
    s.set_field(0, 1, Some((Crop::Grain, 2)));
    s.set_field(0, 2, Some((Crop::Vegetable, 1)));
    play_and_return_turn(&mut s);
    assert!(s.game.legal_anytime_actions(0).is_empty());
    let before = s.game.save_json().unwrap();
    assert!(s.game.apply_free(0, clear_and_plow(1, 4)).is_err());
    assert_eq!(s.game.save_json().unwrap(), before);
}

#[test]
fn c018_rejects_invalid_clear_or_plow_targets_atomically() {
    let mut s = cultivated_scenario();
    play_and_return_turn(&mut s);
    let before = s.game.save_json().unwrap();
    // The cleared cell must hold a planted field (cell 4 is empty).
    assert!(s.game.apply_free(0, clear_and_plow(4, 4)).is_err());
    // The plow target must be an empty farm space (cell 2 is a field).
    assert!(s.game.apply_free(0, clear_and_plow(1, 2)).is_err());
    // The plow target must touch an existing field (cell 14 is detached).
    assert!(s.game.apply_free(0, clear_and_plow(1, 14)).is_err());
    assert!(!s
        .game
        .legal_anytime_actions(0)
        .contains(&clear_and_plow(1, 14)));
    assert_eq!(s.game.save_json().unwrap(), before);
}

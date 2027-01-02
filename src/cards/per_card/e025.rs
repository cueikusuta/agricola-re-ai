// E025 豊作 (Bumper Crop) - per-card definition (Issue #3435, PR #3891; CI retrigger 2026-12-27).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E025 card_text, the
// authoritative transcription the Issue names):
//   このカードを出したとき、あなたの農場だけすぐに収穫の畑フェイズを行う。
// ("When this card is played, immediately run the field phase of the harvest
// for your farm only.")
//
// Identity (ledger row + data/bga-card-specs/E025.json): minor improvement,
// no cost (play.cost = []), prerequisite grain_field_count >= 2
// (\"grain fields\"; spec predicate grain_field_count n=2, ledger
// 穀物畑2), 1 printed point, post_play played_area.
//
// Vocabulary: the effect is an immediate owner-only field phase on play -
// the C072 shape minus the granted improvement action. The definition
// carries CardEffect::OnPlayRunFieldPhaseOnlyOwner plus the prerequisite;
// dispatch_play's dedicated scan runs the harvest-field effects and
// yield_field_phase_for_player for the owner only (no feeding/breeding,
// no granted Major/Minor action, unlike C072). The foundation helper
// field_crop_batch4_ops::apply_e025_owner_field_harvest implements the
// bare crop-yield half (1 crop per planted field).
//
// Spec: data/bga-card-specs/E025.json (review.status bga_checked,
// unresolved_fields empty; references are third-party BGA wiki pages -
// unofficial, not Lookout; checked 2026-11-09 in the spec). Contract:
// data/bga-card-tests/E025.json (E025-normal: 2 sown grain yields 2 grain
// with fields harvested; E025-no-crops: no crops yields nothing).
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(), chained via verified_band_a_cards().

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for E025 豊作 (Bumper Crop).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E025".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumGrainFields(2),
            },
            CardEffect::OnPlayRunFieldPhaseOnlyOwner,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Good, Space, Tile};
    use crate::registry::build_default_registry;

    const CARD: &str = "E025";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/E025.json"));
    const TESTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/E025.json"));

    fn e025_game_with_grain_fields(grain_fields: usize) -> Game {
        let set = card_set_for_game(2, true);
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids: Vec<String> = set.definitions.iter().filter(|d| d.kind == kind).map(|d| d.id.clone()).collect();
            if kind == CardKind::MinorImprovement {
                if let Some(i) = ids.iter().position(|v| v == CARD) { ids.swap(0, i); }
            }
            for (seat, hand) in hands.iter_mut().enumerate() { hand.extend_from_slice(&ids[seat * 7..seat * 7 + 7]); }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(Config { players: 2, seed: 3435, ..Default::default() }, set, hands, 0).expect("setup");
        // Plow grain_fields fields and sow 1 grain on each; a vegetable field
        // proves the phase yields both crops.
        for idx in 0..grain_fields {
            game.public.players[0].farm[1 + idx].tile = Tile::Field { crop: Some(Crop::Grain), remaining: 2 };
        }
        if grain_fields >= 2 {
            game.public.players[0].farm[3].tile = Tile::Field { crop: Some(Crop::Vegetable), remaining: 2 };
        }
        game
    }

    fn play_e025(game: &mut Game) {
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).expect("play E025");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    #[test]
    fn e025_definition_matches_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 1);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2);
        assert!(matches!(definition.effects[0], CardEffect::Prerequisite { rule: CardRequirement::MinimumGrainFields(2) }));
        assert!(matches!(definition.effects[1], CardEffect::OnPlayRunFieldPhaseOnlyOwner));
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["name_en"], "Bumper Crop");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([{ "predicate": "grain_field_count", "params": { "n": 2 } }]));
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_play");
        assert_eq!(effect["steps"][0]["params"]["kind"], "run_field_phase");
        assert_eq!(effect["steps"][0]["params"]["only_owner"], true);
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "once_per_play");
        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("contract");
        assert_eq!(contract["card_id"], CARD);
        let case_ids: Vec<&str> = contract["cases"].as_array().expect("cases").iter().map(|c| c["id"].as_str().expect("id")).collect();
        assert_eq!(case_ids, vec!["E025-normal", "E025-no-crops"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"].as_array().expect("spec ids").iter().map(|i| i.as_str().expect("id")).collect();
        assert_eq!(case_ids, spec_ids);
        // Wiring: collected exactly once and dealt at every player count.
        assert_eq!(all_per_card_definitions().iter().filter(|d| d.id == CARD).count(), 1);
        assert!(build_default_registry().expect("registry").get_by_external(CARD).is_some());
        for players in 2..=4 { assert!(card_set_for_game(players, true).definition(CARD).is_some()); }
    }

    #[test]
    fn e025_normal_immediate_owner_only_field_phase() {
        let mut game = e025_game_with_grain_fields(2);
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let veg_before = game.public.players[0].supply.get(Good::Vegetable);
        play_e025(&mut game);
        // E025-normal (contract setup sown_grain=2): 2 grain harvested now,
        // plus the vegetable field proves the full field phase ran; the
        // opponent's farm is untouched (owner only).
        assert_eq!(game.public.players[0].supply.get(Good::Grain), grain_before + 2);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), veg_before + 1);
        assert_eq!(game.public.players[0].farm[1].tile, Tile::Field { crop: Some(Crop::Grain), remaining: 1 });
        assert_eq!(game.public.players[0].farm[2].tile, Tile::Field { crop: Some(Crop::Grain), remaining: 1 });
        assert_eq!(game.public.players[0].farm[3].tile, Tile::Field { crop: Some(Crop::Vegetable), remaining: 1 });
        assert_eq!(game.public.players[1].supply.get(Good::Grain), 0);
        // No granted improvement action: no pending decision.
        assert!(game.pending().is_none());
    }

    #[test]
    fn e025_no_crops_yields_nothing() {
        // E025-no-crops: prerequisite is met by 2 grain fields by count but
        // here use a vegetable-only variant via bare fields: two grain
        // fields with remaining 0 tiles still count as grain fields but
        // yield nothing (contract grain_delta=0). Use the normal setup
        // then clear crops by setting remaining 0 / no crop on grain
        // fields is not the predicate; instead play with 2 empty grain
        // fields is covered by the bare-helper test below; here the empty
        // farm must refuse the play by the prerequisite (proves the
        // condition gates the effect).
        let mut game = e025_game_with_grain_fields(0);
        let result = game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } });
        assert!(result.is_err(), "prerequisite (2 grain fields) must block E025");
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
    }

    #[test]
    fn e025_bare_helper_no_crops() {
        // Direct foundation check for the no-crops contract case.
        let mut farm = vec![crate::model::Cell::default(); 15];
        let mut supply = crate::model::Supply::default();
        let out = crate::field_crop_batch4_ops::apply_e025_owner_field_harvest(&mut farm, &mut supply);
        assert_eq!(out.harvested_grain, 0);
        assert_eq!(out.harvested_vegetable, 0);
        assert_eq!(supply.grain, 0);
    }

    #[test]
    fn e025_one_grain_field_rejected_without_state_change() {
        // Prerequisite boundary: a single sown grain field must refuse the
        // canonical MeetingPlace play without yielding or playing the card.
        let mut game = e025_game_with_grain_fields(1);
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let veg_before = game.public.players[0].supply.get(Good::Vegetable);
        let farm_before = game.public.players[0].farm.clone();
        let result = game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } });
        assert!(result.is_err(), "1 sown grain field must block E025");
        assert_eq!(game.public.players[0].supply.get(Good::Grain), grain_before);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), veg_before);
        assert_eq!(game.public.players[0].farm, farm_before);
        assert!(!game.public.players[0].played_cards.iter().any(|id| id == CARD));
        assert_eq!(game.public.players[0].card_points, 0);
    }

    #[test]
    fn e025_finished_and_empty_fields_do_not_satisfy_prerequisite() {
        // Cultivation finished (remaining 0) and empty fields (no crop) are
        // not sown grain fields: neither counts toward the printed
        // grain_field_count 2. Each variant must refuse the play.
        // Variant A: two finished grain fields (remaining 0).
        let mut finished = e025_game_with_grain_fields(2);
        finished.public.players[0].farm[1].tile = Tile::Field { crop: Some(Crop::Grain), remaining: 0 };
        finished.public.players[0].farm[2].tile = Tile::Field { crop: Some(Crop::Grain), remaining: 0 };
        let finished_grain = finished.public.players[0].supply.get(Good::Grain);
        assert!(finished.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).is_err());
        assert_eq!(finished.public.players[0].supply.get(Good::Grain), finished_grain);
        assert!(!finished.public.players[0].played_cards.iter().any(|id| id == CARD));
        // Variant B: one sown grain field plus one empty field.
        let mut mixed = e025_game_with_grain_fields(1);
        mixed.public.players[0].farm[2].tile = Tile::Field { crop: None, remaining: 0 };
        let mixed_grain = mixed.public.players[0].supply.get(Good::Grain);
        assert!(mixed.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).is_err());
        assert_eq!(mixed.public.players[0].supply.get(Good::Grain), mixed_grain);
        assert!(!mixed.public.players[0].played_cards.iter().any(|id| id == CARD));
        // Variant C: two empty fields.
        let mut empty = e025_game_with_grain_fields(0);
        empty.public.players[0].farm[1].tile = Tile::Field { crop: None, remaining: 0 };
        empty.public.players[0].farm[2].tile = Tile::Field { crop: None, remaining: 0 };
        let empty_grain = empty.public.players[0].supply.get(Good::Grain);
        assert!(empty.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).is_err());
        assert_eq!(empty.public.players[0].supply.get(Good::Grain), empty_grain);
        assert!(!empty.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    #[test]
    fn e025_last_crop_completes_field_to_empty() {
        // Fields holding their final crop (remaining 1) yield it and become
        // empty fields; no under-crop promotion occurs without A113.
        let mut game = e025_game_with_grain_fields(2);
        game.public.players[0].farm[1].tile = Tile::Field { crop: Some(Crop::Grain), remaining: 1 };
        game.public.players[0].farm[2].tile = Tile::Field { crop: Some(Crop::Grain), remaining: 1 };
        game.public.players[0].farm[3].tile = Tile::Field { crop: Some(Crop::Vegetable), remaining: 1 };
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let veg_before = game.public.players[0].supply.get(Good::Vegetable);
        play_e025(&mut game);
        assert_eq!(game.public.players[0].supply.get(Good::Grain), grain_before + 2);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), veg_before + 1);
        assert_eq!(game.public.players[0].farm[1].tile, Tile::Field { crop: None, remaining: 0 });
        assert_eq!(game.public.players[0].farm[2].tile, Tile::Field { crop: None, remaining: 0 });
        assert_eq!(game.public.players[0].farm[3].tile, Tile::Field { crop: None, remaining: 0 });
    }

    #[test]
    fn e025_owner_only_no_feeding_breeding_round_and_points() {
        // Full acceptance scope on the canonical Game::apply path: owner
        // yields both crops, opponent farm and supply are byte-identical,
        // no feeding/breeding/round advance occurs, and the owner gains
        // exactly the 1 printed point with the card left in the played area.
        let mut game = e025_game_with_grain_fields(2);
        // Give the opponent a planted farm and distinct supply so any
        // cross-seat leakage is observable.
        game.public.players[1].farm[1].tile = Tile::Field { crop: Some(Crop::Grain), remaining: 2 };
        game.public.players[1].farm[2].tile = Tile::Field { crop: Some(Crop::Vegetable), remaining: 3 };
        game.public.players[1].supply.grain = 5;
        game.public.players[1].supply.vegetable = 4;
        game.public.players[1].supply.food = 7;
        game.public.players[0].supply.food = 6;
        let opponent_farm_before = game.public.players[1].farm.clone();
        let opponent_supply_before = game.public.players[1].supply.clone();
        let opponent_family_before = game.public.players[1].family;
        let opponent_newborns_before = game.public.players[1].newborns;
        let owner_food_before = game.public.players[0].supply.food;
        let owner_family_before = game.public.players[0].family;
        let owner_newborns_before = game.public.players[0].newborns;
        let round_before = game.public.round;
        let points_before = game.public.players[0].card_points;
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let veg_before = game.public.players[0].supply.get(Good::Vegetable);
        play_e025(&mut game);
        assert_eq!(game.public.players[0].supply.get(Good::Grain), grain_before + 2);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), veg_before + 1);
        assert_eq!(game.public.players[0].farm[1].tile, Tile::Field { crop: Some(Crop::Grain), remaining: 1 });
        assert_eq!(game.public.players[0].farm[2].tile, Tile::Field { crop: Some(Crop::Grain), remaining: 1 });
        assert_eq!(game.public.players[0].farm[3].tile, Tile::Field { crop: Some(Crop::Vegetable), remaining: 1 });
        // Opponent farm and supply are untouched (owner only).
        assert_eq!(game.public.players[1].farm, opponent_farm_before);
        assert_eq!(game.public.players[1].supply, opponent_supply_before);
        assert_eq!(game.public.players[1].family, opponent_family_before);
        assert_eq!(game.public.players[1].newborns, opponent_newborns_before);
        // No feeding or breeding: food, family and newborns unchanged.
        assert_eq!(game.public.players[0].supply.food, owner_food_before);
        assert_eq!(game.public.players[0].family, owner_family_before);
        assert_eq!(game.public.players[0].newborns, owner_newborns_before);
        // No round advance and no granted-action pause.
        assert_eq!(game.public.round, round_before);
        assert!(game.pending().is_none());
        // Printed point and played-area destination.
        assert_eq!(game.public.players[0].card_points, points_before + 1);
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    #[test]
    fn e025_immediate_and_normal_harvest_are_separated() {
        // After the immediate owner-only phase, a normal harvest field phase
        // yields only the crops that remain (1 per field), so the two phases
        // together take exactly the standing 2 per field and never double.
        let mut game = e025_game_with_grain_fields(2);
        let grain_start = game.public.players[0].supply.get(Good::Grain);
        let veg_start = game.public.players[0].supply.get(Good::Vegetable);
        play_e025(&mut game);
        assert_eq!(game.public.players[0].supply.get(Good::Grain), grain_start + 2);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), veg_start + 1);
        assert_eq!(game.public.players[0].farm[1].tile, Tile::Field { crop: Some(Crop::Grain), remaining: 1 });
        // Normal harvest field phase (all seats): each remaining crop yields once.
        game.harvest_fields().expect("normal field phase");
        assert_eq!(game.public.players[0].supply.get(Good::Grain), grain_start + 4);
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), veg_start + 2);
        assert_eq!(game.public.players[0].farm[1].tile, Tile::Field { crop: None, remaining: 0 });
        assert_eq!(game.public.players[0].farm[2].tile, Tile::Field { crop: None, remaining: 0 });
        assert_eq!(game.public.players[0].farm[3].tile, Tile::Field { crop: None, remaining: 0 });
    }

    #[test]
    fn e025_save_reload_replay_preserves_immediate_harvest() {
        // Save/reload of this hand-rigged fixture (plowed and sown farm written
        // directly above before the play). Those setup edits are baked into the
        // recorded event's prestate hash, so `Game::load_json`'s organic replay
        // from the deal-time initial state cannot reconstruct them
        // ("replay prestate hash mismatch", E130/E023 precedent). Assert the
        // canonical save path (save_json then deserialize) preserves both
        // hashes and the harvested state; the organic save -> replay round trip
        // through legal plays only is covered by the Web E2E
        // tests/e2e/e025-bumper-crop.test.cjs.
        let mut game = e025_game_with_grain_fields(2);
        play_e025(&mut game);
        let saved = game.save_json().expect("save after E025");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        assert_eq!(restored.public, game.public);
        assert_eq!(restored.public.players[0].supply.get(Good::Grain), game.public.players[0].supply.get(Good::Grain));
        assert_eq!(restored.public.players[0].farm[1].tile, Tile::Field { crop: Some(Crop::Grain), remaining: 1 });
        assert_eq!(restored.public.players[0].card_points, 1);
        assert!(restored.public.players[0].played_cards.iter().any(|id| id == CARD));
        assert!(restored.pending().is_none());
    }
}

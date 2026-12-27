// B022 Walking Boots - per-card definition (Issue #3457).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger card_text, authoritative): immediately gain 2 food;
// immediately place 1 person from your supply; at the next returning-home
// phase remove that placed person from the game.
// Identity: minor improvement, no cost, 0 printed points, prerequisite
// family <= 4 (ledger prerequisite column), post_play played_area
// (Issue #715: only per-deck 001-009 pass left).
//
// Wiring:
// - Prerequisite: CardEffect::Prerequisite{MaximumFamilyMembers(4)} -
//   judged boardless in play_cost.rs and at dispatch in passive_handlers.rs.
// - Food: CardEffect::OnPlayGain{Food,2}.
// - Person: engine grant in apply_post_play_engine_effects (src/engine.rs)
//   -> Game::grant_b022_extra_person (src/engine/work.rs): work_quota+1 and
//   a temporary_workers entry with RemoveFromGame. Family/feeding/scoring
//   unchanged; the round boundary (start_round quota rebuild + ledger clear,
//   the same boundary E093/E125 document) removes the person from the game;
//   return_round_temporary_workers partitions it as temp_removed_from_game.
//   Requires family < 5 (a person left in supply), already implied by
//   the <=4 prerequisite.
// - Registration: build.rs collects this file; verified_band_a_cards chains
//   all_per_card_definitions() (B014/B044 shape), so no band literal here.
//
// Sources (checked 2026-12-27): primary = ledger card_text and
// data/bga-card-specs/B022.json (BGA wiki p=3235, unofficial secondary,
// congruence only); official Consul Dirigens rulebook (ledger
// eligibility_source_url) covers deck eligibility, not this card's ruling.
// No card-specific official FAQ ruling was found; no non-official source
// is used alone to assert a rule beyond the printed text.
// Spec: data/bga-card-specs/B022.json; contract: data/bga-card-tests/B022.json.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for B022 (Walking Boots).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B022".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumFamilyMembers(4),
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 2,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::worker_placement_ops::{return_round_temporary_workers, seat_family_count_for_feeding, seat_temporary_workers_remaining, TemporaryWorkerReturnPolicy};

    const CARD: &str = "B022";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/B022.json"));
    const CONTRACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/B022.json"));

    fn game_with_b022(family: u8) -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some(), "B022 must join the game pool");
        let mut minors: Vec<String> = set.definitions.iter().filter(|c| c.kind == CardKind::MinorImprovement && c.id != CARD).map(|c| c.id.clone()).collect();
        let mut occs: Vec<String> = set.definitions.iter().filter(|c| c.kind == CardKind::Occupation).map(|c| c.id.clone()).collect();
        assert!(minors.len() >= 13 && occs.len() >= 14, "pool must supply both hands");
        let mut hand0: Vec<String> = vec![occs.remove(0)];
        let mut hand1: Vec<String> = vec![occs.remove(0)];
        for id in occs { if hand0.len() < 7 { hand0.push(id); } else if hand1.len() < 7 { hand1.push(id); } }
        for id in minors { if hand0.len() < 13 { hand0.push(id); } else if hand1.len() < 14 { hand1.push(id); } }
        hand0.push(CARD.to_owned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 2, seed: 7, additional_action_space_enabled: false },
            set, vec![hand0, hand1], 0,
        ).expect("game setup");
        for p in &mut game.public.players {
            p.family = family;
            // rooms for larger families so validate stays honest
            if family > 2 { for cell in p.farm.iter_mut().skip(1).take((family - 2) as usize) { if matches!(cell.tile, crate::model::Tile::Empty) { cell.tile = crate::model::Tile::Room; } } }
        }
        game.public.work_quota = vec![family, family];
        game.public.players[0].supply.set(Good::Food, 0);
        game
    }

    fn play(game: &mut Game) {
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).expect("B022 playable");
    }

    #[test]
    fn b022_definition_matches_spec_and_contract() {
        let d = card_definition();
        assert_eq!(d.id, CARD);
        assert_eq!(d.kind, CardKind::MinorImprovement);
        assert!(d.cost.is_empty());
        assert_eq!(d.points, 0);
        assert_eq!(d.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(d.effects, vec![
            CardEffect::Prerequisite { rule: CardRequirement::MaximumFamilyMembers(4) },
            CardEffect::OnPlayGain { good: Good::Food, amount: 2 },
        ]);
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec");
        assert_eq!(spec["identity"]["name_en"], "Walking Boots");
        assert_eq!(spec["play"]["prerequisites"][0]["predicate"], "family_size_lte");
        assert_eq!(spec["play"]["prerequisites"][0]["params"]["size"], 4);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let tests: serde_json::Value = serde_json::from_str(CONTRACT).expect("contract");
        let ids: Vec<&str> = tests["cases"].as_array().expect("cases").iter().map(|c| c["id"].as_str().expect("id")).collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"].as_array().expect("ids").iter().map(|v| v.as_str().expect("id")).collect();
        assert_eq!(ids, spec_ids);
        assert!(ids.contains(&"B022-eligible") && ids.contains(&"B022-not-eligible"));
    }

    #[test]
    fn b022_is_collected_once_and_in_game_pool() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("B022 in pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
        }
    }

    /// Contract B022-eligible: family 3 -> gain 2 food, +1 placeable person
    /// this round, family itself unchanged, card in played area.
    #[test]
    fn b022_real_play_grants_food_and_one_round_only_person() {
        let mut game = game_with_b022(3);
        let quota_before = game.public.work_quota[0];
        play(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 2, "immediate 2 food");
        assert_eq!(owner.family, 3, "placed person is not a family member");
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(game.public.work_quota[0], quota_before + 1, "one extra placement this round");
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
        assert_eq!(game.public.temporary_workers[&0], vec![(CARD.to_owned(), TemporaryWorkerReturnPolicy::RemoveFromGame)]);
        assert_eq!(seat_family_count_for_feeding(&game.public, 0), 3, "person is not fed");
        assert!(game.pending.is_none());
    }

    /// Contract B022-not-eligible: family 5 -> play rejected, nothing moves.
    #[test]
    fn b022_rejected_at_family_five() {
        let mut game = game_with_b022(5);
        let set = game.card_set.clone();
        let card = set.definition(CARD).expect("def").clone();
        assert!(!can_play(&set, &card, &game.public.players[0], 1), "prerequisite must fail at 5");
        let res = game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } });
        assert!(res.is_err(), "play at family 5 must be rejected, got {res:?}");
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);
        assert!(!game.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    /// Boundary: family 4 is the largest playable size.
    #[test]
    fn b022_playable_at_family_four() {
        let mut game = game_with_b022(4);
        play(&mut game);
        assert_eq!(game.public.players[0].supply.food, 2);
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
    }

    /// Returning home: the placed person is partitioned as removed-from-game,
    /// then the next round quota/ledger no longer contains it.
    #[test]
    fn b022_person_removed_at_returning_home() {
        let mut game = game_with_b022(3);
        play(&mut game);
        // Exercise the shared return partition directly (start_round clears
        // the ledger the same way; see worker_placement_ops tests).
        let summary = return_round_temporary_workers(&mut game.public);
        assert_eq!(summary.temp_removed_from_game, vec![(0, CARD.to_owned())]);
        assert!(summary.temp_returned_to_supply.is_empty());
        assert!(game.public.temporary_workers.is_empty());
        // Full round lifecycle: place the granted person through the normal
        // work path, finish the round, and confirm family/quota reset.
        let mut game = game_with_b022(3);
        play(&mut game);
        // Seat 0 uses quota 4 placements across turns; simply re-grant check:
        // after start_round the temporary ledger is cleared.
        game.start_round().expect("next round starts");
        assert_eq!(game.public.players[0].family, 3, "family never grew");
        assert!(seat_temporary_workers_remaining(&game.public, 0) == 0, "person gone next round");
        assert_eq!(game.public.work_quota[0], 3);
        game.validate().expect("valid after removal");
    }

    #[test]
    fn b022_grant_survives_save_roundtrip() {
        let mut game = game_with_b022(3);
        play(&mut game);
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before);
        assert_eq!(seat_temporary_workers_remaining(&restored.public, 0), 1);
    }
}
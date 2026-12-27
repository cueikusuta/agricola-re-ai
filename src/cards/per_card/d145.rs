// D145 Roof Examiner - per-card definition (Issue #3549).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Identity (data/bga-card-specs/D145.json): occupation, no play cost, no
// printed points, stays in the played area. Eligible for 3 and 4 players
// only (spec bga.eligibility 2:no, 3:yes, 4:yes).
//
// Effect: on play, gain reed by the highest major-improvement tier reached:
// 1 major -> 2 reed, 2 -> 3, 3 -> 4, 4 or more -> 5; 0 majors grants
// nothing. This rides the existing
// CardEffect::OnPlayGainByMajorImprovementsThresholds vocabulary (no new
// variant). The trailing MinimumPlayers(3) prerequisite carries the
// player-count eligibility, exactly as the previous band-D literal did.
//
// Registration: build.rs collects this file into
// all_per_card_definitions(). verified_band_d_cards() chains this id by
// exact id (like D056/D114) and verified_band_a_cards() drops it by exact
// id, so the id is registered exactly once. The definition left
// src/cards/band_d.rs in this change: a second D145 literal would be a
// duplicate definition site.
//
// Spec: data/bga-card-specs/D145.json; contract:
// data/bga-card-tests/D145.json (six threshold cases).
// Sources (own words): the spec's bga_checked review cites the official
// Lookout 2016 Revised Edition appendix for the slash-tier notation
// (at least N, highest single tier applies), the unofficial Compendium
// v4.1 for the English card text, and a third-party BGA wiki page.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D145 (Roof Examiner).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D145".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGainByMajorImprovementsThresholds {
                good: Good::Reed,
                tiers: vec![(1, 2), (2, 3), (3, 4), (4, 5)],
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_band_d_cards,
        CardEffect, CardKind, CardRequirement,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Space};
    use crate::registry::build_default_registry;

    const CARD: &str = "D145";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D145.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D145.json"
    ));

    #[test]
    fn d145_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayGainByMajorImprovementsThresholds {
                    good: Good::Reed,
                    tiers: vec![(1, 2), (2, 3), (3, 4), (4, 5)],
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D145 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_en"], "Roof Examiner");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({ "2": "no", "3": "yes", "4": "yes" })
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let step = &spec["effects"][0]["steps"][0]["params"];
        assert_eq!(step["good"], "reed");
        assert_eq!(step["amount"]["args"][1], "major_improvement");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D145 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec![
                "D145-0-mi-0-reed",
                "D145-1-mi-2-reed",
                "D145-2-mi-3-reed",
                "D145-3-mi-4-reed",
                "D145-4-mi-5-reed",
                "D145-5-mi-5-reed",
            ]
        );
    }

    #[test]
    fn d145_is_collected_exactly_once_and_registered() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let in_band_d: Vec<_> = verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(in_band_d.len(), 1, "band D chains exactly one D145");
        assert_eq!(in_band_d[0], card_definition());
        assert!(
            !verified_band_a_cards().iter().any(|card| card.id == CARD),
            "band A must drop D145 so no registered array carries it twice"
        );
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        // Cards disabled -> absent from every player-count pool.
        assert!(card_set_for_game(3, false).definition(CARD).is_none());
        assert!(card_set_for_game(4, false).definition(CARD).is_none());
        // Default registry catalogues D145 exactly once.
        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(CARD)
            .expect("D145 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    // Contract cases D145-0-mi-0-reed .. D145-5-mi-5-reed: playing D145
    // through the real engine grants reed by major-improvement count,
    // capped at the 4+ tier.
    #[test]
    fn d145_grants_reed_by_major_improvement_thresholds() {
        let all_majors = [
            Improvement::Fireplace2,
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::Joinery,
            Improvement::Pottery,
        ];
        let set = card_set_for_game(3, true);
        assert!(set.definition(CARD).is_some());

        let mut hands = vec![vec![CARD.to_owned()], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.id != CARD && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let occupied = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(available.by_ref().take(7 - occupied).map(|c| c.id.clone()));
            }
        }

        for (major_count, expected_reed) in [(0usize, 0u32), (1, 2), (2, 3), (3, 4), (4, 5), (5, 5)]
        {
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    seed: 0,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("3-player scenario game must be constructible");
            game.public.players[0].improvements = all_majors[..major_count].to_vec();
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.to_owned(),
                },
            })
            .expect("D145 must be playable via Lessons");
            assert_eq!(
                game.public.players[0].supply.reed, expected_reed,
                "D145 reed mismatch for {major_count} major improvements"
            );
            assert!(
                game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == CARD),
                "D145 stays in the played area"
            );
        }
    }
}

// D145 Roof Examiner - per-card definition (Issue #3549).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (own-words summary of the ledger card_text in
// data/bga-card-base-ledger.csv, D145): on play, gain reed according to the
// number of major improvements the owner has in play - 1/2/3/4 or more maps
// to 2/3/4/5 reed (single highest tier only; 0 major improvements -> 0;
// 5 or more -> 5).
//
// Cost: none. Points: 0. Post-play: played_area. Eligible at 3+ players
// only (spec eligibility "2": "no").
//
// Mechanism: CardEffect::OnPlayGainByMajorImprovementsThresholds with tiers
// [(1,2),(2,3),(3,4),(4,5)] (count source major_improvement, the A057
// shape), then CardEffect::Prerequisite(MinimumPlayers(3)) as the trailing
// whole-card player-count prerequisite - the same shape D141 uses, so the
// registry pool projection drops the card at two players instead of hiding
// either gain. No new vocabulary is introduced: this definition is
// byte-for-byte the former band_d.rs entry, moved here per Issue #3549's
// one-card-one-file rule. A second `id: "D145"` literal in band_d.rs would
// be a duplicate definition site that scripts/audit_card_reachability.py
// --check rejects.
//
// Registration: build.rs collects this file into
// all_per_card_definitions(). verified_band_d_cards chains the D per-card
// files by exact id (D056 | D114; D145 joins that list), and
// verified_band_a_cards drops D145 by exact id, so the default registry
// still receives D145 exactly once and protected band-D consumers see the
// same card list.
//
// Sources (see data/bga-card-specs/D145.json): official Lookout 2016
// Revised Edition Appendix, section 5 (Terms and Phrases: slash tier
// notation means "at least N", single highest tier applies - official);
// unofficial Compendium v4.1 B145/D145 entry (English card text and
// rulings, unofficial); third-party BGA wiki card page
// (agricola.cloudfree.jp ?p=2776, checked 2026-12-14, unofficial),
// cross-checked against the ledger card_text. No official Lookout ruling
// beyond the appendix tier notation was needed: the printed text is
// unambiguous (threshold table on major improvements in play).
//
// Spec: data/bga-card-specs/D145.json (review.status `bga_checked`,
// unresolved_fields [], trigger `on_play`, step `gain_resource` reed with
// custom(threshold_table) on major_improvement, frequency `once_per_play`).
// Contract cases: data/bga-card-tests/D145.json (D145-0-mi-0-reed through
// D145-5-mi-5-reed). Behavioural coverage lives in the scenario test below
// (the former band_d_tests d145_* scenario, moved verbatim).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D145 Roof Examiner.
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
    use crate::registry::build_default_registry;

    const ID: &str = "D145";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D145.json"
    ));

    /// Definition parity with the printed card and the spec: occupation, no
    /// cost, 0 points, played_area post-play, threshold tiers
    /// [(1,2),(2,3),(3,4),(4,5)] reed on major improvements, and the trailing
    /// MinimumPlayers(3) whole-card prerequisite (spec eligibility "2": "no").
    #[test]
    fn d145_definition_matches_the_printed_card() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D145 spec JSON");
        assert_eq!(spec["identity"]["name_en"], "Roof Examiner");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["printed_points"], serde_json::json!(0));
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["good"], "reed");

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no cost");
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGainByMajorImprovementsThresholds {
                    good: crate::model::Good::Reed,
                    tiers: vec![(1, 2), (2, 3), (3, 4), (4, 5)],
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`; `verified_band_d_cards` chains D145 by
    /// exact id (the D056/D114 precedent) and `verified_band_a_cards` drops
    /// it by exact id, so the default registry receives D145 exactly once.
    /// Spec eligibility "2": "no" -> the 2-player pool drops D145 and the
    /// 3/4-player pools keep it.
    #[test]
    fn d145_is_auto_collected_once_and_registered() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1, "collected exactly once");
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_d_cards().iter().any(|card| card.id == ID),
            "D145 must be chained into verified_band_d_cards"
        );
        assert!(
            !verified_band_a_cards().iter().any(|card| card.id == ID),
            "verified_band_a_cards must drop D145 by exact id"
        );
        assert!(
            card_set_for_game(2, true).definition(ID).is_none(),
            "D145 must be dropped from the two-player pool"
        );
        for players in [3usize, 4] {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "D145 must stay in the {players}-player pool"
            );
            assert!(
                card_set_for_game(players, false).definition(ID).is_none(),
                "D145 must be absent when cards are disabled"
            );
        }
        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("D145 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    /// Contract tiers D145-0-mi-0-reed .. D145-5-mi-5-reed: playing D145
    /// through the production dispatch gains reed by the owner's major
    /// improvements in play (0 -> 0, 1 -> 2, 2 -> 3, 3 -> 4, 4 -> 5, 5 -> 5;
    /// single highest tier). This is the former band_d_tests scenario,
    /// moved verbatim.
    #[test]
    fn d145_roof_examiner_major_improvement_threshold_tiers() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement, Space};

        let all_majors = [
            Improvement::Fireplace2,
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::Joinery,
            Improvement::Pottery,
        ];
        // Spec eligibility is "2": "no", so the dealing pool must drop D145 at
        // two players and keep it at three, where the trailing
        // MinimumPlayers(3) guard passes (data/bga-card-specs/D145.json).
        let pool_2p = crate::cards::card_set_for_game(2, true);
        assert!(
            pool_2p.definition("D145").is_none(),
            "D145 must be dropped from the two-player pool"
        );
        let set = crate::cards::card_set_for_game(3, true);
        assert!(
            set.definition("D145").is_some(),
            "D145 must stay in the three-player pool"
        );
        let mut hands = vec![vec!["D145".into()], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.id != "D145" && c.kind == kind);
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
            .unwrap();
            game.public.players[0].improvements = all_majors[..major_count].to_vec();
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "D145".into(),
                },
            })
            .unwrap();
            assert_eq!(
                game.public.players[0].supply.reed, expected_reed,
                "D145 reed mismatch for {major_count} major improvements"
            );
        }
    }
}

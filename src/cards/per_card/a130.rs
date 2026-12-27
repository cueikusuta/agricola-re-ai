// A130 ママっ子 (Mummy's Boy) - per-card definition (Issue #3532).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, cost 0, 0 printed points, no prerequisites; printed for 3-4
// players (data/bga-card-specs/A130.json eligibility 2 = no, 3/4 = yes),
// declared as the leading MinimumPlayers(3) prerequisite exactly like
// B152/D150/D151 record their player-count eligibility.
//
// Printed effect (ledger card_text row A130, third-party BGA wiki
// https://agricola.cloudfree.jp/?p=3295, not official): once per round, when
// placing the owner's 3rd-or-later person, that person may use the action
// space where the owner's 2nd person of the round stands (mark the 2nd
// person's space when placing them).
//
// Mechanism: PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound is read live
// by engine::a130_shared_space, which derives the 2nd-person space from
// RoundPlacementHistory and treats any later own record on that same space as
// the once-per-round use already spent (no Player flag needed). The shared
// space gates (available_spaces_with_sharing, the apply gate and
// passive_shared_space_allowed) admit that one space. The Meeting Place stays
// excluded (one person per round) and virtual/card-hosted spaces stay
// owner-gated, matching the C150 reading of the shared-space gate. No
// official Lookout ruling was found in the repository references and
// docs/rule-decisions.md has no A130 entry.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions() and the band-A chain now keeps A130 in the
// default deal pool; the MinimumPlayers(3) prerequisite keeps it out of the
// 2-player pool.
// Test contract: data/bga-card-tests/A130.json
// (A130-normal, A130-twice).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};

/// Returns the CardDefinition for A130 ママっ子 (Mummy's Boy).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A130".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::Passive {
                rule: PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    const CARD: &str = "A130";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A130.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A130.json"
    ));

    fn plain_card(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// 3-player scenario: seat 1 holds A130 in the played area (when
    /// `with_card`) and has 4 family members, so its 3rd person arrives after
    /// the other seats have used their two persons.
    fn a130_game(seed: u64, with_card: bool) -> Game {
        let mut definitions = vec![card_definition()];
        for index in 0..27 {
            definitions.push(plain_card(
                format!("A130_SCEN_OCC_{index}"),
                CardKind::Occupation,
            ));
        }
        for index in 0..28 {
            definitions.push(plain_card(
                format!("A130_SCEN_MINOR_{index}"),
                CardKind::MinorImprovement,
            ));
        }
        let set = CardSet { definitions };
        set.validate(3)
            .expect("the A130 scenario set must validate at 3 players");
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("A130 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[1].family = 4;
        if with_card {
            game.public.players[1].played_cards.push(CARD.to_owned());
        }
        game.public.start_player = 0;
        game.start_round().expect("round 1 start");
        assert_eq!(game.public.work_quota, vec![2, 4, 2]);
        assert_eq!(game.public.active_player, 0);
        game
    }

    fn work(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("worker placement applies");
    }

    /// Play out the first two persons of every seat so seat 1's 3rd-person
    /// turn starts with DayLaborer as its own 2nd-person space. Every space
    /// needs no extra detail, so a refusal can only come from the A130 gate.
    fn reach_third_person(game: &mut Game) {
        work(game, Space::Forest);
        work(game, Space::ClayPit);
        work(game, Space::ReedBank);
        work(game, Space::GrainSeeds);
        work(game, Space::DayLaborer);
        work(game, Space::Fishing);
        assert_eq!(game.public.workers_placed, vec![2, 2, 2]);
        assert_eq!(game.public.active_player, 1);
        assert_eq!(
            game.public
                .round_placement_history
                .player_nth_space(1, 2),
            Some(Space::DayLaborer)
        );
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a130_definition_matches_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A130 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let step = &spec["effects"][0]["steps"][0]["params"];
        assert_eq!(step["kind"], "reuse_second_person_space");
        assert_eq!(step["once_per_round"], true);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(CONTRACT).expect("A130 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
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
        for required in ["A130-normal", "A130-twice"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a130_is_collected_exactly_once_by_the_per_card_registry() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions().
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // ---------------- engine behaviour ----------------

    #[test]
    fn a130_third_person_reuses_own_second_person_space_once_per_round() {
        let mut game = a130_game(3130, true);
        reach_third_person(&mut game);
        assert_eq!(game.a130_shared_space(1), Some(Space::DayLaborer));
        assert_eq!(
            game.a130_shared_space(0),
            None,
            "only the card owner gets the reuse"
        );
        assert!(
            game.available_spaces().contains(&Space::DayLaborer),
            "the own 2nd-person space is offered to the 3rd person"
        );
        assert!(game.legal_spaces().contains(&Space::DayLaborer));

        let food_before = game.public.players[1].supply.food;
        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.workers_placed[1], 3, "3rd person placed");
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "the 3rd person re-enters the occupied 2nd-person space"
        );
        assert_eq!(
            game.public.players[1].supply.food,
            food_before + 2,
            "the reused DayLaborer action is executed again"
        );
        game.validate().expect("valid state after the A130 reuse");

        // Once per round: the 4th person may not reuse the same space.
        assert_eq!(game.a130_shared_space(1), None);
        assert!(!game.available_spaces().contains(&Space::DayLaborer));
        assert!(
            game.apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .is_err(),
            "the once-per-round reuse is already spent"
        );
    }

    #[test]
    fn a130_first_person_space_is_not_reusable() {
        let mut game = a130_game(3131, true);
        reach_third_person(&mut game);
        // Seat 1's 1st person sits on ClayPit; only the 2nd person's space
        // (DayLaborer) is reusable.
        assert_eq!(game.a130_shared_space(1), Some(Space::DayLaborer));
        assert!(!game.available_spaces().contains(&Space::ClayPit));
        assert!(
            game.apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .is_err(),
            "the 1st-person space stays closed"
        );
    }

    #[test]
    fn a130_needs_two_placed_persons() {
        let mut game = a130_game(3132, true);
        work(&mut game, Space::Forest);
        work(&mut game, Space::ClayPit);
        assert_eq!(
            game.public.workers_placed[1], 1,
            "seat 1 placed only its 1st person"
        );
        assert_eq!(
            game.a130_shared_space(1),
            None,
            "the reuse starts with the 3rd-or-later person"
        );
    }

    #[test]
    fn a130_without_the_card_grants_no_reuse() {
        let mut game = a130_game(3133, false);
        reach_third_person(&mut game);
        assert_eq!(game.a130_shared_space(1), None);
        assert!(!game.available_spaces().contains(&Space::DayLaborer));
        assert!(
            game.apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .is_err(),
            "no card, no reuse of an occupied space"
        );
    }
}

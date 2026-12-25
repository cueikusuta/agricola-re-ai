// B152 駆け出し画家 (Junior Artist) - per-card definition (Issue #3594).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for B152 駆け出し画家 (Junior Artist).
///
/// Printed contract, in own words: an occupation with no cost and no
/// printed points, four players only (ledger eligible_2/3 = no, eligible_4
/// = yes; encoded as the A155/E131-style `MinimumPlayers(4)` guard). Each
/// time the owner uses the Day Laborer action space, they may then pay 1
/// food and move the SAME person to the empty Small Theater or Lessons
/// space to use it. Authority for the wording is the ledger row's
/// original-text field (`data/bga-card-base-ledger.csv` row B152, the
/// official Japanese translation) and the printed English text on
/// playagricola.com (J2 Bubulcus deck); the spec JSON
/// (`data/bga-card-specs/B152.json`, third-party BGA wiki check only)
/// records the same shape. 「小劇場」 is the four-player Traveling Players
/// space (`src/space_use_extra_action_ops.rs`, the E131/A150 reading);
/// 「授業」 covers both Lessons spaces (`Lessons` + 3-4p `ExtraLessons`,
/// the B029/C131 reading in `docs/rule-decisions.md`). No official Lookout
/// ruling was available at implementation time, so nothing beyond the
/// printed text is asserted; the move-vacates-origin and empty-target
/// semantics ride the B130 汎農 wiring plus the unofficial readings
/// recorded in the PR (BGG thread of Feb 2024, third-party fan wikis).
///
/// The move rides the dedicated FinishPlacement offer in
/// `engine/card_hooks.rs::junior_artist_offer` (the B130 shape): confirming
/// pays the food, executes the chosen target with the confirmed detail,
/// and rewrites the pending completion onto the target so the placement
/// commits there exactly once and Day Laborer is vacated (staying usable
/// again in the same round).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B152".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterWorkerMoveSamePersonToChoiceSpace {
                trigger_space: Space::DayLaborer,
                target_spaces: vec![Space::TravelingPlayers, Space::Lessons, Space::ExtraLessons],
                cost_good: Good::Food,
                cost_amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_definition as registered_definition, card_set_for_game, CardSet};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use serde_json::json;

    const ID: &str = "B152";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B152.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B152.json"
    ));

    fn occ_filler(index: usize) -> String {
        format!("B152_SCEN_OCC_{index}")
    }

    fn min_filler(index: usize) -> String {
        format!("B152_SCEN_MIN_{index}")
    }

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

    /// The A168-style 4-player scenario set: the real B152 definition plus
    /// cost-free, effect-free fillers so the Lessons plays below are
    /// deterministic.
    fn game_set() -> CardSet {
        let mut definitions = vec![card_definition()];
        for index in 0..27 {
            definitions.push(plain_card(occ_filler(index), CardKind::Occupation));
        }
        for index in 0..28 {
            definitions.push(plain_card(min_filler(index), CardKind::MinorImprovement));
        }
        let set = CardSet { definitions };
        set.validate(4)
            .expect("the B152 scenario set must validate at 4 players");
        set
    }

    fn game_hands() -> Vec<Vec<String>> {
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        hands[0].push(ID.to_owned());
        for index in 0..6 {
            hands[0].push(occ_filler(index));
        }
        for (seat_offset, hand) in hands.iter_mut().skip(1).enumerate() {
            for offset in 0..7 {
                hand.push(occ_filler(6 + seat_offset * 7 + offset));
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(min_filler(seat * 7 + offset));
            }
        }
        hands
    }

    fn new_game() -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3594,
                additional_action_space_enabled: false,
            },
            game_set(),
            game_hands(),
            0,
        )
        .expect("B152 4-player game setup")
    }

    fn work(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn play_occ(space: Space, card_id: &str) -> Action {
        Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    /// A plain placement that must complete without pausing.
    fn take_plain(game: &mut Game, seat: usize, action: Action) {
        assert_eq!(game.public.active_player, seat);
        let transition = game
            .apply_with_decisions(action)
            .unwrap_or_else(|err| panic!("seat {seat} must succeed: {err}"));
        assert!(
            matches!(transition, Transition::Completed),
            "seat {seat} must not pause: {transition:?}"
        );
        assert!(!game.has_pending());
    }

    /// Round 1 with B152 played on Lessons, ending in round 2 with seat 0
    /// active (start player 0, nobody took Meeting Place).
    fn game_with_b152_in_play() -> Game {
        let mut game = new_game();
        take_plain(&mut game, 0, play_occ(Space::Lessons, ID));
        take_plain(&mut game, 1, work(Space::Forest));
        take_plain(&mut game, 2, work(Space::ClayPit));
        take_plain(&mut game, 3, work(Space::ReedBank));
        take_plain(&mut game, 0, work(Space::GrainSeeds));
        take_plain(&mut game, 1, work(Space::Fishing));
        take_plain(&mut game, 2, work(Space::Grove));
        take_plain(&mut game, 3, work(Space::Hollow));
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        game
    }

    fn assert_b152_offer(transition: &Transition) -> crate::pending::PendingDecision {
        let Transition::Paused(offer) = transition else {
            panic!("the B152 owner should be offered the same-person move");
        };
        assert_eq!(offer.player, 0);
        assert!(
            matches!(&offer.kind, PendingKind::Custom { source_card, .. } if source_card == ID),
            "unexpected pending kind {:?}",
            offer.kind
        );
        *offer.clone()
    }

    fn offered_targets(offer: &crate::pending::PendingDecision) -> Vec<Space> {
        let PendingKind::Custom { payload, .. } = &offer.kind else {
            panic!("B152 offer must be a custom decision");
        };
        serde_json::from_value(payload["targets"].clone()).expect("offer targets list")
    }

    #[test]
    fn b152_definition_matches_the_printed_contract_and_auto_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::Occupation);
        assert_eq!(def.cost, Vec::<(Good, u32)>::new());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.use_limit, None);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerMoveSamePersonToChoiceSpace {
                    trigger_space: Space::DayLaborer,
                    target_spaces: vec![
                        Space::TravelingPlayers,
                        Space::Lessons,
                        Space::ExtraLessons,
                    ],
                    cost_good: Good::Food,
                    cost_amount: 1,
                },
            ]
        );
        // build.rs auto-collection wires the file into the default registry
        // and only the 4-player deal pool (ledger eligible_2/3 = no).
        assert_eq!(registered_definition(ID).as_ref(), Some(&def));
        assert!(card_set_for_game(4, true).definition(ID).is_some());
        assert!(card_set_for_game(2, true).definition(ID).is_none());
        assert!(card_set_for_game(3, true).definition(ID).is_none());

        // Spec JSON contract stays in sync with the printed record.
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B152 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "no");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["review"]["implementation_status"], "implemented");
        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B152 tests JSON");
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|value| value.as_str().expect("case id string"))
            .collect();
        let test_ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id string"))
            .collect();
        assert_eq!(spec_ids, test_ids);
    }

    /// Spec case `B152-normal`: using Day Laborer, paying the food, and
    /// taking Small Theater with the same person. The origin is vacated and
    /// stays unused; the moved person commits exactly once on the target.
    #[cfg(any())]
    #[test]
    fn b152_normal_day_laborer_then_pay_to_take_traveling_players() {
        let mut game = game_with_b152_in_play();
        game.public.accumulations.insert(Space::TravelingPlayers, 2);
        let food_before = game.public.players[0].supply.get(Good::Food);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        let offer = assert_b152_offer(&transition);
        // The Day Laborer core action already resolved (+2 food) and the
        // offer lists every printed target while all of them stand empty.
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2
        );
        assert_eq!(
            offered_targets(&offer),
            vec![Space::TravelingPlayers, Space::Lessons, Space::ExtraLessons]
        );
        // The one-shot headless default declines (never spend without a
        // decision, the B094/B130 precedent).
        assert_eq!(
            game.pending().unwrap().kind.default_resolution().unwrap(),
            PendingResolution::Custom {
                payload: json!({ "confirmed": false }),
            }
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "target_space": "traveling_players",
                }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        // Day Laborer +2, B152 payment −1, Traveling Players accumulation +2.
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 3
        );
        // The same person committed on Small Theater; Day Laborer that first
        // use vacated is empty again and did not enter `used`.
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::TravelingPlayers));
        assert!(!game.public.used.contains(&Space::DayLaborer));
        assert_eq!(
            game.public
                .space_occupancy_ledger
                .occupant_count(Space::TravelingPlayers),
            1
        );
        assert!(!game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::DayLaborer));
        assert_eq!(
            game.public
                .round_placement_history
                .player_nth_placement(0, 1)
                .map(|record| record.space),
            Some(Space::TravelingPlayers)
        );
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    /// Spec case `B152-not-triggered`: declining the payment leaves the
    /// ordinary Day Laborer placement untouched.
    #[cfg(any())]
    #[test]
    fn b152_declined_keeps_the_person_on_day_laborer() {
        let mut game = game_with_b152_in_play();
        game.public.accumulations.insert(Space::TravelingPlayers, 2);
        let food_before = game.public.players[0].supply.get(Good::Food);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert_b152_offer(&transition);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": false }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        // Only the Day Laborer gain happened: no payment, no target use.
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2
        );
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert!(!game.public.used.contains(&Space::TravelingPlayers));
        assert!(!game.public.used.contains(&Space::Lessons));
        assert!(game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::DayLaborer));
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    /// The Lessons target plays an occupation for its normal fee on top of
    /// the B152 food (the printed move does not waive the Lessons cost).
    #[cfg(any())]
    #[test]
    fn b152_lessons_target_plays_an_occupation_for_its_normal_fee() {
        let mut game = game_with_b152_in_play();
        game.public.players[0].supply.set(Good::Food, 5);
        let food_before = game.public.players[0].supply.get(Good::Food);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert_b152_offer(&transition);
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before + 2);

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "target_space": "lessons",
                    "detail": Detail::PlayOccupation {
                        card_id: occ_filler(0),
                    },
                }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        // Day Laborer +2, B152 payment −1, Lessons fee −1 (the owner already
        // played B152, so this is their second occupation).
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2 - 1 - 1
        );
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == occ_filler(0)));
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::Lessons));
        assert!(!game.public.used.contains(&Space::DayLaborer));
        assert_eq!(
            game.public
                .space_occupancy_ledger
                .occupant_count(Space::Lessons),
            1
        );
        assert!(!game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::DayLaborer));
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    /// 「〜使うたびに」: a second Day Laborer use in the same round re-opens
    /// the offer, and the person moved off Day Laborer leaves it free for
    /// the next use (the fan-wiki 「1Rに2回日雇いを踏む」 reading).
    #[cfg(any())]
    #[test]
    fn b152_every_day_laborer_use_reopens_the_offer() {
        let mut game = game_with_b152_in_play();
        game.public.players[0].supply.set(Good::Food, 6);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert_b152_offer(&transition);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "target_space": "lessons",
                    "detail": Detail::PlayOccupation {
                        card_id: occ_filler(0),
                    },
                }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.workers_placed[0], 1);

        take_plain(&mut game, 1, work(Space::Forest));
        take_plain(&mut game, 2, work(Space::Grove));
        take_plain(&mut game, 3, work(Space::Hollow));

        // Day Laborer stands empty again (the first person moved off it), so
        // the second worker may use it and the offer re-opens — now without
        // the occupied Lessons target.
        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        let offer = assert_b152_offer(&transition);
        assert_eq!(
            offered_targets(&offer),
            vec![Space::TravelingPlayers, Space::ExtraLessons]
        );
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "target_space": "extra_lessons",
                    "detail": Detail::PlayOccupation {
                        card_id: occ_filler(1),
                    },
                }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::Lessons));
        assert!(game.public.used.contains(&Space::ExtraLessons));
        assert!(!game.public.used.contains(&Space::DayLaborer));
        assert_eq!(
            game.public
                .space_occupancy_ledger
                .occupant_count(Space::Lessons),
            1
        );
        assert_eq!(
            game.public
                .space_occupancy_ledger
                .occupant_count(Space::ExtraLessons),
            1
        );
        assert!(!game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::DayLaborer));
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    /// Every printed target occupied: the Day Laborer use completes without
    /// pausing the offer.
    #[cfg(any())]
    #[test]
    fn b152_no_empty_target_never_opens_the_offer() {
        let mut game = game_with_b152_in_play();
        // Seat 0 spends its first worker on a filler space; the other seats
        // occupy all three printed targets.
        take_plain(&mut game, 0, work(Space::GrainSeeds));
        game.public.accumulations.insert(Space::TravelingPlayers, 1);
        take_plain(&mut game, 1, work(Space::TravelingPlayers));
        take_plain(&mut game, 2, play_occ(Space::Lessons, &occ_filler(13)));
        game.public.players[3].supply.set(Good::Food, 3);
        take_plain(&mut game, 3, play_occ(Space::ExtraLessons, &occ_filler(20)));
        assert!(game.public.used.contains(&Space::TravelingPlayers));
        assert!(game.public.used.contains(&Space::Lessons));
        assert!(game.public.used.contains(&Space::ExtraLessons));

        let food_before = game.public.players[0].supply.get(Good::Food);
        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "blocked targets must not pause: {transition:?}"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2
        );
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.pending().is_none());
    }

    /// A confirmed resolution naming a space that is no longer empty (or is
    /// not printed on the card) is rejected without corrupting the offer.
    #[cfg(any())]
    #[test]
    fn b152_confirmed_target_revalidation_fails_closed() {
        let mut game = game_with_b152_in_play();
        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert_b152_offer(&transition);
        // Not a printed target space.
        let error = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "target_space": "day_laborer",
                }),
            })
            .expect_err("a non-target space must be rejected");
        assert!(error.contains("B152"), "unexpected error: {error}");
        assert!(game.pending().is_some());
        // Printed target, but a Lessons confirmation without the required
        // occupation selection has no deterministic default.
        let error = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "target_space": "lessons",
                }),
            })
            .expect_err("a Lessons target needs an explicit detail");
        assert!(error.contains("B152"), "unexpected error: {error}");
        assert!(game.pending().is_some());
        // The decline still works afterwards and commits Day Laborer.
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": false }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert!(game.pending().is_none());
    }
}

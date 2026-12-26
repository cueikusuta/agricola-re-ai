// D151 Spin Doctor - per-card definition (Issue #3456).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D151
// card_text): each time you use the accumulation space "small theater",
// immediately after you may place another person on any action space you
// like (it may be occupied).
//
// Identity (ledger row + data/bga-card-specs/D151.json): occupation, no
// play cost, no printed prerequisite, 0 printed points, post_play
// played_area. Printed for 4 players only (ledger eligible_2/3 = no,
// eligible_4 = yes), declared as the leading MinimumPlayers(4)
// prerequisite exactly like B152/D150: the deal pool takes player-count
// eligibility from the ledger columns, and the prerequisite records the
// same rule on the definition itself. The Traveling Players space itself
// only exists on the 4-player board, so the card is inert below 4 players.
//
// Effect: immediately after the owner uses Traveling Players, they may
// place another unplaced person on ANY action space (even occupied) and
// execute it. Rides the new tail variant
// AfterWorkerSpaceExtraPlacementAnySpace (C042 direct-placement shape):
// the after-worker handler offers the placement as an after_worker_optional
// pending decision naming every board space except the trigger space
// itself (no recursion onto the taken accumulation) and the Meeting Place
// (one person per round; the Unofficial Compendium v4.1 errata reading
// recorded in the spec). Confirming places the second person and executes
// the chosen space in Game::apply_d151_spin_doctor_placement; the placement
// counts against the normal worker quota. The one-shot headless path
// declines (B094/B017 precedent). The spec helper
// (src/worker_placement_t3_ops.rs::d151_*) already carries the same two
// caller-supplied decisions; no official Lookout ruling was available at
// implementation time, so nothing beyond the printed text is asserted.
//
// Sources checked (AGENTS.md #3; see data/bga-card-specs/D151.json):
// - Primary (official printed text): ledger row D151 and the official
//   Lookout 2016 Revised Appendix (Traveling Players is the 4P
//   accumulation space).
// - Secondary / unofficial: Agricola (Revised Edition) Unofficial
//   Compendium v4.1 (en, unofficial) and the third-party BGA wiki card
//   page (ja, unofficial). BGA bug #119051 (auto-closed without developer
//   reply) is weak circumstantial evidence only and is not relied on.
// The two spec-unresolved points (occupied Meeting Place, recursion onto
// the trigger space) are the level-1 fidelity gaps below.
//
// Honest level-1 boundary (same shape as C042): the extra placement is a
// rules placement resolved inside the pending resume, so other cards'
// after-worker triggers do not fire on it, and the web presentation does
// not yet offer a target-space picker (the engine resolution accepts a
// "space" and a "detail" in the payload and otherwise falls back to the
// first candidate recorded in the decision). Both gaps are recorded in
// data/bga-card-specs/D151.json review.unresolved_fields and stay
// fail-closed there.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(); verified_band_a_cards chains every per-card
// definition, so the card joins the band-A pool exactly once (the
// MinimumPlayers(4) prerequisite keeps it out of the 2-/3-player pools).
// Test contract: data/bga-card-tests/D151.json
// (D151-small-theater-place-on-occupied,
// D151-small-theater-place-on-free, D151-small-theater-decline,
// D151-other-action-no-effect).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for D151 Spin Doctor.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D151".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterWorkerSpaceExtraPlacementAnySpace {
                card_id: "D151".to_owned(),
                spaces: vec![Space::TravelingPlayers],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardEffect, CardKind,
        CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D151";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D151.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D151.json"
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

    /// Four-player game where seat 0 owns D151 and still has a second
    /// person to place this round (work quota 2 by hand, like d150.rs).
    fn d151_game(seed: u64) -> Game {
        let mut definitions = vec![card_definition()];
        for index in 0..27 {
            definitions.push(plain_card(
                format!("D151_SCEN_OCC_{index}"),
                CardKind::Occupation,
            ));
        }
        for index in 0..28 {
            definitions.push(plain_card(
                format!("D151_SCEN_MINOR_{index}"),
                CardKind::MinorImprovement,
            ));
        }
        let set = CardSet { definitions };
        set.validate(4)
            .expect("the D151 scenario set must validate at 4 players");
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("D151 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].family = 2;
        game.public.work_quota[0] = 2;
        game.public.active_player = 0;
        game
    }

    fn use_traveling_players(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("Traveling Players use resolves or pauses on the D151 offer")
    }

    fn offer_candidates(game: &Game) -> Vec<Space> {
        match &game.pending.as_ref().expect("D151 offer pending").kind {
            PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, CARD);
                assert_eq!(
                    payload.get("action").and_then(|v| v.as_str()),
                    Some("d151_extra_placement_any_space")
                );
                serde_json::from_value(
                    payload
                        .get("candidate_spaces")
                        .expect("offer names candidate spaces")
                        .clone(),
                )
                .expect("candidate spaces decode")
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }

    #[test]
    fn d151_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, Vec::<(crate::model::Good, u32)>::new());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpaceExtraPlacementAnySpace {
                    card_id: CARD.to_owned(),
                    spaces: vec![Space::TravelingPlayers],
                },
            ]
        );
    }

    #[test]
    fn d151_is_collected_by_the_generated_per_card_registration() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D151 in the per-card collector"),
            card_definition()
        );
        // 4-player-only pool membership (ledger eligible_2/3 = no).
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    #[test]
    fn d151_spec_and_contract_stay_named() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D151 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D151 contract JSON");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        for required in [
            "D151-small-theater-place-on-occupied",
            "D151-small-theater-place-on-free",
            "D151-small-theater-decline",
            "D151-other-action-no-effect",
        ] {
            assert!(ids.contains(&required), "{required} must stay");
        }
    }

    /// Contract D151-small-theater-place-on-occupied: using Traveling
    /// Players pauses on the D151 offer naming every board space except
    /// the trigger space itself and the Meeting Place (occupied spaces
    /// stay candidates); confirming an occupied space (Day Laborer,
    /// occupied by seat 1) places the second person there.
    #[test]
    fn d151_offers_any_space_and_places_on_an_occupied_space() {
        let mut game = d151_game(3456);
        // Seat 1 occupies Day Laborer this round (the D151 follow-up may
        // still place a second person there: occupancy never gates it).
        game.public.used.insert(Space::DayLaborer);
        game.public
            .space_occupants
            .insert(Space::DayLaborer, 1);
        let transition = use_traveling_players(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));
        let candidates = offer_candidates(&game);
        assert!(
            candidates.contains(&Space::DayLaborer),
            "occupied spaces must stay candidates"
        );
        assert!(
            candidates.contains(&Space::Forest),
            "free spaces must be candidates"
        );
        assert!(
            !candidates.contains(&Space::TravelingPlayers),
            "the trigger space itself is excluded (no recursion)"
        );
        assert!(
            !candidates.contains(&Space::MeetingPlace),
            "the Meeting Place is excluded (one person per round)"
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "space": Space::DayLaborer}),
            })
            .expect("confirming D151 on occupied Day Laborer resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "the second person joins the occupied space"
        );
        assert_eq!(
            game.public.workers_placed[0], 2,
            "both persons are consumed (working quota 2)"
        );
    }

    /// Contract D151-small-theater-place-on-free: confirming a free
    /// space (Forest) places the second person there and pays its
    /// accumulation.
    #[test]
    fn d151_confirming_a_free_space_places_and_pays() {
        let mut game = d151_game(3457);
        let forest_before = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "space": Space::Forest}),
            })
            .expect("confirming D151 on Forest resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.get(crate::model::Good::Wood),
            forest_before,
            "the whole Forest accumulation is taken"
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::Forest));
    }

    /// Contract D151-small-theater-decline: declining the printed "may"
    /// changes nothing beyond the Traveling Players take itself; the
    /// second person stays unplaced.
    #[test]
    fn d151_declining_places_no_person() {
        let mut game = d151_game(3458);
        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": false}),
            })
            .expect("declining D151 resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.workers_placed[0], 1,
            "only the triggering placement committed"
        );
        assert_eq!(
            game.public.space_occupants.get(&Space::Forest).copied(),
            None,
            "no follow-up placement happened"
        );
    }

    /// Contract D151-other-action-no-effect: using a space other than
    /// Traveling Players never opens the D151 offer.
    #[test]
    fn d151_does_not_trigger_on_other_spaces() {
        let mut game = d151_game(3459);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest use resolves without an offer");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Naming the trigger space itself is rejected (no recursion onto the
    /// taken accumulation) and leaves the paused state untouched.
    #[test]
    fn d151_confirming_the_trigger_space_is_rejected() {
        let mut game = d151_game(3460);
        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "confirmed": true,
                "space": Space::TravelingPlayers,
            }),
        });
        assert!(result.is_err(), "the trigger space is not a legal follow-up");
        assert!(game.has_pending(), "the offer survives a rejected answer");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("declining after a rejected confirmation resolves");
        assert!(!game.has_pending());
    }
}
